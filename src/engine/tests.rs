use super::*;

use crate::cell::context::message::Message;
use crate::cell::context::model::ModelArtifact;
use crate::cell::context::tool::call::{ToolArtifact, ToolCall};

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestToolCall(u8);

impl ToolCall for TestToolCall {
    type Id = u8;

    fn id(&self) -> &Self::Id {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestModelArtifact {
    tool_calls: Vec<TestToolCall>,
}

impl ModelArtifact for TestModelArtifact {
    type ToolCall = TestToolCall;

    fn tool_calls(&self) -> &[Self::ToolCall] {
        &self.tool_calls
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestToolArtifact(u8);

impl ToolArtifact for TestToolArtifact {
    type CallId = u8;

    fn call_id(&self) -> &Self::CallId {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TestMessage {
    Invocation(String),
    Model(TestModelArtifact),
    Tool(TestToolArtifact),
}

impl From<String> for TestMessage {
    fn from(value: String) -> Self {
        Self::Invocation(value)
    }
}

impl From<TestModelArtifact> for TestMessage {
    fn from(value: TestModelArtifact) -> Self {
        Self::Model(value)
    }
}

impl From<TestToolArtifact> for TestMessage {
    fn from(value: TestToolArtifact) -> Self {
        Self::Tool(value)
    }
}

impl Message for TestMessage {
    type ToolCall = TestToolCall;
    type Invocation = String;
    type ModelArtifact = TestModelArtifact;
    type ToolArtifact = TestToolArtifact;
}

#[derive(Clone, Debug, Default)]
struct TestContext(Vec<TestMessage>);

impl Context for TestContext {
    type Message = TestMessage;

    fn append(&mut self, message: Self::Message) {
        self.0.push(message);
    }
}

#[test]
fn invocation_without_id_creates_an_addressable_agent() {
    let mut engine = AgentEngine::<TestContext>::default();

    let ready = engine
        .handle(Notice::Invocate {
            agent_id: None,
            invocation: "start".to_string(),
        })
        .unwrap();

    let [Ready::CallModel { agent_id, context }] = &ready[..] else {
        panic!("expected one model call");
    };

    assert_eq!(context.0, [TestMessage::Invocation("start".to_string())]);

    let artifact = TestModelArtifact {
        tool_calls: Vec::new(),
    };
    let ready = engine
        .handle(Notice::Model {
            agent_id: agent_id.clone(),
            artifact: artifact.clone(),
            context: None,
        })
        .unwrap();

    assert!(matches!(
        &ready[..],
        [Ready::Finish {
            agent_id: ready_id,
            artifact: ready_artifact,
        }] if ready_id == agent_id && ready_artifact == &artifact
    ));
}

#[test]
fn invocation_with_unknown_id_is_rejected() {
    let mut engine = AgentEngine::<TestContext>::default();
    let agent_id = AgentId::new();

    let result = engine.handle(Notice::Invocate {
        agent_id: Some(agent_id.clone()),
        invocation: "start".to_string(),
    });

    assert!(matches!(
        result,
        Err(Error::UnknownAgent {
            agent_id: unknown_id,
        }) if unknown_id == agent_id
    ));
}

#[test]
fn model_and_tool_completions_remain_distinct() {
    let mut engine = AgentEngine::<TestContext>::default();
    let ready = engine
        .handle(Notice::Invocate {
            agent_id: None,
            invocation: "start".to_string(),
        })
        .unwrap();
    let [Ready::CallModel { agent_id, .. }] = &ready[..] else {
        panic!("expected one model call");
    };

    let ready = engine
        .handle(Notice::Model {
            agent_id: agent_id.clone(),
            artifact: TestModelArtifact {
                tool_calls: vec![TestToolCall(7)],
            },
            context: None,
        })
        .unwrap();

    assert!(matches!(
        &ready[..],
        [Ready::CallTool {
            agent_id: ready_id,
            tool_call: TestToolCall(7),
        }] if ready_id == agent_id
    ));

    let ready = engine
        .handle(Notice::Tool {
            agent_id: agent_id.clone(),
            artifact: TestToolArtifact(7),
        })
        .unwrap();

    assert!(matches!(
        &ready[..],
        [Ready::CallModel { agent_id: ready_id, .. }] if ready_id == agent_id
    ));
}
