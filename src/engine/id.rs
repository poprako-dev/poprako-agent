/// The identifier of one addressable agent.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AgentId(String);

impl AgentId {
    /// Generates a globally unique agent id.
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    /// Returns the protocol value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for AgentId {
    // Generates a fresh agent id.
    fn default() -> Self {
        Self::new()
    }
}
