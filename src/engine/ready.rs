use crate::cell::context::Context;
use crate::cell::context::message::Message;
use crate::cell::id::AgentId;

/// Work emitted by the engine after advancing an addressed cell.
pub enum Ready<C>
where
    C: Context,
{
    /// Requests a model call for one cell.
    CallModel {
        /// The cell that must receive the model completion.
        agent_id: AgentId,
        /// The context snapshot passed to the model.
        context: C,
    },
    /// Requests a tool call for one cell.
    CallTool {
        /// The cell that must receive the tool completion.
        agent_id: AgentId,
        /// The typed call passed to the tool executor.
        tool_call: <C::Message as Message>::ToolCall,
    },
    /// Reports that one cell completed its current invocation.
    Finish {
        /// The cell that completed.
        agent_id: AgentId,
        /// The typed final model artifact.
        artifact: <C::Message as Message>::ModelArtifact,
    },
    /// Reports that one cell returned to standby after cancellation.
    Cancel {
        /// The cell that was cancelled.
        agent_id: AgentId,
    },
}
