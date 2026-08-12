use std::collections::HashSet;

use crate::cell::AgentCell;
use crate::cell::error::Error;
use crate::cell::id::ModelCallId;
use crate::cell::notice::Notice;
use crate::cell::ready::Ready;
use crate::engine::tool::ToolSpecId;
use crate::engine::tool::call::ToolCallId;

/// The token state and active tool specifications for one agent.
#[derive(Default)]
pub struct AgentRun {
    /// The operation-token state machine.
    cell: AgentCell,
    /// Tool specifications authorized for the active model call.
    activated_tools: HashSet<ToolSpecId>,
}

impl AgentRun {
    /// Starts a model call and installs its authorized tool set on success.
    pub fn call_model(
        &mut self,
        activated_tools: HashSet<ToolSpecId>,
    ) -> Result<Option<Ready>, Error> {
        //
        let ready = self.cell.handle(Notice::CallModel)?;

        self.activated_tools = activated_tools;

        Ok(ready)
    }

    /// Completes the active model call.
    pub fn model_finish(
        &mut self,
        call_id: ModelCallId,
        tools: Vec<ToolCallId>,
    ) -> Result<Option<Ready>, Error> {
        self.cell.handle(Notice::ModelFinish { call_id, tools })
    }

    /// Completes one active tool call.
    pub fn tool_finish(&mut self, call_id: ToolCallId) -> Result<Option<Ready>, Error> {
        self.cell.handle(Notice::ToolFinish { call_id })
    }

    /// Cancels the active operation and clears its tool authorization.
    pub fn cancel(&mut self) -> Result<Option<Ready>, Error> {
        //
        let ready = self.cell.handle(Notice::Cancel)?;

        self.activated_tools.clear();

        Ok(ready)
    }

    /// Returns whether the active model call may use a tool specification.
    pub fn contains_tool(&self, spec_id: &ToolSpecId) -> bool {
        self.activated_tools.contains(spec_id)
    }

    /// Clears the tool authorization after the agent reaches standby.
    pub fn clear_tools(&mut self) {
        self.activated_tools.clear();
    }
}
