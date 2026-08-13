use std::fmt::{Display, Formatter};

use crate::cell::id::ModelCallId;
use crate::engine::id::AgentId;
use crate::engine::tool::ToolSpecId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::watch_id::WatchId;

/// A public operation kind accepted by an agent cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentOperation {
    /// Start a model call.
    CallModel,

    /// Complete a model call.
    ModelFinish,

    /// Complete a tool call.
    ToolFinish,
}

/// A routing or validation failure produced by the engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// A notification completion references no delivered watch.
    UnknownWatch {
        /// Unresolved watch identifier.
        watch_id: WatchId,
    },

    /// An agent attempted to subscribe to its own run.
    AgentCannotWatchSelf {
        /// Self-watching agent.
        agent_id: AgentId,
    },

    /// A wait does not reference a pending call-agent tool call.
    InvalidAgentWait {
        /// Agent expected to own the call.
        agent_id: AgentId,
        /// Invalid tool-call identifier.
        call_id: ToolCallId,
    },

    /// The requested target run is not active.
    TargetNotRunning {
        /// Agent without the requested active run.
        agent_id: AgentId,
    },

    /// The notice targets an agent not owned by this engine.
    UnknownAgent {
        /// Unresolved agent identifier.
        agent_id: AgentId,
    },

    /// A model-visible tool set contains a duplicate complete id.
    DuplicateToolSpec {
        /// Duplicate specification identifier.
        spec_id: ToolSpecId,
    },

    /// An external tool uses the engine-reserved embedded domain.
    ReservedToolDomain {
        /// Forbidden specification identifier.
        spec_id: ToolSpecId,
    },

    /// A model requested a tool not visible in its current call.
    UnauthorizedToolSpec {
        /// Unauthorized specification identifier.
        spec_id: ToolSpecId,
    },

    /// A model completion contains the same tool-call token more than once.
    DuplicateToolCall {
        /// Agent whose model returned the duplicate.
        agent_id: AgentId,
        /// Duplicate tool-call identifier.
        call_id: ToolCallId,
    },

    /// The operation is invalid for the addressed agent's current state.
    UnacceptableAgentOperation {
        /// Agent that rejected the operation.
        agent_id: AgentId,
        /// Rejected operation kind.
        operation: AgentOperation,
    },

    /// A model completion token does not identify the active call.
    UnknownModelCall {
        /// Agent addressed by the completion.
        agent_id: AgentId,
        /// Unknown model-call identifier.
        call_id: ModelCallId,
    },

    /// A tool completion token is not pending in the active round.
    UnknownToolCall {
        /// Agent addressed by the completion.
        agent_id: AgentId,
        /// Unknown tool-call identifier.
        call_id: ToolCallId,
    },

    /// An externally completed tool call is held by a blocking watch.
    BlockingAgentCallHeld {
        /// Agent owning the held call.
        agent_id: AgentId,
        /// Held tool-call identifier.
        call_id: ToolCallId,
    },

    /// A blocking watch would create a waiter-to-target cycle.
    AgentWaitCycle {
        /// Agent proposing the new outgoing edge.
        waiter_id: AgentId,
        /// Agent that would close the cycle.
        target_id: AgentId,
    },

    /// A cell emitted a token incompatible with the routed operation.
    UnexpectedCellReady {
        /// Agent that emitted the unexpected token.
        agent_id: AgentId,
    },
}

impl Display for Error {
    // Formats the complete public protocol failure.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:?}", self)
    }
}

impl std::error::Error for Error {}
