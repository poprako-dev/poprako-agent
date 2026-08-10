use crate::cell::context::tool::call::ToolCall;

pub trait ModelArtifact {
    type ToolCall: ToolCall;

    fn tool_calls(&self) -> &[Self::ToolCall];
}
