use std::collections::HashSet;

use crate::cell::id::ModelCallId;
use crate::engine::tool::call::ToolCallId;

/// The control state of one agent execution loop.
pub enum State {
    /// No operation is in flight.
    Standby,

    /// A model call is in flight.
    WaitModel {
        /// The id of the in-flight model call.
        call_id: ModelCallId,
    },

    /// Tool calls are in flight.
    WaitTools {
        /// The pending tool call ids.
        tools: HashSet<ToolCallId>,
    },
}
