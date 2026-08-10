use super::*;

use crate::cell::context::model::ModelArtifact;
use crate::cell::context::tool::call::{ToolArtifact, ToolCall};

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestToolCall {
    id: u8,
}

impl ToolCall for TestToolCall {
    type Id = u8;

    fn id(&self) -> &Self::Id {
        &self.id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestModelArtifact {
    content: &'static str,
    tool_calls: Vec<TestToolCall>,
}

impl ModelArtifact for TestModelArtifact {
    type ToolCall = TestToolCall;

    fn tool_calls(&self) -> &[Self::ToolCall] {
        &self.tool_calls
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TestToolArtifact {
    call_id: u8,
    content: &'static str,
}

impl ToolArtifact for TestToolArtifact {
    type CallId = u8;

    fn call_id(&self) -> &Self::CallId {
        &self.call_id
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
struct TestContext {
    messages: Vec<TestMessage>,
}

impl Context for TestContext {
    type Message = TestMessage;

    fn append(&mut self, message: Self::Message) {
        self.messages.push(message);
    }
}

fn model_artifact(content: &'static str, ids: &[u8]) -> TestModelArtifact {
    TestModelArtifact {
        content,
        tool_calls: ids.iter().map(|id| TestToolCall { id: *id }).collect(),
    }
}

#[test]
fn invocation_starts_model_and_busy_invocation_is_buffered() {
    let mut cell = AgentCell::<TestContext>::default();

    let ready = cell
        .handle(Notice::Invocate {
            invocation: "first".to_string(),
        })
        .unwrap();

    assert!(matches!(cell.state, State::WaitModel));
    assert_eq!(cell.context.messages.len(), 1);
    assert!(matches!(&ready[..], [Ready::CallModel { .. }]));

    let ready = cell
        .handle(Notice::Invocate {
            invocation: "second".to_string(),
        })
        .unwrap();

    assert!(ready.is_empty());
    assert_eq!(cell.context.messages.len(), 1);
    assert_eq!(cell.buffer, vec!["second".to_string()]);
}

#[test]
fn model_calls_tools_and_rejects_duplicate_ids() {
    let mut cell = AgentCell::<TestContext>::default();

    cell.handle(Notice::Invocate {
        invocation: "start".to_string(),
    })
    .unwrap();

    let result = cell.handle(Notice::Model {
        artifact: model_artifact("duplicate", &[1, 1]),
        context: None,
    });

    assert!(matches!(
        result,
        Err(Error::DuplicateToolCall { call_id: 1 })
    ));
    assert!(matches!(cell.state, State::WaitModel));
    assert_eq!(cell.context.messages.len(), 1);

    let ready = cell
        .handle(Notice::Model {
            artifact: model_artifact("tools", &[1, 2]),
            context: None,
        })
        .unwrap();

    assert!(matches!(
        &cell.state,
        State::WaitTools { pending } if pending == &[1, 2]
    ));
    assert!(matches!(
        &ready[..],
        [
            Ready::CallTool {
                tool_call: TestToolCall { id: 1 }
            },
            Ready::CallTool {
                tool_call: TestToolCall { id: 2 }
            }
        ]
    ));
}

#[test]
fn final_tool_flushes_buffer_before_calling_model() {
    let mut cell = AgentCell::<TestContext>::default();

    cell.handle(Notice::Invocate {
        invocation: "first".to_string(),
    })
    .unwrap();
    cell.handle(Notice::Invocate {
        invocation: "buffered".to_string(),
    })
    .unwrap();
    cell.handle(Notice::Model {
        artifact: model_artifact("tools", &[1, 2]),
        context: None,
    })
    .unwrap();

    let ready = cell
        .handle(Notice::Tool {
            artifact: TestToolArtifact {
                call_id: 1,
                content: "one",
            },
        })
        .unwrap();

    assert!(ready.is_empty());

    let ready = cell
        .handle(Notice::Tool {
            artifact: TestToolArtifact {
                call_id: 2,
                content: "two",
            },
        })
        .unwrap();

    assert!(matches!(cell.state, State::WaitModel));
    assert!(cell.buffer.is_empty());
    assert!(matches!(&ready[..], [Ready::CallModel { .. }]));
    assert!(matches!(
        cell.context.messages.last(),
        Some(TestMessage::Invocation(invocation)) if invocation == "buffered"
    ));
}

#[test]
fn model_without_tools_finishes_and_rebuilt_context_is_used() {
    let mut cell = AgentCell::<TestContext>::default();

    cell.handle(Notice::Invocate {
        invocation: "discarded by rebuild".to_string(),
    })
    .unwrap();

    let replacement = TestContext {
        messages: vec![TestMessage::Invocation("rebuilt".to_string())],
    };
    let artifact = model_artifact("done", &[]);
    let ready = cell
        .handle(Notice::Model {
            artifact: artifact.clone(),
            context: Some(replacement),
        })
        .unwrap();

    assert!(matches!(cell.state, State::Standby));
    assert_eq!(cell.context.messages.len(), 2);
    assert!(matches!(
        &ready[..],
        [Ready::Finish { artifact: ready_artifact }] if ready_artifact == &artifact
    ));
}

#[test]
fn unknown_tool_is_rejected_and_cancel_resets_cell() {
    let mut cell = AgentCell::<TestContext>::default();

    cell.handle(Notice::Invocate {
        invocation: "start".to_string(),
    })
    .unwrap();
    cell.handle(Notice::Invocate {
        invocation: "buffered".to_string(),
    })
    .unwrap();
    cell.handle(Notice::Model {
        artifact: model_artifact("tool", &[1]),
        context: None,
    })
    .unwrap();

    let result = cell.handle(Notice::Tool {
        artifact: TestToolArtifact {
            call_id: 2,
            content: "unknown",
        },
    });

    assert!(matches!(result, Err(Error::UnknownToolCall { call_id: 2 })));
    assert!(matches!(
        &cell.state,
        State::WaitTools { pending } if pending == &[1]
    ));

    let ready = cell.handle(Notice::Cancel).unwrap();

    assert!(matches!(cell.state, State::Standby));
    assert!(cell.buffer.is_empty());
    assert!(matches!(&ready[..], [Ready::Cancel]));
}

#[test]
fn out_of_state_notice_is_rejected_and_carried_in_error() {
    let mut cell = AgentCell::<TestContext>::default();

    let result = cell.handle(Notice::Tool {
        artifact: TestToolArtifact {
            call_id: 1,
            content: "unsolicited",
        },
    });

    let Err(Error::UnacceptableNotice { notice }) = result else {
        panic!("expected the tool notice to be rejected as unacceptable");
    };

    let Notice::Tool { artifact } = notice else {
        panic!("the carried notice should be the rejected tool notice");
    };

    assert_eq!(
        artifact,
        TestToolArtifact {
            call_id: 1,
            content: "unsolicited",
        }
    );
}

#[test]
fn notice_and_error_are_formattable() {
    let notice = Notice::<TestContext>::Tool {
        artifact: TestToolArtifact {
            call_id: 7,
            content: "hi",
        },
    };
    assert_eq!(
        notice.to_string(),
        r#"tool artifact: TestToolArtifact { call_id: 7, content: "hi" }"#
    );
    assert_eq!(Notice::<TestContext>::Cancel.to_string(), "cancel");

    let error = Error::<TestContext>::UnacceptableNotice {
        notice: Notice::<TestContext>::Cancel,
    };
    assert_eq!(error.to_string(), "unacceptable notice: cancel");
    assert!(format!("{:?}", error).starts_with("UnacceptableNotice"));
}
