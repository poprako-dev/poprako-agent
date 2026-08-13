use super::*;

fn notified_blocking_watch(engine: &mut AgentEngine) -> (AgentId, ToolCallId, AgentId, WatchId) {
    let (waiter_id, _, waiter_tool) = make_waiter(engine);
    let (target_id, target_call) = spawn(engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), waiter_tool.clone(), WaitMode::Blocking),
        })
        .unwrap();
    let ready = engine
        .handle(Notice::ModelFinish {
            agent_id: target_id.clone(),
            call_id: target_call,
            tools: Vec::new(),
        })
        .unwrap();
    let Ready::NotifyAgent { watch_id, .. } = &ready[1] else {
        panic!("expected notification");
    };
    (waiter_id, waiter_tool, target_id, watch_id.clone())
}

#[test]
fn active_and_notified_blocking_calls_reject_external_finish() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (target_id, target_call) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: target_id.clone(),
            target_call_id: target_call.clone(),
            wait: AgentWait::new(waiter_id.clone(), waiter_tool.clone(), WaitMode::Blocking),
        })
        .unwrap();
    let held = Error::BlockingAgentCallHeld {
        agent_id: waiter_id.clone(),
        call_id: waiter_tool.clone(),
    };
    assert_eq!(
        engine.handle(Notice::ToolFinish {
            agent_id: waiter_id.clone(),
            call_id: waiter_tool.clone(),
        }),
        Err(held)
    );
    engine
        .handle(Notice::ModelFinish {
            agent_id: target_id,
            call_id: target_call,
            tools: Vec::new(),
        })
        .unwrap();
    assert!(matches!(
        engine.handle(Notice::ToolFinish {
            agent_id: waiter_id,
            call_id: waiter_tool,
        }),
        Err(Error::BlockingAgentCallHeld { .. })
    ));
}

#[test]
fn failed_notification_finish_retains_watch_for_retry() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, _, watch_id) = notified_blocking_watch(&mut engine);
    let waiter = engine.agents.remove(&waiter_id).unwrap();
    assert_eq!(
        engine.handle(Notice::NotifyAgentFinish {
            watch_id: watch_id.clone(),
        }),
        Err(Error::UnknownAgent {
            agent_id: waiter_id.clone(),
        })
    );
    engine.agents.insert(waiter_id.clone(), waiter);
    assert_eq!(
        engine
            .handle(Notice::NotifyAgentFinish { watch_id })
            .unwrap(),
        vec![Ready::Standby {
            agent_id: waiter_id,
        }]
    );
}

#[test]
fn freeing_notified_target_does_not_replace_original_notice() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, target_id, watch_id) = notified_blocking_watch(&mut engine);
    assert_eq!(
        engine
            .handle(Notice::FreeAgent {
                agent_id: target_id
            })
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        engine
            .handle(Notice::NotifyAgentFinish { watch_id })
            .unwrap(),
        vec![Ready::Standby {
            agent_id: waiter_id,
        }]
    );
}
