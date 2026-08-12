use crate::cell::id::{ModelCallId, ToolCallId};

/// A completion notice whose acceptance depends on the current state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    CallModel,
    ModelFinish,
    ToolFinish,
}

/// A protocol error produced by an agent cell.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The notice cannot be accepted in the current state.
    UnacceptableNotice { notice: NoticeKind },
    /// A model completion does not belong to the active model call.
    UnknownModelCall { call_id: ModelCallId },
    /// A tool completion does not belong to the current model turn.
    UnknownToolCall { call_id: ToolCallId },
    /// A model completion contains the same tool call id more than once.
    DuplicateToolCall { call_id: ToolCallId },
}
