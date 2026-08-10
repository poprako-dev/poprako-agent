use crate::cell::context::Context;
use crate::cell::context::message::Message;
use crate::cell::id::AgentId;

/// An operation addressed to the agent engine.
pub enum Notice<C>
where
    C: Context,
{
    /// Invokes an existing cell or creates a new cell before invoking it.
    Invocate {
        /// `None` creates a new cell; `Some` routes to the identified cell.
        agent_id: Option<AgentId>,
        /// The typed invocation appended to the target cell.
        invocation: <C::Message as Message>::Invocation,
    },
    /// Delivers a model completion to an existing cell.
    Model {
        /// The cell waiting for the model completion.
        agent_id: AgentId,
        /// The typed model artifact produced by the model.
        artifact: <C::Message as Message>::ModelArtifact,
        /// An optional replacement context produced alongside the artifact.
        context: Option<C>,
    },
    /// Delivers a tool completion to an existing cell.
    Tool {
        /// The cell waiting for the tool completion.
        agent_id: AgentId,
        /// The typed tool artifact produced by the tool.
        artifact: <C::Message as Message>::ToolArtifact,
    },
    /// Cancels the active operation of an existing cell.
    Cancel {
        /// The cell whose active operation is cancelled.
        agent_id: AgentId,
    },
}
