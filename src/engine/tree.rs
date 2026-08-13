use std::collections::{HashMap, HashSet};

use crate::engine::id::AgentId;

/// Fixed-parent ownership tree for agents.
#[derive(Default)]
pub struct AgentTree {
    /// Parent index for attached agents.
    parents: HashMap<AgentId, AgentId>,
    /// Ordered child index for every agent.
    children: HashMap<AgentId, Vec<AgentId>>,
}

impl AgentTree {
    /// Returns the fixed parent of an attached agent.
    #[cfg(test)]
    pub fn parent(&self, agent_id: &AgentId) -> Option<&AgentId> {
        self.parents.get(agent_id)
    }

    /// Inserts an unattached root.
    pub fn insert_root(&mut self, agent_id: AgentId) {
        self.children.entry(agent_id).or_default();
    }

    /// Inserts a new child under its fixed parent.
    pub fn attach(&mut self, parent_id: AgentId, agent_id: AgentId) {
        //
        self.children
            .entry(parent_id.clone())
            .or_default()
            .push(agent_id.clone());

        self.parents.insert(agent_id.clone(), parent_id);

        self.children.entry(agent_id).or_default();
    }

    /// Lists one subtree in root-first order.
    pub fn descendants(&self, root: &AgentId) -> Vec<AgentId> {
        //
        let mut result = Vec::new();

        let mut pending = vec![root.clone()];

        while let Some(agent_id) = pending.pop() {
            //
            result.push(agent_id.clone());

            if let Some(children) = self.children.get(&agent_id) {
                pending.extend(children.iter().rev().cloned());
            }
        }

        result
    }

    /// Removes a previously resolved subtree.
    pub fn remove(&mut self, agents: &[AgentId]) {
        //
        let removed = agents.iter().cloned().collect::<HashSet<_>>();

        for agent_id in agents {
            //
            self.parents.remove(agent_id);

            self.children.remove(agent_id);
        }

        for children in self.children.values_mut() {
            children.retain(|agent_id| !removed.contains(agent_id));
        }
    }
}
