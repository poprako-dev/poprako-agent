use crate::cell::context::Context;
use crate::cell::context::message::Message;

pub enum Ready<C>
where
    C: Context,
{
    CallModel {
        context: C,
    },
    CallTool {
        tool_call: <C::Message as Message>::ToolCall,
    },
    Finish {
        artifact: <C::Message as Message>::ModelArtifact,
    },
    Cancel,
}
