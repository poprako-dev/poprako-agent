/// The identifier correlating one model call with its completion.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ModelCallId(String);

impl ModelCallId {
    /// Generates a globally unique model call id.
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    /// Returns the protocol value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ModelCallId {
    // Generates a fresh model call id.
    fn default() -> Self {
        Self::new()
    }
}

/// The identifier correlating one tool call with its completion.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToolCallId(String);

impl ToolCallId {
    /// Creates a tool call id from its protocol value.
    pub fn new(value: String) -> Self {
        Self(value)
    }
}

impl From<String> for ToolCallId {
    // Wraps the protocol value.
    fn from(value: String) -> Self {
        Self(value)
    }
}
