use crate::cell::id::ModelCallId;
use crate::engine::id::AgentId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};
use crate::engine::wait::{AgentWait, WaitMode};
use crate::engine::watch_id::WatchId;

/// An operation delivered to the agent engine.
#[derive(Clone, Debug)]
pub enum Notice {
    /// Creates and starts an unattached root agent.
    SpawnAgent {
        /// External tools visible to the model.
        tool_specs: Vec<ToolSpecId>,
        /// Whether embedded tools are visible.
        enable_embedded_tools: bool,
    },

    /// Creates a child, attaches it to a parent, and starts it.
    AttachAgent {
        /// Fixed parent of the new agent.
        parent_id: AgentId,
        /// Parent call-agent tool call.
        call_id: ToolCallId,
        /// Completion behavior for the parent.
        wait_mode: WaitMode,
        /// External tools visible to the child.
        tool_specs: Vec<ToolSpecId>,
        /// Whether embedded tools are visible.
        enable_embedded_tools: bool,
    },

    /// Starts an existing agent without changing its parent.
    CallAgent {
        /// Existing agent to start.
        agent_id: AgentId,
        /// Optional agent waiting for this run.
        wait: Option<AgentWait>,
        /// External tools visible to the model.
        tool_specs: Vec<ToolSpecId>,
        /// Whether embedded tools are visible.
        enable_embedded_tools: bool,
    },

    /// Subscribes an additional waiter to a specific active run.
    WatchAgent {
        /// Agent whose run is observed.
        target_id: AgentId,
        /// Exact active model call identifying the run.
        target_call_id: ModelCallId,
        /// Waiting agent tool call and behavior.
        wait: AgentWait,
    },

    /// Reports that processing an agent notification finished.
    NotifyAgentFinish {
        /// Delivered watch identifier.
        watch_id: WatchId,
    },

    /// Recursively releases an agent and its descendants.
    FreeAgent {
        /// Root of the released subtree.
        agent_id: AgentId,
    },

    /// Completes one model call.
    ModelFinish {
        /// Agent whose model completed.
        agent_id: AgentId,
        /// Completed model call identifier.
        call_id: ModelCallId,
        /// Tool calls requested by the model.
        tools: Vec<ToolCallRef>,
    },

    /// Completes one pending tool call.
    ToolFinish {
        /// Agent owning the tool call.
        agent_id: AgentId,
        /// Completed tool call identifier.
        call_id: ToolCallId,
    },

    /// Cancels only the addressed agent's current run.
    Cancel {
        /// Agent to return to standby.
        agent_id: AgentId,
    },
}
