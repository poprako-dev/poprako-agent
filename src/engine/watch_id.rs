/// Identifier of a one-shot agent watch.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WatchId(String);

impl WatchId {
    /// Generates a watch identifier.
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    /// Returns the protocol string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for WatchId {
    // Generates a watch identifier.
    fn default() -> Self {
        Self::new()
    }
}
