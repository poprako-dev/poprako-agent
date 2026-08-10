use crate::cell::context::Context;
use crate::cell::context::message::Message;
use std::fmt;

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

impl<C> fmt::Debug for Notice<C>
where
    C: Context + fmt::Debug,
    <C::Message as Message>::Invocation: fmt::Debug,
    <C::Message as Message>::ModelArtifact: fmt::Debug,
    <C::Message as Message>::ToolArtifact: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invocate { invocation } => f
                .debug_struct("Invocate")
                .field("invocation", invocation)
                .finish(),
            Self::Model { artifact, context } => f
                .debug_struct("Model")
                .field("artifact", artifact)
                .field("context", context)
                .finish(),
            Self::Tool { artifact } => f.debug_struct("Tool").field("artifact", artifact).finish(),
            Self::Cancel => f.debug_struct("Cancel").finish(),
        }
    }
}

impl<C> fmt::Display for Notice<C>
where
    C: Context + fmt::Debug,
    <C::Message as Message>::Invocation: fmt::Debug,
    <C::Message as Message>::ModelArtifact: fmt::Debug,
    <C::Message as Message>::ToolArtifact: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invocate { invocation } => write!(f, "invocation: {:?}", invocation),
            Self::Model { artifact, context } => {
                write!(f, "model artifact: {:?}, context: {:?}", artifact, context)
            }
            Self::Tool { artifact } => write!(f, "tool artifact: {:?}", artifact),
            Self::Cancel => write!(f, "cancel"),
        }
    }
}
