use std::fmt;

use crate::cell::context::Context;
use crate::cell::error::Error as AgentCellError;
use crate::cell::id::AgentId;

/// An error produced while routing or advancing an agent cell.
pub enum Error<C>
where
    C: Context,
{
    /// The notice targeted an id that is not owned by this engine.
    UnknownAgent {
        /// The unresolved target id.
        agent_id: AgentId,
    },
    /// The target cell rejected its typed notice.
    AgentCell {
        /// The cell that rejected the notice.
        agent_id: AgentId,
        /// The original cell protocol error, including rejected artifacts.
        source: AgentCellError<C>,
    },
}

impl<C> fmt::Debug for Error<C>
where
    C: Context,
    AgentCellError<C>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAgent { agent_id } => f
                .debug_struct("UnknownAgent")
                .field("agent_id", agent_id)
                .finish(),
            Self::AgentCell { agent_id, source } => f
                .debug_struct("AgentCell")
                .field("agent_id", agent_id)
                .field("source", source)
                .finish(),
        }
    }
}

impl<C> fmt::Display for Error<C>
where
    C: Context,
    AgentCellError<C>: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAgent { agent_id } => write!(f, "unknown agent: {}", agent_id),
            Self::AgentCell { agent_id, source } => {
                write!(f, "agent {} rejected notice: {}", agent_id, source)
            }
        }
    }
}
