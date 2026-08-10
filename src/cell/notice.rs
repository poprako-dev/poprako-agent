use crate::cell::context::Context;
use crate::cell::context::message::Message;

pub enum Notice<C>
where
    C: Context,
{
    Invocate {
        invocation: <C::Message as Message>::Invocation,
    },
    Model {
        artifact: <C::Message as Message>::ModelArtifact,
        context: Option<C>,
    },
    Tool {
        artifact: <C::Message as Message>::ToolArtifact,
    },
    Cancel,
}
