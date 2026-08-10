use crate::cell::context::model::ModelArtifact;
use crate::cell::context::tool::call::{ToolArtifact, ToolCall};

pub trait Message:
    From<Self::Invocation> + From<Self::ModelArtifact> + From<Self::ToolArtifact>
{
    type ToolCall: ToolCall;

    type Invocation;

    type ModelArtifact: ModelArtifact<ToolCall = Self::ToolCall> + Clone;
    type ToolArtifact: ToolArtifact<CallId = <Self::ToolCall as ToolCall>::Id>;
}
