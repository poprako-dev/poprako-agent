use crate::cell::context::Context;
use crate::cell::context::message::Message;
use crate::cell::context::model::ModelArtifact as _;
use crate::cell::context::tool::call::{ToolArtifact as _, ToolCall};
use crate::cell::error::Error;
use crate::cell::notice::Notice;
use crate::cell::ready::Ready;
use crate::cell::state::State;

pub mod error;
pub mod id;

pub mod context;
pub mod state;

pub mod notice;
pub mod ready;

#[cfg(test)]
mod tests;

pub struct AgentCell<C>
where
    C: Context,
{
    state: State<<<C::Message as Message>::ToolCall as ToolCall>::Id>,

    context: C,
    buffer: Vec<<C::Message as Message>::Invocation>,
}

/// The result of handling one notice: ready actions or a protocol error.
pub type AgentCellRest<C> = Result<Vec<Ready<C>>, Error<C>>;

impl<C> AgentCell<C>
where
    C: Context,
{
    pub fn handle(&mut self, notice: Notice<C>) -> AgentCellRest<C> {
        match notice {
            Notice::Invocate { invocation } => self.handle_invocate(invocation),
            Notice::Model { artifact, context } => self.handle_model(artifact, context),
            Notice::Tool { artifact } => self.handle_tool(artifact),
            Notice::Cancel => self.handle_cancel(),
        }
    }

    fn handle_invocate(
        &mut self,
        invocation: <C::Message as Message>::Invocation,
    ) -> AgentCellRest<C> {
        if !matches!(&self.state, State::Standby) {
            // Preserve the active operation's context and defer this invocation.
            self.buffer.push(invocation);

            return Ok(Vec::new());
        }

        self.context.append(invocation.into());
        self.state = State::WaitModel;

        Ok(vec![Ready::CallModel {
            context: self.context.clone(),
        }])
    }

    fn handle_model(
        &mut self,
        artifact: <C::Message as Message>::ModelArtifact,
        context: Option<C>,
    ) -> AgentCellRest<C> {
        if !matches!(&self.state, State::WaitModel) {
            return Err(Error::UnacceptableNotice {
                notice: Notice::Model { artifact, context },
            });
        }

        let tool_calls = artifact.tool_calls().to_vec();

        for (index, tool_call) in tool_calls.iter().enumerate() {
            let duplicate = tool_calls[..index]
                .iter()
                .any(|existing| existing.id() == tool_call.id());

            if duplicate {
                return Err(Error::DuplicateToolCall {
                    call_id: tool_call.id().clone(),
                });
            }
        }

        if let Some(context) = context {
            self.context = context;
        }

        let finish_artifact = artifact.clone();

        self.context.append(artifact.into());

        if !tool_calls.is_empty() {
            let pending = tool_calls
                .iter()
                .map(|tool_call| tool_call.id().clone())
                .collect();

            self.state = State::WaitTools { pending };

            let ready = tool_calls
                .into_iter()
                .map(|tool_call| Ready::CallTool { tool_call })
                .collect();

            return Ok(ready);
        }

        if self.buffer.is_empty() {
            self.state = State::Standby;

            return Ok(vec![Ready::Finish {
                artifact: finish_artifact,
            }]);
        }

        for invocation in self.buffer.drain(..) {
            self.context.append(invocation.into());
        }

        self.state = State::WaitModel;

        Ok(vec![Ready::CallModel {
            context: self.context.clone(),
        }])
    }

    fn handle_tool(&mut self, artifact: <C::Message as Message>::ToolArtifact) -> AgentCellRest<C> {
        let State::WaitTools { pending } = &mut self.state else {
            return Err(Error::UnacceptableNotice {
                notice: Notice::Tool { artifact },
            });
        };

        let call_id = artifact.call_id().clone();

        let Some(index) = pending.iter().position(|pending| pending == &call_id) else {
            return Err(Error::UnknownToolCall { call_id });
        };

        pending.remove(index);

        let is_complete = pending.is_empty();

        self.context.append(artifact.into());

        if !is_complete {
            return Ok(Vec::new());
        }

        for invocation in self.buffer.drain(..) {
            self.context.append(invocation.into());
        }

        self.state = State::WaitModel;

        Ok(vec![Ready::CallModel {
            context: self.context.clone(),
        }])
    }

    fn handle_cancel(&mut self) -> AgentCellRest<C> {
        self.buffer.clear();
        self.state = State::Standby;

        Ok(vec![Ready::Cancel])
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
