use crate::engine::id::AgentId;
use crate::engine::tool::call::ToolCallId;

/// Whether completion of an agent call completes the waiter's tool call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitMode {
    /// Keep the tool call pending until notification processing completes.
    Blocking,

    /// Observe completion without changing the waiter's cell.
    NonBlocking,
}

/// Describes the agent tool call waiting for another agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentWait {
    /// Agent owning the waiting tool call.
    waiter_id: AgentId,
    /// Tool call associated with the wait.
    call_id: ToolCallId,
    /// Completion behavior.
    mode: WaitMode,
}

impl AgentWait {
    /// Creates a wait for one agent tool call.
    pub fn new(waiter_id: AgentId, call_id: ToolCallId, mode: WaitMode) -> Self {
        //
        Self {
            waiter_id,
            call_id,
            mode,
        }
    }

    /// Returns the waiting agent.
    pub fn waiter_id(&self) -> &AgentId {
        &self.waiter_id
    }

    /// Returns the waiting tool call.
    pub fn call_id(&self) -> &ToolCallId {
        &self.call_id
    }

    /// Returns the wait behavior.
    pub fn mode(&self) -> WaitMode {
        self.mode
    }
}
