use std::collections::HashSet;

use crate::cell::error::{Error as CellError, NoticeKind};
use crate::cell::id::ModelCallId;
use crate::cell::ready::Ready as CellReady;
use crate::engine::error::{AgentOperation, Error};
use crate::engine::id::AgentId;
use crate::engine::ready::Ready;
use crate::engine::run::AgentRun;
use crate::engine::tool::{ToolCallRef, ToolSpecId};

/// Validates external tools and optionally adds the embedded agent tool.
pub fn prepare_tool_specs(
    tool_specs: Vec<ToolSpecId>,
    embedded: bool,
) -> Result<(Vec<ToolSpecId>, HashSet<ToolSpecId>), Error> {
    //
    let mut active = HashSet::with_capacity(tool_specs.len() + 1);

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

    if embedded {
        //
        let call_agent = ToolSpecId::call_agent();

        active.insert(call_agent.clone());

        ready_specs.push(call_agent);
    }

    Ok((ready_specs, active))
}

/// Extracts the model call id expected from a successful start.
pub fn call_id_from_ready<'a>(
    agent_id: &AgentId,
    ready: &'a CellReady,
) -> Result<&'a ModelCallId, Error> {
    //
    let CellReady::CallModel { call_id } = ready else {
        //
        return Err(Error::UnexpectedCellReady {
            agent_id: agent_id.clone(),
        });
    };

    Ok(call_id)
}

/// Maps a cell model-call authorization to addressed engine work.
pub fn map_call_model(
    agent_id: AgentId,
    tool_specs: Vec<ToolSpecId>,
    ready: CellReady,
) -> Result<Vec<Ready>, Error> {
    //
    let CellReady::CallModel { call_id } = ready else {
        return Err(Error::UnexpectedCellReady { agent_id });
    };

    Ok(vec![Ready::CallModel {
        agent_id,
        call_id,
        tool_specs,
    }])
}

/// Maps a private cell error into the public engine error surface.
pub fn map_cell_err(agent_id: AgentId, source: CellError) -> Error {
    //
    match source {
        //
        CellError::UnacceptableNotice { notice } => Error::UnacceptableAgentOperation {
            agent_id,
            operation: match notice {
                //
                NoticeKind::ModelFinish => AgentOperation::ModelFinish,

                NoticeKind::ToolFinish => AgentOperation::ToolFinish,
            },
        },

        CellError::UnknownModelCall { call_id } => Error::UnknownModelCall { agent_id, call_id },

        CellError::UnknownToolCall { call_id } => Error::UnknownToolCall { agent_id, call_id },

        CellError::DuplicateToolCall { call_id } => Error::DuplicateToolCall { agent_id, call_id },
    }
}

/// Validates model tool authorization before the cell transition.
pub fn validate_tool_calls(agent: &AgentRun, tools: &[ToolCallRef]) -> Result<(), Error> {
    //
    for tool in tools {
        //
        if !agent.contains_tool(tool.spec_id()) {
            //
            return Err(Error::UnauthorizedToolSpec {
                spec_id: tool.spec_id().clone(),
            });
        }
    }

    Ok(())
}
