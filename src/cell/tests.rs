use super::*;

use crate::engine::tool::call::ToolCallId;

fn tool(value: &str) -> ToolCallId {
    ToolCallId::new(value.to_string())
}

fn start(cell: &mut AgentCell) -> ModelCallId {
    let Ready::CallModel { call_id } = cell.handle(Notice::CallModel).unwrap() else {
        panic!("expected model call");
    };
    call_id
}

#[test]
fn busy_model_call_retries_without_changing_the_round() {
    let mut cell = AgentCell::default();
    let call_id = start(&mut cell);
    assert_eq!(cell.handle(Notice::CallModel), Ok(Ready::RetryLater));
    assert!(matches!(&cell.state, State::WaitModel { call_id: active } if active == &call_id));
}

#[test]
fn tool_batch_is_pending_until_complete() {
    let mut cell = AgentCell::default();
    let call_id = start(&mut cell);
    assert_eq!(
        cell.handle(Notice::ModelFinish {
            call_id,
            tools: vec![tool("a"), tool("b")]
        }),
        Ok(Ready::CallTools {
            tools: vec![tool("a"), tool("b")]
        })
    );
    assert_eq!(
        cell.handle(Notice::ToolFinish { call_id: tool("a") }),
        Ok(Ready::Pending)
    );
    assert_eq!(
        cell.handle(Notice::ToolFinish { call_id: tool("b") }),
        Ok(Ready::Standby)
    );
}

#[test]
fn wrong_tokens_do_not_change_state() {
    let mut cell = AgentCell::default();
    let expected = start(&mut cell);
    let wrong = ModelCallId::new();
    assert_eq!(
        cell.handle(Notice::ModelFinish {
            call_id: wrong.clone(),
            tools: Vec::new()
        }),
        Err(Error::UnknownModelCall { call_id: wrong })
    );
    assert!(matches!(&cell.state, State::WaitModel { call_id } if call_id == &expected));
}

#[test]
fn duplicate_model_tool_ids_do_not_change_state() {
    let mut cell = AgentCell::default();
    let call_id = start(&mut cell);

    assert_eq!(
        cell.handle(Notice::ModelFinish {
            call_id: call_id.clone(),
            tools: vec![tool("duplicate"), tool("duplicate")],
        }),
        Err(Error::DuplicateToolCall {
            call_id: tool("duplicate"),
        })
    );
    assert!(matches!(
        &cell.state,
        State::WaitModel { call_id: active } if active == &call_id
    ));
}

#[test]
fn unknown_and_duplicate_tool_completions_do_not_advance_other_tools() {
    let mut cell = AgentCell::default();
    let call_id = start(&mut cell);
    cell.handle(Notice::ModelFinish {
        call_id,
        tools: vec![tool("first"), tool("second")],
    })
    .unwrap();

    assert_eq!(
        cell.handle(Notice::ToolFinish {
            call_id: tool("unknown"),
        }),
        Err(Error::UnknownToolCall {
            call_id: tool("unknown"),
        })
    );
    assert_eq!(
        cell.handle(Notice::ToolFinish {
            call_id: tool("first"),
        }),
        Ok(Ready::Pending)
    );
    assert_eq!(
        cell.handle(Notice::ToolFinish {
            call_id: tool("first"),
        }),
        Err(Error::UnknownToolCall {
            call_id: tool("first"),
        })
    );
    assert_eq!(
        cell.handle(Notice::ToolFinish {
            call_id: tool("second"),
        }),
        Ok(Ready::Standby)
    );
}

#[test]
fn cancel_invalidates_active_tokens_and_allows_a_new_round() {
    let mut cell = AgentCell::default();
    let old_call_id = start(&mut cell);

    assert_eq!(cell.handle(Notice::Cancel), Ok(Ready::Standby));
    assert_eq!(
        cell.handle(Notice::ModelFinish {
            call_id: old_call_id,
            tools: Vec::new(),
        }),
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::ModelFinish,
        })
    );
    assert!(matches!(
        cell.handle(Notice::CallModel),
        Ok(Ready::CallModel { .. })
    ));
}

#[test]
fn model_without_tools_returns_to_standby() {
    let mut cell = AgentCell::default();
    let call_id = start(&mut cell);

    assert_eq!(
        cell.handle(Notice::ModelFinish {
            call_id,
            tools: Vec::new(),
        }),
        Ok(Ready::Standby)
    );
}
