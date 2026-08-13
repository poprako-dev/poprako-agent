// Cross-component transition sequences.
mod lifecycle;
// Pure validation and protocol mapping helpers.
mod mapping;
// Per-agent cell and authorization state.
mod run;
// Fixed-parent agent ownership.
mod tree;
// One-shot completion subscriptions.
mod watch;
// Stable watch identifiers shared by protocol and watch state.
mod watch_id;

/// Engine protocol errors.
pub mod error;
/// Addressable agent identifiers.
pub mod id;
/// Operations accepted by the engine.
pub mod notice;
/// Addressed work emitted by the engine.
pub mod ready;
/// Tool specification and call identifiers.
pub mod tool;
/// Agent wait configuration.
pub mod wait;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::engine::id::AgentId;
use crate::engine::notice::Notice;
use crate::engine::run::AgentRun;
use crate::engine::tree::AgentTree;
use crate::engine::wait::AgentWait;
use crate::engine::watch::AgentWatch;

pub use crate::cell::id::ModelCallId;
pub use crate::engine::ready::AgentEngineResult;
pub use crate::engine::watch_id::WatchId;

/// Owns and advances agent lifecycle and watch state.
#[derive(Default)]
pub struct AgentEngine {
    /// Addressable agent execution state.
    agents: HashMap<AgentId, AgentRun>,
    /// Fixed ownership relationships.
    tree: AgentTree,
    /// Active and delivered subscriptions.
    watch: AgentWatch,
}

impl AgentEngine {
    /// Handles one addressed engine operation.
    pub fn handle(&mut self, notice: Notice) -> AgentEngineResult {
        //
        match notice {
            //
            Notice::SpawnAgent {
                tool_specs,
                enable_embedded_tools,
            } => lifecycle::spawn_agent(
                &mut self.agents,
                &mut self.tree,
                tool_specs,
                enable_embedded_tools,
            ),

            Notice::AttachAgent {
                parent_id,
                call_id,
                wait_mode,
                tool_specs,
                enable_embedded_tools,
            } => lifecycle::attach_agent(
                &mut self.agents,
                &mut self.tree,
                &mut self.watch,
                AgentWait::new(parent_id, call_id, wait_mode),
                tool_specs,
                enable_embedded_tools,
            ),

            Notice::CallAgent {
                agent_id,
                wait,
                tool_specs,
                enable_embedded_tools,
            } => lifecycle::call_agent(
                &mut self.agents,
                &mut self.watch,
                agent_id,
                wait,
                tool_specs,
                enable_embedded_tools,
            ),

            Notice::WatchAgent {
                target_id,
                target_call_id,
                wait,
            } => lifecycle::watch_agent(
                &mut self.agents,
                &mut self.watch,
                target_id,
                target_call_id,
                wait,
            ),

            Notice::NotifyAgentFinish { watch_id } => {
                lifecycle::notify_finish(&mut self.agents, &mut self.watch, watch_id)
            }

            Notice::FreeAgent { agent_id } => {
                lifecycle::free_agent(&mut self.agents, &mut self.tree, &mut self.watch, agent_id)
            }

            Notice::ModelFinish {
                agent_id,
                call_id,
                tools,
            } => {
                lifecycle::model_finish(&mut self.agents, &mut self.watch, agent_id, call_id, tools)
            }

            Notice::ToolFinish { agent_id, call_id } => {
                lifecycle::finish_tool(&mut self.agents, &mut self.watch, agent_id, call_id)
            }

            Notice::Cancel { agent_id } => {
                lifecycle::cancel_agent(&mut self.agents, &mut self.watch, agent_id)
            }
        }
    }
}
