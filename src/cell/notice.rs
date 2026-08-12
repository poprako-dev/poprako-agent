use crate::cell::id::{ModelCallId, ToolCallId};

/// An operation request or completion delivered to an agent cell.
pub enum Notice {
    /// Requests a new model-call token.
    CallModel,
    /// Reports a model completion and its requested tool call ids.
    ModelFinish {
        call_id: ModelCallId,
        tools: Vec<ToolCallId>,
    },
    /// Reports completion of one pending tool call.
    ToolFinish { call_id: ToolCallId },
    /// Cancels all in-flight operations.
    Cancel,
}
