use super::*;

#[test]
fn cancel_does_not_cancel_or_release_descendants() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, parent_tool) = make_waiter(&mut engine);
    let child_ready = engine
        .handle(Notice::AttachAgent {
            parent_id: parent_id.clone(),
            call_id: parent_tool,
            wait_mode: WaitMode::Blocking,
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [
        Ready::CallModel {
            agent_id: child_id,
            call_id: child_call,
            ..
        },
    ] = child_ready.as_slice()
    else {
        panic!("expected child call");
    };

    assert_eq!(
        engine
            .handle(Notice::Cancel {
                agent_id: parent_id.clone(),
            })
            .unwrap(),
        vec![Ready::Standby {
            agent_id: parent_id,
        }]
    );
    assert_eq!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: child_id.clone(),
                call_id: child_call.clone(),
                tools: Vec::new(),
            })
            .unwrap()
            .first(),
        Some(&Ready::Standby {
            agent_id: child_id.clone(),
        })
    );
}

#[test]
fn cancel_silently_removes_outgoing_watch_state() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, first_tool) = make_waiter(&mut engine);
    let second_tool = ToolCallId::new("second-agent-call".to_string());
    let observed_spec = ToolSpecId::call_agent();
    engine
        .handle(Notice::Cancel {
            agent_id: waiter_id.clone(),
        })
        .unwrap();
    let restarted = engine
        .handle(Notice::CallAgent {
            agent_id: waiter_id.clone(),
            wait: None,
            tool_specs: Vec::new(),
            enable_embedded_tools: true,
        })
        .unwrap();
    let [Ready::CallModel { call_id, .. }] = restarted.as_slice() else {
        panic!("expected restarted waiter");
    };
    engine
        .handle(Notice::ModelFinish {
            agent_id: waiter_id.clone(),
            call_id: call_id.clone(),
            tools: vec![
                ToolCallRef::new(first_tool.clone(), observed_spec.clone()),
                ToolCallRef::new(second_tool.clone(), observed_spec),
            ],
        })
        .unwrap();
    let (first_target, first_call) = spawn(&mut engine, false);
    let (second_target, _) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: first_target.clone(),
            target_call_id: first_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), first_tool, WaitMode::Blocking),
        })
        .unwrap();
    let retry_ready = engine
        .handle(Notice::CallAgent {
            agent_id: second_target,
            wait: Some(AgentWait::new(
                waiter_id.clone(),
                second_tool,
                WaitMode::Blocking,
            )),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [Ready::RetryLater { .. }] = retry_ready.as_slice() else {
        panic!("expected retry");
    };
    engine
        .handle(Notice::Cancel {
            agent_id: waiter_id,
        })
        .unwrap();

    assert_eq!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: first_target,
                call_id: first_call,
                tools: Vec::new(),
            })
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn cancel_notifies_every_watch_of_the_current_run() {
    let mut engine = AgentEngine::default();
    let (first_waiter, _, first_tool) = make_waiter(&mut engine);
    let (second_waiter, _, second_tool) = make_waiter(&mut engine);
    let (observed_id, observed_call) = spawn(&mut engine, false);
    for wait in [
        AgentWait::new(first_waiter, first_tool, WaitMode::NonBlocking),
        AgentWait::new(second_waiter, second_tool, WaitMode::NonBlocking),
    ] {
        engine
            .handle(Notice::WatchAgent {
                target_id: observed_id.clone(),
                target_call_id: observed_call.clone(),
                wait,
            })
            .unwrap();
    }

    let ready = engine
        .handle(Notice::Cancel {
            agent_id: observed_id,
        })
        .unwrap();
    assert_eq!(ready.len(), 3);
    assert!(ready[1..].iter().all(|item| matches!(
        item,
        Ready::NotifyAgent {
            kind: AgentNoticeKind::Cancelled,
            ..
        }
    )));
}
