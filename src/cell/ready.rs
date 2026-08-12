use crate::cell::id::{ModelCallId, ToolCallId};

/// Operation tokens emitted by an agent cell.
#[derive(Debug, PartialEq, Eq)]
pub enum Ready {
    /// Authorizes one model call.
    CallModel { call_id: ModelCallId },
    /// Requests execution of the model's tool calls.
    CallTools { tools: Vec<ToolCallId> },
    /// Reports that no operation is in flight.
    Standby,
}
