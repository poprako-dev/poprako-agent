use crate::cell::id::ModelCallId;
use crate::engine::error::Error;
use crate::engine::id::AgentId;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};
use crate::engine::watch_id::WatchId;

/// Result of handling one engine notice.
pub type AgentEngineResult = Result<Vec<Ready>, Error>;

/// Reason an observed agent run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentNoticeKind {
    /// The run completed normally.
    Standby,

    /// The run was cancelled.
    Cancelled,

    /// The agent was released.
    Freed,
}

/// Addressed work emitted by the agent engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Ready {
    /// Authorizes one model call.
    CallModel {
        /// Agent authorized to call the model.
        agent_id: AgentId,
        /// Issued model call identifier.
        call_id: ModelCallId,
        /// Final visible tool set.
        tool_specs: Vec<ToolSpecId>,
    },

    /// Requests execution of ordinary tools.
    CallTools {
        /// Agent requesting tools.
        agent_id: AgentId,
        /// Ordinary tool calls.
        tools: Vec<ToolCallRef>,
    },

    /// Requests external handling of an embedded agent call.
    CallAgent {
        /// Agent owning the embedded call.
        agent_id: AgentId,
        /// Embedded tool call identifier.
        call_id: ToolCallId,
    },

    /// Reports an idle agent.
    Standby {
        /// Agent with no operation in flight.
        agent_id: AgentId,
    },

    /// Delivers a one-shot observed-run notification.
    NotifyAgent {
        /// Watch whose notification must be processed.
        watch_id: WatchId,
        /// Agent receiving the notification.
        waiter_id: AgentId,
        /// Observed agent.
        target_id: AgentId,
        /// Waiter's original tool call.
        call_id: ToolCallId,
        /// Reason the observed run ended.
        kind: AgentNoticeKind,
    },

    /// Reports that a call can be retried after its target becomes standby.
    RetryLater {
        /// Busy agent.
        target_id: AgentId,
    },

    /// Reports agents removed in root-first order.
    AgentsFreed {
        /// Released subtree in root-first order.
        agents: Vec<AgentId>,
    },
}
