/// The identifier correlating one tool call with its completion.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToolCallId(String);

impl ToolCallId {
    /// Creates a tool call id from its protocol value.
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// Returns the protocol string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ToolCallId {
    // Wraps the protocol value.
    fn from(value: String) -> Self {
        Self(value)
    }
}
