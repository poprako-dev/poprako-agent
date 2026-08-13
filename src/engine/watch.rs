use std::collections::{HashMap, HashSet};

use crate::cell::id::ModelCallId;
use crate::engine::error::Error;
use crate::engine::id::AgentId;
use crate::engine::ready::{AgentNoticeKind, Ready};
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};
use crate::engine::wait::{AgentWait, WaitMode};
use crate::engine::watch_id::WatchId;

/// One active or delivered one-shot subscription.
#[derive(Clone)]
pub struct Watch {
    /// Subscription identifier.
    id: WatchId,
    /// Observed agent.
    target_id: AgentId,
    /// Model call identifying the observed run.
    target_call_id: ModelCallId,
    /// Waiting tool call.
    wait: AgentWait,
}

impl Watch {
    /// Creates a one-shot subscription.
    pub fn new(
        id: WatchId,
        observed_id: AgentId,
        observed_call_id: ModelCallId,
        wait: AgentWait,
    ) -> Self {
        //
        Self {
            id,
            target_id: observed_id,
            target_call_id: observed_call_id,
            wait,
        }
    }

    /// Returns the watch identifier.
    pub fn id(&self) -> &WatchId {
        &self.id
    }

    /// Returns the observed agent.
    pub fn observed_id(&self) -> &AgentId {
        &self.target_id
    }

    /// Returns the waiting tool call.
    pub fn wait(&self) -> &AgentWait {
        &self.wait
    }
}

/// Tracks intercepted calls, active watches, and delivered notifications.
#[derive(Default)]
pub struct AgentWatch {
    /// Intercepted calls not yet bound to watches.
    calls: HashSet<(AgentId, ToolCallId)>,
    /// Watches waiting for run completion.
    active: Vec<Watch>,
    /// Delivered watches awaiting notification processing completion.
    notified: HashMap<WatchId, Watch>,
}

impl AgentWatch {
    /// Returns whether an intercepted call remains unbound.
    pub fn contains_call(&self, agent_id: &AgentId, call_id: &ToolCallId) -> bool {
        self.calls.contains(&(agent_id.clone(), call_id.clone()))
    }

    /// Removes a completed intercepted call.
    pub fn remove_call(&mut self, agent_id: &AgentId, call_id: &ToolCallId) {
        self.calls.remove(&(agent_id.clone(), call_id.clone()));
    }

    /// Removes all outgoing waits owned by one cancelled agent.
    pub fn remove_waiter(&mut self, agent_id: &AgentId) {
        //
        self.calls.retain(|(owner_id, _)| owner_id != agent_id);

        self.active
            .retain(|watch| watch.wait.waiter_id() != agent_id);

        self.notified
            .retain(|_, watch| watch.wait.waiter_id() != agent_id);
    }

    /// Binds and activates a watch, rejecting waiter-to-target cycles.
    pub fn try_bind(
        &mut self,
        observed_id: AgentId,
        observed_call_id: ModelCallId,
        wait: AgentWait,
    ) -> Result<(), Error> {
        //
        if wait.mode() == WaitMode::Blocking && self.creates_cycle(wait.waiter_id(), &observed_id) {
            //
            return Err(Error::AgentWaitCycle {
                waiter_id: wait.waiter_id().clone(),
                target_id: observed_id,
            });
        }

        self.add_watch(Watch::new(
            WatchId::new(),
            observed_id,
            observed_call_id,
            wait,
        ));

        Ok(())
    }

    /// Returns a delivered watch awaiting processing completion.
    pub fn notified(&self, watch_id: &WatchId) -> Option<&Watch> {
        self.notified.get(watch_id)
    }

    /// Removes a delivered watch after processing succeeds.
    pub fn remove_notified(&mut self, watch_id: &WatchId) {
        self.notified.remove(watch_id);
    }

    /// Returns whether a tool call is held by an active or delivered blocking watch.
    pub fn holds_blocking_call(&self, agent_id: &AgentId, call_id: &ToolCallId) -> bool {
        //
        let matches = |watch: &Watch| {
            //
            watch.wait.mode() == WaitMode::Blocking
                && watch.wait.waiter_id() == agent_id
                && watch.wait.call_id() == call_id
        };

        self.active.iter().any(matches) || self.notified.values().any(matches)
    }

    /// Removes watches involving released agents and returns external watches.
    pub fn remove_agents(&mut self, agents: &HashSet<AgentId>) -> Vec<Watch> {
        //
        self.calls
            .retain(|(agent_id, _)| !agents.contains(agent_id));

        self.notified
            .retain(|_, watch| !agents.contains(watch.wait.waiter_id()));

        let mut external = Vec::new();

        let active = std::mem::take(&mut self.active);

        for watch in active {
            //
            if !agents.contains(&watch.target_id) && !agents.contains(watch.wait.waiter_id()) {
                //
                self.active.push(watch);

                continue;
            }

            if agents.contains(&watch.target_id) && !agents.contains(watch.wait.waiter_id()) {
                //
                self.notified.insert(watch.id.clone(), watch.clone());

                external.push(watch);
            }
        }

        external
    }

    /// Converts all subscriptions for one run into delivered notices.
    pub fn notify_ready(
        &mut self,
        observed_id: AgentId,
        call_id: ModelCallId,
        kind: AgentNoticeKind,
    ) -> Vec<Ready> {
        //
        self.notify_target(&observed_id, &call_id)
            .into_iter()
            .map(|watch| Ready::NotifyAgent {
                watch_id: watch.id().clone(),
                waiter_id: watch.wait().waiter_id().clone(),
                target_id: watch.observed_id().clone(),
                call_id: watch.wait().call_id().clone(),
                kind,
            })
            .collect()
    }

    /// Separates ordinary tools from intercepted agent calls.
    pub fn map_tool_calls(&mut self, agent_id: AgentId, tools: Vec<ToolCallRef>) -> Vec<Ready> {
        //
        let mut ordinary = Vec::new();

        let mut ready = Vec::new();

        for tool in tools {
            //
            if tool.spec_id() == &ToolSpecId::call_agent() {
                //
                let call_id = tool.into_call_id();

                self.add_call(agent_id.clone(), call_id.clone());

                ready.push(Ready::CallAgent {
                    agent_id: agent_id.clone(),
                    call_id,
                });

                continue;
            }

            ordinary.push(tool);
        }

        if !ordinary.is_empty() {
            //
            ready.insert(
                0,
                Ready::CallTools {
                    agent_id,
                    tools: ordinary,
                },
            );
        }

        ready
    }

    // Returns whether adding a blocking waiter-to-target edge creates a cycle.
    fn creates_cycle(&self, waiter_id: &AgentId, observed_id: &AgentId) -> bool {
        //
        let mut pending = vec![observed_id];

        let mut visited = HashSet::new();

        while let Some(agent_id) = pending.pop() {
            //
            if agent_id == waiter_id {
                return true;
            }

            if !visited.insert(agent_id.clone()) {
                continue;
            }

            pending.extend(self.active.iter().filter_map(|watch| {
                //
                let is_edge =
                    watch.wait.mode() == WaitMode::Blocking && watch.wait.waiter_id() == agent_id;

                is_edge.then_some(&watch.target_id)
            }));
        }

        false
    }

    // Binds and activates a watch.
    fn add_watch(&mut self, watch: Watch) {
        //
        self.calls
            .remove(&(watch.wait.waiter_id().clone(), watch.wait.call_id().clone()));

        self.active.push(watch);
    }

    // Delivers all watches bound to one exact run.
    fn notify_target(&mut self, observed_id: &AgentId, call_id: &ModelCallId) -> Vec<Watch> {
        //
        let mut retained = Vec::with_capacity(self.active.len());

        let mut watches = Vec::new();

        for watch in self.active.drain(..) {
            //
            if &watch.target_id != observed_id || &watch.target_call_id != call_id {
                //
                retained.push(watch);

                continue;
            }

            self.notified.insert(watch.id.clone(), watch.clone());

            watches.push(watch);
        }

        self.active = retained;

        watches
    }

    // Records an intercepted call-agent tool call.
    fn add_call(&mut self, agent_id: AgentId, call_id: ToolCallId) {
        self.calls.insert((agent_id, call_id));
    }
}
