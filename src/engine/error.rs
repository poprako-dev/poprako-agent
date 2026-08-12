use crate::cell::error::Error as CellError;
use crate::engine::id::AgentId;
use crate::engine::tool::ToolSpecId;
use crate::engine::tool::call::ToolCallId;

/// A routing or validation failure produced by the engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The notice targets an agent not owned by this engine.
    UnknownAgent {
        /// The unresolved agent id.
        agent_id: AgentId,
    },

    /// A model-visible tool set contains a duplicate complete id.
    DuplicateToolSpec {
        /// The duplicate specification id.
        spec_id: ToolSpecId,
    },

    /// An external tool uses the engine-reserved embedded domain.
    ReservedToolDomain {
        /// The forbidden specification id.
        spec_id: ToolSpecId,
    },

    /// A model requested a tool not visible in its current call.
    UnauthorizedToolSpec {
        /// The specification id not authorized for the call.
        spec_id: ToolSpecId,
    },

    /// A model completion contains the same tool-call token more than once.
    DuplicateToolCall {
        /// The duplicate tool-call token.
        call_id: ToolCallId,
    },

    /// The addressed cell rejected its operation notice.
    AgentCell {
        /// The cell that rejected the notice.
        agent_id: AgentId,
        /// The cell protocol failure.
        source: CellError,
    },

    /// A cell emitted a token incompatible with the routed operation.
    UnexpectedCellReady {
        /// The cell that emitted the unexpected token.
        agent_id: AgentId,
    },
}
