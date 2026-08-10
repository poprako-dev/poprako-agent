use crate::cell::context::Context;
use crate::cell::context::message::Message;
use crate::cell::context::tool::call::ToolCall;
use crate::cell::error::Error;
use crate::cell::notice::Notice;
use crate::cell::ready::Ready;
use crate::cell::state::State;

pub mod error;

pub mod context;
pub mod state;

pub mod notice;
pub mod ready;

pub struct AgentCell<C>
where
    C: Context,
{
    state: State<<<C::Message as Message>::ToolCall as ToolCall>::Id>,

    context: C,
    buffer: Vec<<C::Message as Message>::Invocation>,
}

impl<C> AgentCell<C>
where
    C: Context,
{
    pub fn handle(
        &mut self,
        notice: Notice<C>,
    ) -> Result<Vec<Ready<C>>, Error<<<C::Message as Message>::ToolCall as ToolCall>::Id>> {
        todo!()
    }
}

impl<C> From<C> for AgentCell<C>
where
    C: Context,
{
    fn from(value: C) -> Self {
        Self {
            state: State::Standby,
            context: value,
            buffer: Default::default(),
        }
    }
}

impl<C> Default for AgentCell<C>
where
    C: Context + Default,
{
    fn default() -> Self {
        Self {
            state: State::Standby,
            context: Default::default(),
            buffer: Default::default(),
        }
    }
}
