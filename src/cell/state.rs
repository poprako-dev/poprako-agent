use std::collections::HashSet;

use crate::cell::id::{ModelCallId, ToolCallId};

/// The control state of one agent execution loop.
pub enum State {
    Standby,
    WaitModel { call_id: ModelCallId },
    WaitTools { tools: HashSet<ToolCallId> },
}
