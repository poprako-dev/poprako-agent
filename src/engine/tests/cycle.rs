use super::*;

fn pending_agent_call(engine: &mut AgentEngine, token: &str) -> (AgentId, ModelCallId, ToolCallId) {
    let (agent_id, model_call) = spawn(engine, true);
    let tool_call = ToolCallId::new(token.to_string());
    engine
        .handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: model_call.clone(),
            tools: vec![ToolCallRef::new(
                tool_call.clone(),
                ToolSpecId::call_agent(),
            )],
        })
        .unwrap();
    (agent_id, model_call, tool_call)
}

#[test]
fn two_node_blocking_cycle_is_rejected_without_consuming_call() {
    let mut engine = AgentEngine::default();
    let (first_id, first_call, first_tool) = pending_agent_call(&mut engine, "first");
    let (second_id, second_call, second_tool) = pending_agent_call(&mut engine, "second");
    engine
        .handle(Notice::WatchAgent {
            target_id: second_id.clone(),
            target_call_id: second_call,
            wait: AgentWait::new(first_id.clone(), first_tool, WaitMode::Blocking),
        })
        .unwrap();
    let second_wait = AgentWait::new(second_id.clone(), second_tool.clone(), WaitMode::Blocking);
    let expected = Err(Error::AgentWaitCycle {
        waiter_id: second_id.clone(),
        target_id: first_id.clone(),
    });
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: first_id.clone(),
            target_call_id: first_call.clone(),
            wait: second_wait.clone(),
        }),
        expected
    );
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: first_id,
            target_call_id: first_call,
            wait: second_wait,
        }),
        expected
    );
}

#[test]
fn non_blocking_path_does_not_form_a_cycle() {
    let mut engine = AgentEngine::default();
    let (first_id, first_call, first_tool) = pending_agent_call(&mut engine, "first");
    let (second_id, second_call, second_tool) = pending_agent_call(&mut engine, "second");
    engine
        .handle(Notice::WatchAgent {
            target_id: second_id.clone(),
            target_call_id: second_call,
            wait: AgentWait::new(first_id.clone(), first_tool, WaitMode::NonBlocking),
        })
        .unwrap();
    assert!(
        engine
            .handle(Notice::WatchAgent {
                target_id: first_id,
                target_call_id: first_call,
                wait: AgentWait::new(second_id, second_tool, WaitMode::Blocking),
            })
            .is_ok()
    );
}

#[test]
fn three_node_blocking_cycle_is_rejected() {
    let mut engine = AgentEngine::default();
    let (first_id, first_call, first_tool) = pending_agent_call(&mut engine, "first");
    let (second_id, second_call, second_tool) = pending_agent_call(&mut engine, "second");
    let (third_id, third_call, third_tool) = pending_agent_call(&mut engine, "third");
    engine
        .handle(Notice::WatchAgent {
            target_id: second_id.clone(),
            target_call_id: second_call,
            wait: AgentWait::new(first_id.clone(), first_tool, WaitMode::Blocking),
        })
        .unwrap();
    engine
        .handle(Notice::WatchAgent {
            target_id: third_id.clone(),
            target_call_id: third_call,
            wait: AgentWait::new(second_id, second_tool, WaitMode::Blocking),
        })
        .unwrap();
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: first_id.clone(),
            target_call_id: first_call,
            wait: AgentWait::new(third_id.clone(), third_tool, WaitMode::Blocking),
        }),
        Err(Error::AgentWaitCycle {
            waiter_id: third_id,
            target_id: first_id,
        })
    );
}
