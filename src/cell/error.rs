use crate::cell::id::ModelCallId;
use crate::engine::tool::call::ToolCallId;

/// A completion notice whose acceptance depends on the current state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    /// A model-call request notice.
    CallModel,

    /// A model-completion notice.
    ModelFinish,

    /// A tool-completion notice.
    ToolFinish,
}

/// A protocol error produced by an agent cell.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The notice cannot be accepted in the current state.
    UnacceptableNotice {
        /// The kind of notice that was rejected.
        notice: NoticeKind,
    },

    /// A model completion does not belong to the active model call.
    UnknownModelCall {
        /// The id that does not match the active model call.
        call_id: ModelCallId,
    },

    /// A tool completion does not belong to the current model turn.
    UnknownToolCall {
        /// The id that does not match a pending tool call.
        call_id: ToolCallId,
    },

    /// A model completion contains the same tool call id more than once.
    DuplicateToolCall {
        /// The tool call id that appears more than once.
        call_id: ToolCallId,
    },
}
