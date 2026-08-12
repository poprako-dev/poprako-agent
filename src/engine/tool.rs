/// Tool-call identifiers and their protocol types.
pub mod call;

use std::fmt;

use getset::Getters;

use crate::engine::tool::call::ToolCallId;

// The domain reserved for engine-owned tools.
const EMBEDDED_DOMAIN: &str = "embedded";
// The name of the built-in agent-call tool.
const CALL_AGENT_NAME: &str = "call-agent";

// Checks one domain or name segment against ASCII kebab-case.
fn is_kebab_case(value: &str) -> bool {
    //
    if value.is_empty() || value.starts_with('-') || value.ends_with('-') {
        return false;
    }

    value
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !value.as_bytes().windows(2).any(|pair| pair == b"--")
}

/// A malformed tool specification identifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolSpecIdError {
    /// The domain is not ASCII kebab-case.
    InvalidDomain {
        /// The invalid domain value.
        domain: String,
    },

    /// The name is not ASCII kebab-case.
    InvalidName {
        /// The invalid name value.
        name: String,
    },
}

/// The stable domain and name of one tool specification.
#[derive(Clone, Debug, Getters, PartialEq, Eq, Hash)]
pub struct ToolSpecId {
    #[getset(get = "pub")]
    /// The namespace segment.
    domain: String,
    #[getset(get = "pub")]
    /// The tool-name segment.
    name: String,
}

impl ToolSpecId {
    /// Creates a validated `domain/name` identifier.
    pub fn new(domain: String, name: String) -> Result<Self, ToolSpecIdError> {
        //
        if !is_kebab_case(&domain) {
            return Err(ToolSpecIdError::InvalidDomain { domain });
        }

        if !is_kebab_case(&name) {
            return Err(ToolSpecIdError::InvalidName { name });
        }

        Ok(Self { domain, name })
    }

    /// Returns the built-in agent-call tool identifier.
    pub fn call_agent() -> Self {
        //
        Self {
            domain: EMBEDDED_DOMAIN.to_string(),
            name: CALL_AGENT_NAME.to_string(),
        }
    }

    /// Returns whether this identifier belongs to the reserved embedded domain.
    pub fn is_embedded(&self) -> bool {
        self.domain == EMBEDDED_DOMAIN
    }
}

impl fmt::Display for ToolSpecId {
    // Formats the complete `domain/name` identifier.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.domain, self.name)
    }
}

/// One model-produced tool call and the specification it targets.
#[derive(Clone, Debug, Getters, PartialEq, Eq)]
pub struct ToolCallRef {
    #[getset(get = "pub")]
    /// The model-produced tool-call token.
    call_id: ToolCallId,
    #[getset(get = "pub")]
    /// The specification selected by the model.
    spec_id: ToolSpecId,
}

impl ToolCallRef {
    /// Binds a tool call token to its tool specification identifier.
    pub fn new(call_id: ToolCallId, spec_id: ToolSpecId) -> Self {
        Self { call_id, spec_id }
    }

    /// Consumes the reference and returns its tool-call token.
    pub fn into_call_id(self) -> ToolCallId {
        self.call_id
    }
}
