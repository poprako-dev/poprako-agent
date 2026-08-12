use crate::cell::id::ModelCallId;
use crate::engine::tool::call::ToolCallId;

/// Operation tokens emitted by an agent cell.
#[derive(Debug, PartialEq, Eq)]
pub enum Ready {
    /// Authorizes one model call.
    CallModel {
        /// The id of the authorized model call.
        call_id: ModelCallId,
    },

    /// Requests execution of the model's tool calls.
    CallTools {
        /// The tool call ids to execute.
        tools: Vec<ToolCallId>,
    },

    /// Reports that no operation is in flight.
    Standby,
}
