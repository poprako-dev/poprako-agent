use crate::cell::context::Context;
use crate::cell::context::message::Message;
use crate::cell::context::tool::call::ToolCall;
use crate::cell::notice::Notice;
use std::fmt;

pub enum Error<C>
where
    C: Context,
{
    UnacceptableNotice {
        notice: Notice<C>,
    },
    UnknownToolCall {
        call_id: <<C::Message as Message>::ToolCall as ToolCall>::Id,
    },
    DuplicateToolCall {
        call_id: <<C::Message as Message>::ToolCall as ToolCall>::Id,
    },
}

impl<C> fmt::Debug for Error<C>
where
    C: Context,
    Notice<C>: fmt::Debug,
    <<C::Message as Message>::ToolCall as ToolCall>::Id: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnacceptableNotice { notice } => f
                .debug_struct("UnacceptableNotice")
                .field("notice", notice)
                .finish(),
            Self::UnknownToolCall { call_id } => f
                .debug_struct("UnknownToolCall")
                .field("call_id", call_id)
                .finish(),
            Self::DuplicateToolCall { call_id } => f
                .debug_struct("DuplicateToolCall")
                .field("call_id", call_id)
                .finish(),
        }
    }
}

impl<C> fmt::Display for Error<C>
where
    C: Context,
    Notice<C>: fmt::Display,
    <<C::Message as Message>::ToolCall as ToolCall>::Id: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnacceptableNotice { notice } => write!(f, "unacceptable notice: {}", notice),
            Self::UnknownToolCall { call_id } => write!(f, "unknown tool call: {}", call_id),
            Self::DuplicateToolCall { call_id } => write!(f, "duplicate tool call: {}", call_id),
        }
    }
}
