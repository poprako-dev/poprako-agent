use super::*;

#[test]
fn invalid_attach_does_not_create_an_agent_or_consume_the_call() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, parent_tool) = make_waiter(&mut engine);
    let count = engine.agents.len();
    let invalid = ToolCallId::new("invalid".to_string());

    assert_eq!(
        engine.handle(Notice::AttachAgent {
            parent_id: parent_id.clone(),
            call_id: invalid.clone(),
            wait_mode: WaitMode::Blocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        }),
        Err(Error::InvalidAgentWait {
            agent_id: parent_id.clone(),
            call_id: invalid,
        })
    );
    assert_eq!(engine.agents.len(), count);
    assert!(
        engine
            .handle(Notice::AttachAgent {
                parent_id,
                call_id: parent_tool,
                wait_mode: WaitMode::Blocking,
                tool_specs: Vec::new(),
                enable_embedded_tools: false,
            })
            .is_ok()
    );
}

#[test]
fn duplicate_model_tool_calls_do_not_advance_the_agent() {
    let mut engine = AgentEngine::default();
    let spec_id = ToolSpecId::new("domain".to_string(), "tool".to_string()).unwrap();
    let ready = engine
        .handle(Notice::SpawnAgent {
            tool_specs: vec![spec_id.clone()],
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id, call_id, ..
        },
    ] = ready.as_slice()
    else {
        panic!("expected model call");
    };
    let duplicate_id = ToolCallId::new("duplicate".to_string());

    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: call_id.clone(),
            tools: vec![
                ToolCallRef::new(duplicate_id.clone(), spec_id.clone()),
                ToolCallRef::new(duplicate_id.clone(), spec_id.clone()),
            ],
        }),
        Err(Error::DuplicateToolCall {
            agent_id: agent_id.clone(),
            call_id: duplicate_id,
        })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: agent_id.clone(),
                call_id: call_id.clone(),
                tools: vec![ToolCallRef::new(
                    ToolCallId::new("unique".to_string()),
                    spec_id,
                )],
            })
            .is_ok()
    );
}

#[test]
fn invalid_busy_call_does_not_create_retry_or_change_active_tools() {
    let mut engine = AgentEngine::default();
    let allowed = ToolSpecId::new("domain".to_string(), "allowed".to_string()).unwrap();
    let ready = engine
        .handle(Notice::SpawnAgent {
            tool_specs: vec![allowed.clone()],
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id, call_id, ..
        },
    ] = ready.as_slice()
    else {
        panic!("expected model call");
    };
    let duplicate = ToolSpecId::new("domain".to_string(), "duplicate".to_string()).unwrap();

    assert_eq!(
        engine.handle(Notice::CallAgent {
            agent_id: agent_id.clone(),
            wait: None,
            tool_specs: vec![duplicate.clone(), duplicate.clone()],
            enable_embedded_tools: false,
        }),
        Err(Error::DuplicateToolSpec { spec_id: duplicate })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: agent_id.clone(),
                call_id: call_id.clone(),
                tools: vec![ToolCallRef::new(
                    ToolCallId::new("allowed".to_string()),
                    allowed,
                )],
            })
            .is_ok()
    );
}

#[test]
fn active_watch_survives_unrelated_free_and_parallel_tool_finish() {
    let mut engine = AgentEngine::default();
    let ordinary = ToolSpecId::new("domain".to_string(), "ordinary".to_string()).unwrap();
    let ready = engine
        .handle(Notice::SpawnAgent {
            tool_specs: vec![ordinary.clone()],
            enable_embedded_tools: true,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: waiter_id,
            call_id: waiter_model,
            ..
        },
    ] = ready.as_slice()
    else {
        panic!("expected model call");
    };
    let agent_tool = ToolCallId::new("agent-call".to_string());
    let ordinary_tool = ToolCallId::new("ordinary-call".to_string());
    engine
        .handle(Notice::ModelFinish {
            agent_id: waiter_id.clone(),
            call_id: waiter_model.clone(),
            tools: vec![
                ToolCallRef::new(agent_tool.clone(), ToolSpecId::call_agent()),
                ToolCallRef::new(ordinary_tool.clone(), ordinary),
            ],
        })
        .unwrap();
    let (target_id, target_call) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), agent_tool, WaitMode::Blocking),
        })
        .unwrap();
    let (unrelated_id, _) = spawn(&mut engine, false);
    engine
        .handle(Notice::FreeAgent {
            agent_id: unrelated_id,
        })
        .unwrap();
    assert!(
        engine
            .handle(Notice::ToolFinish {
                agent_id: waiter_id.clone(),
                call_id: ordinary_tool,
            })
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: target_id,
                call_id: target_call,
                tools: Vec::new(),
            })
            .unwrap()
            .len(),
        2
    );
}
