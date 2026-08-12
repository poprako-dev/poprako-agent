use crate::cell::id::ModelCallId;
use crate::engine::id::AgentId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};

/// Addressed work emitted by the agent engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Ready {
    /// Authorizes one model call with its final visible tool set.
    CallModel {
        /// The agent authorized to call the model.
        agent_id: AgentId,
        /// The issued model-call token.
        call_id: ModelCallId,
        /// The final tool specifications visible to the model.
        tool_specs: Vec<ToolSpecId>,
    },

    /// Requests execution of ordinary tool calls.
    CallTools {
        /// The agent that requested the tools.
        agent_id: AgentId,
        /// Ordinary tool calls to execute.
        tools: Vec<ToolCallRef>,
    },

    /// Requests external handling of an embedded agent call.
    CallAgent {
        /// The agent that requested another agent.
        agent_id: AgentId,
        /// The parent tool-call token completed by the external coordinator.
        call_id: ToolCallId,
    },

    /// Reports that one agent has no operation in flight.
    Standby {
        /// The agent with no operation in flight.
        agent_id: AgentId,
    },
}
