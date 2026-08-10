use std::collections::{HashMap, VecDeque};

use crate::cell::AgentCell;
use crate::cell::context::Context;
use crate::cell::notice::Notice as AgentCellNotice;
use crate::cell::ready::Ready as AgentCellReady;
use crate::engine::watcher::Watcher;

mod error;

mod notice;
mod ready;

mod watcher;

pub use crate::cell::id::AgentId;
pub use error::Error;
pub use notice::Notice;
pub use ready::Ready;

#[cfg(test)]
mod tests;

/// The result of handling one engine notice.
pub type AgentEngineResult<C> = Result<Vec<Ready<C>>, Error<C>>;

/// Owns and advances a collection of addressable agent cells.
pub struct AgentEngine<C>
where
    C: Context,
{
    /// Active cells indexed by the ids carried by notices and ready values.
    agents: HashMap<AgentId, AgentCell<C>>,
    /// Reserved state for future relationships between cells.
    _watcher: Watcher,
    /// FIFO cell work created while handling one engine notice.
    buffer: VecDeque<(AgentId, AgentCellNotice<C>)>,
}

impl<C> AgentEngine<C>
where
    C: Context + Default,
{
    /// Handles one engine notice and returns every addressed ready value.
    pub fn handle(&mut self, notice: Notice<C>) -> AgentEngineResult<C> {
        self.enqueue(notice);
        self.drain()
    }

    /// Resolves or creates the target and queues its cell-level notice.
    fn enqueue(&mut self, notice: Notice<C>) {
        let (agent_id, notice) = match notice {
            Notice::Invocate {
                agent_id,
                invocation,
            } => {
                let agent_id = match agent_id {
                    Some(agent_id) => agent_id,
                    None => {
                        let agent_id = AgentId::new();

                        self.agents.insert(agent_id.clone(), AgentCell::default());

                        agent_id
                    }
                };

                (agent_id, AgentCellNotice::Invocate { invocation })
            }
            Notice::Model {
                agent_id,
                artifact,
                context,
            } => (agent_id, AgentCellNotice::Model { artifact, context }),
            Notice::Tool { agent_id, artifact } => (agent_id, AgentCellNotice::Tool { artifact }),
            Notice::Cancel { agent_id } => (agent_id, AgentCellNotice::Cancel),
        };

        self.buffer.push_back((agent_id, notice));
    }

    /// Attaches the source id to one cell-level ready value.
    fn map_ready(agent_id: AgentId, ready: AgentCellReady<C>) -> Ready<C> {
        match ready {
            AgentCellReady::CallModel { context } => Ready::CallModel { agent_id, context },
            AgentCellReady::CallTool { tool_call } => Ready::CallTool {
                agent_id,
                tool_call,
            },
            AgentCellReady::Finish { artifact } => Ready::Finish { agent_id, artifact },
            AgentCellReady::Cancel => Ready::Cancel { agent_id },
        }
    }

    /// Advances queued cells in FIFO order until no internal work remains.
    fn drain(&mut self) -> AgentEngineResult<C> {
        let mut ready = Vec::new();

        while let Some((agent_id, notice)) = self.buffer.pop_front() {
            let Some(cell) = self.agents.get_mut(&agent_id) else {
                self.buffer.clear();

                return Err(Error::UnknownAgent { agent_id });
            };

            let call_ready = match cell.handle(notice) {
                Ok(ready) => ready,
                Err(source) => {
                    self.buffer.clear();

                    return Err(Error::AgentCell { agent_id, source });
                }
            };

            ready.extend(
                call_ready
                    .into_iter()
                    .map(|ready| Self::map_ready(agent_id.clone(), ready)),
            );
        }

        Ok(ready)
    }
}

impl<C> Default for AgentEngine<C>
where
    C: Context,
{
    fn default() -> Self {
        Self {
            agents: HashMap::new(),
            _watcher: Watcher {},
            buffer: VecDeque::new(),
        }
    }
}
