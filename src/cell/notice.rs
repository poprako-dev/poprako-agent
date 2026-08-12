use crate::cell::id::ModelCallId;
use crate::engine::tool::call::ToolCallId;

/// An operation request or completion delivered to an agent cell.
pub enum Notice {
    /// Requests a new model-call token.
    CallModel,

    /// Reports a model completion and its requested tool call ids.
    ModelFinish {
        /// The id of the completed model call.
        call_id: ModelCallId,
        /// The tool call ids requested by the model.
        tools: Vec<ToolCallId>,
    },

    /// Reports completion of one pending tool call.
    ToolFinish {
        /// The id of the completed tool call.
        call_id: ToolCallId,
    },

    /// Cancels all in-flight operations.
    Cancel,
}
