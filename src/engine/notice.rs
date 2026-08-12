use crate::cell::id::ModelCallId;
use crate::engine::id::AgentId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};

/// An operation delivered to the agent engine.
pub enum Notice {
    /// Creates or activates an agent and requests a model-call token.
    CallModel {
        /// `None` creates an agent; `Some` activates an existing agent.
        agent_id: Option<AgentId>,
        /// External tool specifications visible to this model call.
        tool_specs: Vec<ToolSpecId>,
        /// Whether the engine adds its embedded tool specifications.
        enable_embedded_tools: bool,
    },

    /// Reports a model completion and its typed tool-call references.
    ModelFinish {
        /// The agent whose model call completed.
        agent_id: AgentId,
        /// The completed model-call token.
        call_id: ModelCallId,
        /// Tool calls requested by the model.
        tools: Vec<ToolCallRef>,
    },

    /// Reports completion of one pending tool call.
    ToolFinish {
        /// The agent whose tool call completed.
        agent_id: AgentId,
        /// The completed tool-call token.
        call_id: ToolCallId,
    },

    /// Cancels all in-flight operations for one agent.
    Cancel {
        /// The agent to return to standby.
        agent_id: AgentId,
    },
}
