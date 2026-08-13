mod atomic;
mod buffer;
mod cancel;
mod cycle;
mod held;
mod protocol;

use super::*;

use crate::engine::error::Error;
use crate::engine::id::AgentId;
use crate::engine::notice::Notice;
use crate::engine::ready::{AgentNoticeKind, Ready};
use crate::engine::tool::ToolCallRef;
use crate::engine::tool::ToolSpecId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::wait::{AgentWait, WaitMode};

fn spawn(engine: &mut AgentEngine, embedded: bool) -> (AgentId, ModelCallId) {
    let ready = engine
        .handle(Notice::SpawnAgent {
            tool_specs: Vec::new(),
            enable_embedded_tools: embedded,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id, call_id, ..
        },
    ] = ready.as_slice()
    else {
        panic!("expected model call");
    };
    (agent_id.clone(), call_id.clone())
}

fn make_waiter(engine: &mut AgentEngine) -> (AgentId, ModelCallId, ToolCallId) {
    let (agent_id, model_id) = spawn(engine, true);
    let tool_id = ToolCallId::new("call-agent".to_string());
    engine
        .handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: model_id.clone(),
            tools: vec![ToolCallRef::new(tool_id.clone(), ToolSpecId::call_agent())],
        })
        .unwrap();
    (agent_id, model_id, tool_id)
}

#[test]
fn attach_watches_child_and_blocking_finish_completes_parent() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, tool_id) = make_waiter(&mut engine);
    let ready = engine
        .handle(Notice::AttachAgent {
            parent_id: parent_id.clone(),
            call_id: tool_id.clone(),
            wait_mode: WaitMode::Blocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: child_id,
            call_id,
            ..
        },
    ] = ready.as_slice()
    else {
        panic!("expected child model call");
    };
    let finished = engine
        .handle(Notice::ModelFinish {
            agent_id: child_id.clone(),
            call_id: call_id.clone(),
            tools: Vec::new(),
        })
        .unwrap();
    let Ready::NotifyAgent {
        watch_id,
        kind: AgentNoticeKind::Standby,
        ..
    } = &finished[1]
    else {
        panic!("expected notification");
    };
    assert_eq!(
        engine
            .handle(Notice::NotifyAgentFinish {
                watch_id: watch_id.clone()
            })
            .unwrap(),
        vec![Ready::Standby {
            agent_id: parent_id
        }]
    );
}

#[test]
fn busy_call_is_stateless_then_succeeds() {
    let mut engine = AgentEngine::default();
    let (agent_id, call_id) = spawn(&mut engine, false);
    let ready = engine
        .handle(Notice::CallAgent {
            agent_id: agent_id.clone(),
            wait: None,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [Ready::RetryLater { target_id }] = ready.as_slice() else {
        panic!("expected retry");
    };
    assert_eq!(target_id, &agent_id);
    assert_eq!(
        engine
            .handle(Notice::CallAgent {
                agent_id: agent_id.clone(),
                wait: None,
                tool_specs: Vec::new(),
                enable_embedded_tools: false,
            })
            .unwrap(),
        ready
    );
    engine
        .handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id,
            tools: Vec::new(),
        })
        .unwrap();
    assert!(matches!(
        engine
            .handle(Notice::CallAgent {
                agent_id,
                wait: None,
                tool_specs: Vec::new(),
                enable_embedded_tools: false,
            })
            .unwrap()
            .as_slice(),
        [Ready::CallModel { .. }]
    ));
}

#[test]
fn freeing_a_target_notifies_external_waiters() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, tool_id) = make_waiter(&mut engine);
    let (target_id, target_call_id) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id,
            wait: AgentWait::new(waiter_id, tool_id, WaitMode::NonBlocking),
        })
        .unwrap();
    let ready = engine
        .handle(Notice::FreeAgent {
            agent_id: target_id,
        })
        .unwrap();
    assert!(matches!(
        ready.as_slice(),
        [
            Ready::AgentsFreed { .. },
            Ready::NotifyAgent {
                kind: AgentNoticeKind::Freed,
                ..
            }
        ]
    ));
}

#[test]
fn spawn_creates_independent_roots_and_free_invalidates_late_tokens() {
    let mut engine = AgentEngine::default();
    let (first_id, first_call) = spawn(&mut engine, false);
    let (second_id, _) = spawn(&mut engine, false);

    assert_ne!(first_id, second_id);
    assert_eq!(
        engine
            .handle(Notice::FreeAgent {
                agent_id: first_id.clone(),
            })
            .unwrap(),
        vec![Ready::AgentsFreed {
            agents: vec![first_id.clone()],
        }]
    );
    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: first_id.clone(),
            call_id: first_call,
            tools: Vec::new(),
        }),
        Err(Error::UnknownAgent { agent_id: first_id })
    );
    assert!(engine.agents.contains_key(&second_id));
}

#[test]
fn free_middle_node_removes_only_its_subtree_in_root_first_order() {
    let mut engine = AgentEngine::default();
    let (root_id, _, root_tool) = make_waiter(&mut engine);
    let middle_ready = engine
        .handle(Notice::AttachAgent {
            parent_id: root_id.clone(),
            call_id: root_tool,
            wait_mode: WaitMode::NonBlocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: true,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: middle_id,
            call_id: middle_call,
            ..
        },
    ] = middle_ready.as_slice()
    else {
        panic!("expected middle model call");
    };
    let leaf_tool = ToolCallId::new("leaf".to_string());
    engine
        .handle(Notice::ModelFinish {
            agent_id: middle_id.clone(),
            call_id: middle_call.clone(),
            tools: vec![ToolCallRef::new(
                leaf_tool.clone(),
                ToolSpecId::call_agent(),
            )],
        })
        .unwrap();
    let leaf_ready = engine
        .handle(Notice::AttachAgent {
            parent_id: middle_id.clone(),
            call_id: leaf_tool,
            wait_mode: WaitMode::Blocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: leaf_id, ..
        },
    ] = leaf_ready.as_slice()
    else {
        panic!("expected leaf model call");
    };

    let freed = engine
        .handle(Notice::FreeAgent {
            agent_id: middle_id.clone(),
        })
        .unwrap();
    assert!(matches!(
        freed.first(),
        Some(Ready::AgentsFreed { agents })
            if agents == &vec![middle_id.clone(), leaf_id.clone()]
    ));
    assert!(engine.agents.contains_key(&root_id));
    assert!(!engine.agents.contains_key(middle_id));
    assert!(!engine.agents.contains_key(leaf_id));
}

#[test]
fn cancel_notifies_watches_without_releasing_descendants() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, parent_tool) = make_waiter(&mut engine);
    let child_ready = engine
        .handle(Notice::AttachAgent {
            parent_id,
            call_id: parent_tool,
            wait_mode: WaitMode::Blocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: child_id, ..
        },
    ] = child_ready.as_slice()
    else {
        panic!("expected child");
    };

    let ready = engine
        .handle(Notice::Cancel {
            agent_id: child_id.clone(),
        })
        .unwrap();
    assert!(matches!(
        ready.as_slice(),
        [
            Ready::Standby { .. },
            Ready::NotifyAgent {
                kind: AgentNoticeKind::Cancelled,
                ..
            }
        ]
    ));
    assert!(engine.agents.contains_key(child_id));
}

#[test]
fn one_run_notifies_multiple_watches_once() {
    let mut engine = AgentEngine::default();
    let (first_waiter, _, first_tool) = make_waiter(&mut engine);
    let (second_waiter, _, second_tool) = make_waiter(&mut engine);
    let (target_id, target_call) = spawn(&mut engine, false);

    for wait in [
        AgentWait::new(first_waiter, first_tool, WaitMode::NonBlocking),
        AgentWait::new(second_waiter, second_tool, WaitMode::NonBlocking),
    ] {
        engine
            .handle(Notice::WatchAgent {
                target_id: target_id.clone(),
                target_call_id: target_call.clone(),
                wait,
            })
            .unwrap();
    }

    let ready = engine
        .handle(Notice::ModelFinish {
            agent_id: target_id.clone(),
            call_id: target_call,
            tools: Vec::new(),
        })
        .unwrap();
    assert_eq!(ready.len(), 3);
    assert!(
        ready[1..]
            .iter()
            .all(|item| matches!(item, Ready::NotifyAgent { .. }))
    );
    assert_eq!(
        engine
            .handle(Notice::Cancel {
                agent_id: target_id,
            })
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn non_blocking_notification_finish_does_not_advance_waiter() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (target_id, target_call) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(
                waiter_id.clone(),
                waiter_tool.clone(),
                WaitMode::NonBlocking,
            ),
        })
        .unwrap();
    assert_eq!(
        engine
            .handle(Notice::ToolFinish {
                agent_id: waiter_id.clone(),
                call_id: waiter_tool,
            })
            .unwrap(),
        vec![Ready::Standby {
            agent_id: waiter_id.clone(),
        }]
    );
    let ready = engine
        .handle(Notice::ModelFinish {
            agent_id: target_id,
            call_id: target_call,
            tools: Vec::new(),
        })
        .unwrap();
    let Ready::NotifyAgent { watch_id, .. } = &ready[1] else {
        panic!("expected notification");
    };
    assert!(
        engine
            .handle(Notice::NotifyAgentFinish {
                watch_id: watch_id.clone(),
            })
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        engine.handle(Notice::ToolFinish {
            agent_id: waiter_id,
            call_id: ToolCallId::new("late".to_string()),
        }),
        Err(Error::UnacceptableAgentOperation { .. })
    ));
}

#[test]
fn watch_rejects_wrong_round_self_wait_and_invalid_tool_call_atomically() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (target_id, target_call) = spawn(&mut engine, false);
    let wrong_call = ModelCallId::new();

    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: wrong_call,
            wait: AgentWait::new(waiter_id.clone(), waiter_tool.clone(), WaitMode::Blocking,),
        }),
        Err(Error::TargetNotRunning {
            agent_id: target_id.clone(),
        })
    );
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: waiter_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), waiter_tool.clone(), WaitMode::Blocking,),
        }),
        Err(Error::AgentCannotWatchSelf {
            agent_id: waiter_id.clone(),
        })
    );
    let invalid = ToolCallId::new("invalid".to_string());
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), invalid.clone(), WaitMode::Blocking),
        }),
        Err(Error::InvalidAgentWait {
            agent_id: waiter_id.clone(),
            call_id: invalid,
        })
    );
    assert!(
        engine
            .handle(Notice::WatchAgent {
                target_id,
                target_call_id: target_call,
                wait: AgentWait::new(waiter_id, waiter_tool, WaitMode::Blocking),
            })
            .unwrap()
            .is_empty()
    );
}

#[test]
fn freeing_busy_target_makes_later_call_unknown() {
    let mut engine = AgentEngine::default();
    let (target_id, _) = spawn(&mut engine, false);
    let ready = engine
        .handle(Notice::CallAgent {
            agent_id: target_id.clone(),
            wait: None,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [Ready::RetryLater { .. }] = ready.as_slice() else {
        panic!("expected retry");
    };
    assert_eq!(
        engine
            .handle(Notice::FreeAgent {
                agent_id: target_id.clone(),
            })
            .unwrap(),
        vec![Ready::AgentsFreed {
            agents: vec![target_id.clone()],
        }]
    );
    assert_eq!(
        engine.handle(Notice::CallAgent {
            agent_id: target_id.clone(),
            wait: None,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        }),
        Err(Error::UnknownAgent {
            agent_id: target_id,
        })
    );
}
