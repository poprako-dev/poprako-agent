use std::collections::{HashMap, HashSet};

use crate::cell::id::ModelCallId;
use crate::cell::ready::Ready as CellReady;
use crate::engine::error::Error;
use crate::engine::id::AgentId;
use crate::engine::mapping;
use crate::engine::ready::{AgentEngineResult, AgentNoticeKind, Ready};
use crate::engine::run::AgentRun;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};
use crate::engine::tree::AgentTree;
use crate::engine::wait::{AgentWait, WaitMode};
use crate::engine::watch::AgentWatch;
use crate::engine::watch_id::WatchId;

/// Completes a tool and emits any resulting standby notifications.
pub fn finish_tool_call(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
    call_id: ToolCallId,
    reject_held: bool,
) -> AgentEngineResult {
    //
    let Some(agent) = agents.get_mut(&agent_id) else {
        return Err(Error::UnknownAgent { agent_id });
    };

    if reject_held && watch.holds_blocking_call(&agent_id, &call_id) {
        return Err(Error::BlockingAgentCallHeld { agent_id, call_id });
    }

    let observed_call_id = agent.model_call_id().cloned();

    let ready = agent
        .tool_finish(call_id.clone())
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    watch.remove_call(&agent_id, &call_id);

    match ready {
        //
        CellReady::Pending => Ok(Vec::new()),

        CellReady::Standby => {
            //
            agent.clear_tools();

            let Some(observed_call_id) = observed_call_id else {
                return Err(Error::UnexpectedCellReady { agent_id });
            };

            let mut ready = vec![Ready::Standby {
                agent_id: agent_id.clone(),
            }];

            ready.extend(watch.notify_ready(agent_id, observed_call_id, AgentNoticeKind::Standby));

            Ok(ready)
        }

        _ => Err(Error::UnexpectedCellReady { agent_id }),
    }
}

/// Completes an externally submitted tool call unless a blocking watch holds it.
pub fn finish_tool(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
    call_id: ToolCallId,
) -> AgentEngineResult {
    finish_tool_call(agents, watch, agent_id, call_id, true)
}

/// Completes a blocking tool call through its notification processing path.
pub fn finish_held_tool(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
    call_id: ToolCallId,
) -> AgentEngineResult {
    finish_tool_call(agents, watch, agent_id, call_id, false)
}

/// Creates and starts an unattached root agent.
pub fn spawn_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    tree: &mut AgentTree,
    tool_specs: Vec<ToolSpecId>,
    embedded: bool,
) -> AgentEngineResult {
    //
    let (ready_specs, active_specs) = mapping::prepare_tool_specs(tool_specs, embedded)?;

    let agent_id = AgentId::new();

    let mut agent = AgentRun::default();

    let ready = agent
        .call_model(active_specs)
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    let mapped = mapping::map_call_model(agent_id.clone(), ready_specs, ready)?;

    agents.insert(agent_id.clone(), agent);

    tree.insert_root(agent_id);

    Ok(mapped)
}

/// Creates, attaches, watches, and starts a child agent.
///
/// Accepts one parameter per notice field and state slice.
#[allow(clippy::too_many_arguments)]
pub fn attach_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    tree: &mut AgentTree,
    watch: &mut AgentWatch,
    parent_id: AgentId,
    call_id: ToolCallId,
    mode: WaitMode,
    tool_specs: Vec<ToolSpecId>,
    embedded: bool,
) -> AgentEngineResult {
    //
    let wait = AgentWait::new(parent_id.clone(), call_id, mode);

    validate_wait(agents, watch, &wait, None)?;

    let (ready_specs, active_specs) = mapping::prepare_tool_specs(tool_specs, embedded)?;

    let agent_id = AgentId::new();

    let mut agent = AgentRun::default();

    let ready = agent
        .call_model(active_specs)
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    let observed_call_id = mapping::call_id_from_ready(&agent_id, &ready)?.clone();

    let mapped = mapping::map_call_model(agent_id.clone(), ready_specs, ready)?;

    watch.try_bind(agent_id.clone(), observed_call_id, wait)?;

    agents.insert(agent_id.clone(), agent);

    tree.attach(parent_id, agent_id);

    Ok(mapped)
}

/// Starts an existing agent or reports a stateless retry while it is busy.
pub fn call_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
    wait: Option<AgentWait>,
    tool_specs: Vec<ToolSpecId>,
    embedded: bool,
) -> AgentEngineResult {
    //
    if !agents.contains_key(&agent_id) {
        return Err(Error::UnknownAgent { agent_id });
    }

    if let Some(wait) = &wait {
        validate_wait(agents, watch, wait, Some(&agent_id))?;
    }

    let (ready_specs, active_specs) = mapping::prepare_tool_specs(tool_specs.clone(), embedded)?;

    let ready = agents
        .get_mut(&agent_id)
        .expect("agent exists")
        .call_model(active_specs)
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    if matches!(ready, CellReady::RetryLater) {
        //
        return Ok(vec![Ready::RetryLater {
            target_id: agent_id,
        }]);
    }

    let observed_call_id = mapping::call_id_from_ready(&agent_id, &ready)?.clone();

    if let Some(wait) = wait {
        watch.try_bind(agent_id.clone(), observed_call_id, wait)?;
    }

    mapping::map_call_model(agent_id, ready_specs, ready)
}

/// Subscribes an additional waiter to an exact active run.
pub fn watch_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    observed_id: AgentId,
    observed_call_id: ModelCallId,
    wait: AgentWait,
) -> AgentEngineResult {
    //
    let Some(target) = agents.get(&observed_id) else {
        //
        return Err(Error::UnknownAgent {
            agent_id: observed_id,
        });
    };

    validate_wait(agents, watch, &wait, Some(&observed_id))?;

    let Some(active_call_id) = target.model_call_id() else {
        //
        return Err(Error::TargetNotRunning {
            agent_id: observed_id,
        });
    };

    if active_call_id != &observed_call_id {
        //
        return Err(Error::TargetNotRunning {
            agent_id: observed_id,
        });
    }

    watch.try_bind(observed_id, observed_call_id, wait)?;

    Ok(Vec::new())
}

/// Validates and applies one model completion.
pub fn model_finish(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
    call_id: ModelCallId,
    tools: Vec<ToolCallRef>,
) -> AgentEngineResult {
    //
    let Some(agent) = agents.get_mut(&agent_id) else {
        return Err(Error::UnknownAgent { agent_id });
    };

    mapping::validate_tool_calls(agent, &tools)?;

    let call_ids = tools.iter().map(|tool| tool.call_id().clone()).collect();

    let ready = agent
        .model_finish(call_id.clone(), call_ids)
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    match ready {
        //
        CellReady::Standby => {
            //
            agent.clear_tools();

            let mut ready = vec![Ready::Standby {
                agent_id: agent_id.clone(),
            }];

            ready.extend(watch.notify_ready(agent_id, call_id, AgentNoticeKind::Standby));

            Ok(ready)
        }

        CellReady::CallTools { .. } => Ok(watch.map_tool_calls(agent_id, tools)),

        _ => Err(Error::UnexpectedCellReady { agent_id }),
    }
}

/// Completes processing of a delivered watch and its blocking tool call.
pub fn notify_finish(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    watch_id: WatchId,
) -> AgentEngineResult {
    //
    let Some(notified) = watch.notified(&watch_id).cloned() else {
        return Err(Error::UnknownWatch { watch_id });
    };

    if notified.wait().mode() == WaitMode::NonBlocking {
        //
        watch.remove_notified(&watch_id);

        return Ok(Vec::new());
    }

    let ready = finish_held_tool(
        agents,
        watch,
        notified.wait().waiter_id().clone(),
        notified.wait().call_id().clone(),
    )?;

    watch.remove_notified(&watch_id);

    Ok(ready)
}

/// Cancels only the addressed agent's current run.
pub fn cancel_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    watch: &mut AgentWatch,
    agent_id: AgentId,
) -> AgentEngineResult {
    //
    let Some(agent) = agents.get_mut(&agent_id) else {
        return Err(Error::UnknownAgent { agent_id });
    };

    let observed_call_id = agent.model_call_id().cloned();

    let ready = agent
        .cancel()
        .map_err(|source| mapping::map_cell_err(agent_id.clone(), source))?;

    if !matches!(ready, CellReady::Standby) {
        return Err(Error::UnexpectedCellReady { agent_id });
    }

    watch.remove_waiter(&agent_id);

    let mut result = vec![Ready::Standby {
        agent_id: agent_id.clone(),
    }];

    if let Some(call_id) = observed_call_id {
        result.extend(watch.notify_ready(agent_id, call_id, AgentNoticeKind::Cancelled));
    }

    Ok(result)
}

/// Resolves and releases one complete subtree.
pub fn free_agent(
    agents: &mut HashMap<AgentId, AgentRun>,
    tree: &mut AgentTree,
    watch: &mut AgentWatch,
    agent_id: AgentId,
) -> AgentEngineResult {
    //
    if !agents.contains_key(&agent_id) {
        return Err(Error::UnknownAgent { agent_id });
    }

    let freed_agents = tree.descendants(&agent_id);

    let removed = freed_agents.iter().cloned().collect::<HashSet<_>>();

    let watches = watch.remove_agents(&removed);

    tree.remove(&freed_agents);

    for removed_id in &freed_agents {
        agents.remove(removed_id);
    }

    let mut ready = vec![Ready::AgentsFreed {
        agents: freed_agents,
    }];

    ready.extend(watches.into_iter().map(|watch| Ready::NotifyAgent {
        watch_id: watch.id().clone(),
        waiter_id: watch.wait().waiter_id().clone(),
        target_id: watch.observed_id().clone(),
        call_id: watch.wait().call_id().clone(),
        kind: AgentNoticeKind::Freed,
    }));

    Ok(ready)
}

// Checks that a wait owns a live intercepted call and is not self-directed.
fn validate_wait(
    agents: &HashMap<AgentId, AgentRun>,
    watch: &AgentWatch,
    wait: &AgentWait,
    observed_id: Option<&AgentId>,
) -> Result<(), Error> {
    //
    if !agents.contains_key(wait.waiter_id()) {
        //
        return Err(Error::UnknownAgent {
            agent_id: wait.waiter_id().clone(),
        });
    }

    if observed_id.is_some_and(|agent_id| agent_id == wait.waiter_id()) {
        //
        return Err(Error::AgentCannotWatchSelf {
            agent_id: wait.waiter_id().clone(),
        });
    }

    let valid_call = agents
        .get(wait.waiter_id())
        .is_some_and(|agent| agent.contains_tool_call(wait.call_id()));

    if !valid_call || !watch.contains_call(wait.waiter_id(), wait.call_id()) {
        //
        return Err(Error::InvalidAgentWait {
            agent_id: wait.waiter_id().clone(),
            call_id: wait.call_id().clone(),
        });
    }

    Ok(())
}
