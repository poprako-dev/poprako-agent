use super::*;

use crate::cell::error::NoticeKind;

fn tool_call_id(value: &str) -> ToolCallId {
    ToolCallId::new(value.to_string())
}

fn start_model(cell: &mut AgentCell) -> ModelCallId {
    let ready = cell.handle(Notice::CallModel).unwrap();

    let Some(Ready::CallModel { call_id }) = ready else {
        panic!("expected a model call token");
    };

    call_id
}

#[test]
fn standby_issues_a_model_token() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);

    assert!(!call_id.as_str().is_empty());
    assert!(matches!(
        cell.state,
        State::WaitModel { call_id: pending } if pending == call_id
    ));
}

#[test]
fn busy_call_model_is_rejected_without_changing_state() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);

    let result = cell.handle(Notice::CallModel);

    assert_eq!(
        result,
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::CallModel,
        })
    );
    assert!(matches!(
        cell.state,
        State::WaitModel { call_id: pending } if pending == call_id
    ));
}

#[test]
fn wrong_and_late_model_tokens_are_rejected() {
    let mut first_cell = AgentCell::default();
    let expected = start_model(&mut first_cell);
    let mut second_cell = AgentCell::default();
    let wrong = start_model(&mut second_cell);

    let result = first_cell.handle(Notice::ModelFinish {
        call_id: wrong.clone(),
        tools: Vec::new(),
    });

    assert_eq!(result, Err(Error::UnknownModelCall { call_id: wrong }));
    assert!(matches!(
        &first_cell.state,
        State::WaitModel { call_id: pending } if pending == &expected
    ));

    first_cell.handle(Notice::Cancel).unwrap();
    let result = first_cell.handle(Notice::ModelFinish {
        call_id: expected,
        tools: Vec::new(),
    });

    assert_eq!(
        result,
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::ModelFinish,
        })
    );
}

#[test]
fn model_without_tools_returns_to_standby() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);

    let ready = cell
        .handle(Notice::ModelFinish {
            call_id,
            tools: Vec::new(),
        })
        .unwrap();

    assert_eq!(ready, Some(Ready::Standby));
    assert!(matches!(cell.state, State::Standby));
}

#[test]
fn model_emits_one_complete_tool_batch() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);
    let tools = vec![tool_call_id("a"), tool_call_id("b")];

    let ready = cell
        .handle(Notice::ModelFinish {
            call_id,
            tools: tools.clone(),
        })
        .unwrap();

    assert_eq!(
        ready,
        Some(Ready::CallTools {
            tools: tools.clone()
        })
    );
    assert!(matches!(
        &cell.state,
        State::WaitTools { tools: pending }
            if pending.len() == 2 && tools.iter().all(|call_id| pending.contains(call_id))
    ));
}

#[test]
fn duplicate_tool_ids_are_rejected_without_changing_state() {
    let mut cell = AgentCell::default();
    let model_call_id = start_model(&mut cell);

    let result = cell.handle(Notice::ModelFinish {
        call_id: model_call_id.clone(),
        tools: vec![tool_call_id("a"), tool_call_id("a")],
    });

    assert_eq!(
        result,
        Err(Error::DuplicateToolCall {
            call_id: tool_call_id("a"),
        })
    );
    assert!(matches!(
        cell.state,
        State::WaitModel { call_id } if call_id == model_call_id
    ));
}

#[test]
fn tool_completions_return_none_until_the_batch_is_complete() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);
    cell.handle(Notice::ModelFinish {
        call_id,
        tools: vec![tool_call_id("a"), tool_call_id("b")],
    })
    .unwrap();

    let ready = cell
        .handle(Notice::ToolFinish {
            call_id: tool_call_id("a"),
        })
        .unwrap();
    assert_eq!(ready, None);

    let duplicate = cell.handle(Notice::ToolFinish {
        call_id: tool_call_id("a"),
    });
    assert_eq!(
        duplicate,
        Err(Error::UnknownToolCall {
            call_id: tool_call_id("a"),
        })
    );

    let ready = cell
        .handle(Notice::ToolFinish {
            call_id: tool_call_id("b"),
        })
        .unwrap();
    assert_eq!(ready, Some(Ready::Standby));
    assert!(matches!(cell.state, State::Standby));
}

#[test]
fn unknown_tool_and_call_model_during_tools_are_rejected() {
    let mut cell = AgentCell::default();
    let call_id = start_model(&mut cell);
    cell.handle(Notice::ModelFinish {
        call_id,
        tools: vec![tool_call_id("expected")],
    })
    .unwrap();

    let unknown = cell.handle(Notice::ToolFinish {
        call_id: tool_call_id("unknown"),
    });
    assert_eq!(
        unknown,
        Err(Error::UnknownToolCall {
            call_id: tool_call_id("unknown"),
        })
    );

    let call_model = cell.handle(Notice::CallModel);
    assert_eq!(
        call_model,
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::CallModel,
        })
    );
    assert!(matches!(
        &cell.state,
        State::WaitTools { tools }
            if tools.len() == 1 && tools.contains(&tool_call_id("expected"))
    ));
}

#[test]
fn cancel_invalidates_model_and_tool_tokens() {
    let mut model_cell = AgentCell::default();
    let model_call_id = start_model(&mut model_cell);

    assert_eq!(model_cell.handle(Notice::Cancel), Ok(Some(Ready::Standby)));
    assert_eq!(
        model_cell.handle(Notice::ModelFinish {
            call_id: model_call_id,
            tools: Vec::new(),
        }),
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::ModelFinish,
        })
    );

    let mut tool_cell = AgentCell::default();
    let call_id = start_model(&mut tool_cell);
    tool_cell
        .handle(Notice::ModelFinish {
            call_id,
            tools: vec![tool_call_id("tool")],
        })
        .unwrap();

    assert_eq!(tool_cell.handle(Notice::Cancel), Ok(Some(Ready::Standby)));
    assert_eq!(
        tool_cell.handle(Notice::ToolFinish {
            call_id: tool_call_id("tool"),
        }),
        Err(Error::UnacceptableNotice {
            notice: NoticeKind::ToolFinish,
        })
    );
}

#[test]
fn consecutive_model_calls_receive_different_tokens() {
    let mut cell = AgentCell::default();
    let first = start_model(&mut cell);
    cell.handle(Notice::ModelFinish {
        call_id: first.clone(),
        tools: Vec::new(),
    })
    .unwrap();

    let second = start_model(&mut cell);

    assert_ne!(first, second);
}
