// Per-agent token and authorization state.
mod run;

/// Engine protocol errors.
pub mod error;
/// Addressable agent identifiers.
pub mod id;
/// Operations accepted by the engine.
pub mod notice;
/// Addressed work emitted by the engine.
pub mod ready;
/// Tool specification and call identifiers.
pub mod tool;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use crate::cell::ready::Ready as CellReady;
use crate::engine::error::Error;
use crate::engine::id::AgentId;
use crate::engine::notice::Notice;
use crate::engine::ready::Ready;
use crate::engine::run::AgentRun;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId};

pub use crate::cell::id::ModelCallId;

/// The result of handling one engine notice.
pub type AgentEngineResult = Result<Vec<Ready>, Error>;

/// Owns and advances addressable agent cells.
#[derive(Default)]
pub struct AgentEngine {
    /// Cells owned by this engine, indexed by stable agent id.
    agents: HashMap<AgentId, AgentRun>,
}

impl AgentEngine {
    /// Handles one addressed operation notice.
    pub fn handle(&mut self, notice: Notice) -> AgentEngineResult {
        //
        match notice {
            //
            Notice::CallModel {
                agent_id,
                tool_specs,
                enable_embedded_tools,
            } => self.handle_call_model(agent_id, tool_specs, enable_embedded_tools),

            Notice::ModelFinish {
                agent_id,
                call_id,
                tools,
            } => self.handle_model_finish(agent_id, call_id, tools),

            Notice::ToolFinish { agent_id, call_id } => self.handle_tool_finish(agent_id, call_id),

            Notice::Cancel { agent_id } => self.handle_cancel(agent_id),
        }
    }

    // Starts a model call for a new or existing agent.
    fn handle_call_model(
        &mut self,
        agent_id: Option<AgentId>,
        tool_specs: Vec<ToolSpecId>,
        enable_embedded_tools: bool,
    ) -> AgentEngineResult {
        //
        let (ready_specs, activated_specs) =
            Self::prepare_tool_specs(tool_specs, enable_embedded_tools)?;

        match agent_id {
            //
            Some(agent_id) => {
                //
                let Some(agent) = self.agents.get_mut(&agent_id) else {
                    return Err(Error::UnknownAgent { agent_id });
                };

                let ready = agent.call_model(activated_specs).map_err(|source| {
                    //
                    Error::AgentCell {
                        agent_id: agent_id.clone(),
                        source,
                    }
                })?;

                Self::map_call_model(agent_id, ready_specs, ready)
            }

            None => {
                //
                let agent_id = AgentId::new();

                let mut agent = AgentRun::default();

                let ready = agent.call_model(activated_specs).map_err(|source| {
                    //
                    Error::AgentCell {
                        agent_id: agent_id.clone(),
                        source,
                    }
                })?;

                let mapped = Self::map_call_model(agent_id.clone(), ready_specs, ready)?;

                self.agents.insert(agent_id, agent);

                Ok(mapped)
            }
        }
    }

    // Validates and routes a model completion to its cell.
    fn handle_model_finish(
        &mut self,
        agent_id: AgentId,
        call_id: ModelCallId,
        tools: Vec<ToolCallRef>,
    ) -> AgentEngineResult {
        //
        let Some(agent) = self.agents.get_mut(&agent_id) else {
            return Err(Error::UnknownAgent { agent_id });
        };

        Self::validate_tool_calls(agent, &tools)?;

        let call_ids = tools.iter().map(|tool| tool.call_id().clone()).collect();

        let ready = agent
            .model_finish(call_id, call_ids)
            .map_err(|source| Error::AgentCell {
                agent_id: agent_id.clone(),
                source,
            })?;

        match ready {
            //
            Some(CellReady::Standby) => {
                //
                agent.clear_tools();

                Ok(vec![Ready::Standby { agent_id }])
            }

            Some(CellReady::CallTools { .. }) => Ok(Self::map_tool_calls(agent_id, tools)),

            _ => Err(Error::UnexpectedCellReady { agent_id }),
        }
    }

    // Routes a tool completion to its cell.
    fn handle_tool_finish(&mut self, agent_id: AgentId, call_id: ToolCallId) -> AgentEngineResult {
        //
        let Some(agent) = self.agents.get_mut(&agent_id) else {
            return Err(Error::UnknownAgent { agent_id });
        };

        let ready = agent
            .tool_finish(call_id)
            .map_err(|source| Error::AgentCell {
                agent_id: agent_id.clone(),
                source,
            })?;

        match ready {
            //
            None => Ok(Vec::new()),

            Some(CellReady::Standby) => {
                //
                agent.clear_tools();

                Ok(vec![Ready::Standby { agent_id }])
            }

            _ => Err(Error::UnexpectedCellReady { agent_id }),
        }
    }

    // Cancels one agent without removing it from the engine.
    fn handle_cancel(&mut self, agent_id: AgentId) -> AgentEngineResult {
        //
        let Some(agent) = self.agents.get_mut(&agent_id) else {
            return Err(Error::UnknownAgent { agent_id });
        };

        let ready = agent.cancel().map_err(|source| Error::AgentCell {
            agent_id: agent_id.clone(),
            source,
        })?;

        let Some(CellReady::Standby) = ready else {
            return Err(Error::UnexpectedCellReady { agent_id });
        };

        Ok(vec![Ready::Standby { agent_id }])
    }

    // Validates a model-visible tool set and optionally injects embedded tools.
    fn prepare_tool_specs(
        tool_specs: Vec<ToolSpecId>,
        enable_embedded_tools: bool,
    ) -> Result<(Vec<ToolSpecId>, HashSet<ToolSpecId>), Error> {
        //
        // The number of built-in tools currently injected by the engine.
        const EMBEDDED_TOOL_NUM: usize = 1;

        let mut active = HashSet::with_capacity(tool_specs.len() + EMBEDDED_TOOL_NUM);

        for spec_id in &tool_specs {
            //
            if spec_id.is_embedded() {
                //
                return Err(Error::ReservedToolDomain {
                    spec_id: spec_id.clone(),
                });
            }

            if !active.insert(spec_id.clone()) {
                //
                return Err(Error::DuplicateToolSpec {
                    spec_id: spec_id.clone(),
                });
            }
        }

        let mut ready_specs = tool_specs;

        if enable_embedded_tools {
            //
            let call_agent = ToolSpecId::call_agent();

            active.insert(call_agent.clone());

            ready_specs.push(call_agent);
        }

        Ok((ready_specs, active))
    }

    // Maps the model token issued by a cell into addressed engine work.
    fn map_call_model(
        agent_id: AgentId,
        tool_specs: Vec<ToolSpecId>,
        ready: Option<CellReady>,
    ) -> AgentEngineResult {
        //
        let Some(CellReady::CallModel { call_id }) = ready else {
            return Err(Error::UnexpectedCellReady { agent_id });
        };

        Ok(vec![Ready::CallModel {
            agent_id,
            call_id,
            tool_specs,
        }])
    }

    // Checks that model-produced calls use unique tokens and authorized specifications.
    fn validate_tool_calls(agent: &AgentRun, tools: &[ToolCallRef]) -> Result<(), Error> {
        //
        let mut call_ids = HashSet::with_capacity(tools.len());

        for tool in tools {
            //
            if !agent.contains_tool(tool.spec_id()) {
                //
                return Err(Error::UnauthorizedToolSpec {
                    spec_id: tool.spec_id().clone(),
                });
            }

            if !call_ids.insert(tool.call_id().clone()) {
                //
                return Err(Error::DuplicateToolCall {
                    call_id: tool.call_id().clone(),
                });
            }
        }

        Ok(())
    }

    // Separates ordinary tools from intercepted embedded agent calls.
    fn map_tool_calls(agent_id: AgentId, tools: Vec<ToolCallRef>) -> Vec<Ready> {
        //
        let mut ordinary = Vec::new();

        let mut ready = Vec::new();

        for tool in tools {
            //
            if tool.spec_id() == &ToolSpecId::call_agent() {
                //
                ready.push(Ready::CallAgent {
                    agent_id: agent_id.clone(),
                    call_id: tool.into_call_id(),
                });

                continue;
            }

            ordinary.push(tool);
        }

        if !ordinary.is_empty() {
            //
            ready.insert(
                0,
                Ready::CallTools {
                    agent_id,
                    tools: ordinary,
                },
            );
        }

        ready
    }
}
