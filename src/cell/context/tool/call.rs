pub trait ToolCall: Clone {
    type Id: Clone + Eq;

    fn id(&self) -> &Self::Id;
}

pub trait ToolArtifact {
    type CallId: Clone + Eq;

    fn call_id(&self) -> &Self::CallId;
}
