use super::*;

#[test]
fn busy_resubmissions_are_stateless_and_validate_each_request() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (target_id, _) = spawn(&mut engine, false);
    let request = Notice::CallAgent {
        agent_id: target_id.clone(),
        wait: Some(AgentWait::new(
            waiter_id.clone(),
            waiter_tool.clone(),
            WaitMode::Blocking,
        )),
        tool_specs: Vec::new(),
        enable_embedded_tools: false,
    };

    for _ in 0..2 {
        assert_eq!(
            engine.handle(request.clone()).unwrap(),
            vec![Ready::RetryLater {
                target_id: target_id.clone(),
            }]
        );
    }

    engine
        .handle(Notice::Cancel {
            agent_id: target_id.clone(),
        })
        .unwrap();
    let restarted = engine.handle(request.clone()).unwrap();
    let [Ready::CallModel { call_id, .. }] = restarted.as_slice() else {
        panic!("expected model call");
    };
    let call_id = call_id.clone();
    assert_eq!(
        engine.handle(request),
        Err(Error::InvalidAgentWait {
            agent_id: waiter_id,
            call_id: waiter_tool,
        })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: target_id,
                call_id,
                tools: Vec::new(),
            })
            .is_ok()
    );
}

#[test]
fn early_non_blocking_finish_invalidates_buffered_resubmission() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (target_id, target_call) = spawn(&mut engine, false);
    let request = Notice::CallAgent {
        agent_id: target_id.clone(),
        wait: Some(AgentWait::new(
            waiter_id.clone(),
            waiter_tool.clone(),
            WaitMode::NonBlocking,
        )),
        tool_specs: Vec::new(),
        enable_embedded_tools: false,
    };
    assert!(matches!(
        engine.handle(request.clone()).unwrap().as_slice(),
        [Ready::RetryLater { .. }]
    ));
    engine
        .handle(Notice::ToolFinish {
            agent_id: waiter_id.clone(),
            call_id: waiter_tool.clone(),
        })
        .unwrap();
    engine
        .handle(Notice::ModelFinish {
            agent_id: target_id,
            call_id: target_call,
            tools: Vec::new(),
        })
        .unwrap();
    assert_eq!(
        engine.handle(request),
        Err(Error::InvalidAgentWait {
            agent_id: waiter_id,
            call_id: waiter_tool,
        })
    );
}

#[test]
fn invalid_busy_request_does_not_change_target_round() {
    let mut engine = AgentEngine::default();
    let (target_id, target_call) = spawn(&mut engine, false);
    let unknown_waiter = AgentId::new();
    assert_eq!(
        engine.handle(Notice::CallAgent {
            agent_id: target_id.clone(),
            wait: Some(AgentWait::new(
                unknown_waiter.clone(),
                ToolCallId::new("missing".to_string()),
                WaitMode::Blocking,
            )),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        }),
        Err(Error::UnknownAgent {
            agent_id: unknown_waiter,
        })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: target_id,
                call_id: target_call,
                tools: Vec::new(),
            })
            .is_ok()
    );
}
