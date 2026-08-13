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
    /// Model call identifying the current run, if a model is active.
    model_call_id: Option<ModelCallId>,
}

impl AgentRun {
    /// Starts a model call and installs its authorized tool set on success.
    pub fn call_model(&mut self, activated_tools: HashSet<ToolSpecId>) -> Result<Ready, Error> {
        //
        let ready = self.cell.handle(Notice::CallModel)?;

        if let Ready::CallModel { call_id } = &ready {
            //
            self.activated_tools = activated_tools;

            self.model_call_id = Some(call_id.clone());
        }

        Ok(ready)
    }

    /// Completes the active model call.
    pub fn model_finish(
        &mut self,
        call_id: ModelCallId,
        tools: Vec<ToolCallId>,
    ) -> Result<Ready, Error> {
        self.cell.handle(Notice::ModelFinish { call_id, tools })
    }

    /// Completes one active tool call.
    pub fn tool_finish(&mut self, call_id: ToolCallId) -> Result<Ready, Error> {
        self.cell.handle(Notice::ToolFinish { call_id })
    }

    /// Cancels the active operation and clears its tool authorization.
    pub fn cancel(&mut self) -> Result<Ready, Error> {
        //
        let ready = self.cell.handle(Notice::Cancel)?;

        self.activated_tools.clear();

        self.model_call_id = None;

        Ok(ready)
    }

    /// Returns whether the active model call may use a tool specification.
    pub fn contains_tool(&self, spec_id: &ToolSpecId) -> bool {
        self.activated_tools.contains(spec_id)
    }

    /// Returns whether a tool call is pending in the current round.
    pub fn contains_tool_call(&self, call_id: &ToolCallId) -> bool {
        self.cell.contains_tool_call(call_id)
    }

    /// Clears the tool authorization after the agent reaches standby.
    pub fn clear_tools(&mut self) {
        //
        self.activated_tools.clear();

        self.model_call_id = None;
    }

    /// Returns the model call identifying the current run.
    pub fn model_call_id(&self) -> Option<&ModelCallId> {
        self.model_call_id.as_ref()
    }
}
