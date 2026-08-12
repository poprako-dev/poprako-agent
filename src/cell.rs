// The private control-state model.
mod state;

/// Protocol errors produced by a cell.
pub mod error;
/// Identifiers correlating agent model calls.
pub mod id;
/// Operation notices accepted by a cell.
pub mod notice;
/// Operation tokens emitted by a cell.
pub mod ready;

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use crate::cell::error::{Error, NoticeKind};
use crate::cell::id::ModelCallId;
use crate::cell::state::State;
use crate::engine::tool::call::ToolCallId;

pub use notice::Notice;
pub use ready::Ready;

/// The result of advancing one agent cell notice.
pub type AgentCellResult = Result<Option<Ready>, Error>;

/// A context-free state machine for one agent execution loop.
pub struct AgentCell {
    /// The current control state.
    state: State,
}

impl AgentCell {
    /// Advances the cell by one notice.
    pub fn handle(&mut self, notice: Notice) -> AgentCellResult {
        //
        match notice {
            //
            Notice::CallModel => self.handle_call_model(),

            Notice::ModelFinish { call_id, tools } => self.handle_model(call_id, tools),

            Notice::ToolFinish { call_id } => self.handle_tool(call_id),

            Notice::Cancel => self.handle_cancel(),
        }
    }

    // Rejects a model-call request unless the cell is in standby.
    fn handle_call_model(&mut self) -> AgentCellResult {
        //
        if !matches!(self.state, State::Standby) {
            //
            return Err(Error::UnacceptableNotice {
                notice: NoticeKind::CallModel,
            });
        }

        let call_id = ModelCallId::new();

        self.state = State::WaitModel {
            call_id: call_id.clone(),
        };

        Ok(Some(Ready::CallModel { call_id }))
    }

    // Accepts a model completion when a model call is in flight.
    fn handle_model(&mut self, call_id: ModelCallId, tools: Vec<ToolCallId>) -> AgentCellResult {
        //
        let State::WaitModel {
            call_id: pending_call_id,
        } = &self.state
        else {
            //
            return Err(Error::UnacceptableNotice {
                notice: NoticeKind::ModelFinish,
            });
        };

        if pending_call_id != &call_id {
            return Err(Error::UnknownModelCall { call_id });
        }

        let mut pending = HashSet::with_capacity(tools.len());

        for tool_call_id in &tools {
            //
            if !pending.insert(tool_call_id.clone()) {
                //
                return Err(Error::DuplicateToolCall {
                    call_id: tool_call_id.clone(),
                });
            }
        }

        if tools.is_empty() {
            //
            self.state = State::Standby;

            return Ok(Some(Ready::Standby));
        }

        self.state = State::WaitTools { tools: pending };

        Ok(Some(Ready::CallTools { tools }))
    }

    // Accepts a tool completion when tool calls are in flight.
    fn handle_tool(&mut self, call_id: ToolCallId) -> AgentCellResult {
        //
        let State::WaitTools { tools } = &mut self.state else {
            //
            return Err(Error::UnacceptableNotice {
                notice: NoticeKind::ToolFinish,
            });
        };

        if !tools.contains(&call_id) {
            return Err(Error::UnknownToolCall { call_id });
        }

        tools.remove(&call_id);

        if !tools.is_empty() {
            return Ok(None);
        }

        self.state = State::Standby;

        Ok(Some(Ready::Standby))
    }

    // Invalidates all in-flight tokens and returns the cell to standby.
    fn handle_cancel(&mut self) -> AgentCellResult {
        //
        self.state = State::Standby;

        Ok(Some(Ready::Standby))
    }
}

impl Default for AgentCell {
    // Returns a cell in the standby state.
    fn default() -> Self {
        //
        Self {
            state: State::Standby,
        }
    }
}
