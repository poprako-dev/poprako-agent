use super::*;

use crate::engine::tool::ToolSpecIdError;

fn tool(call_id: &str, spec_id: ToolSpecId) -> ToolCallRef {
    ToolCallRef::new(ToolCallId::new(call_id.to_string()), spec_id)
}

#[test]
fn tool_spec_ids_enforce_complete_ascii_kebab_case() {
    assert_eq!(
        ToolSpecId::new("valid-domain".to_string(), "valid-name".to_string())
            .unwrap()
            .to_string(),
        "valid-domain/valid-name"
    );
    assert_eq!(
        ToolSpecId::new("BadDomain".to_string(), "tool".to_string()),
        Err(ToolSpecIdError::InvalidDomain {
            domain: "BadDomain".to_string(),
        })
    );
    assert_eq!(
        ToolSpecId::new("domain".to_string(), "bad_name".to_string()),
        Err(ToolSpecIdError::InvalidName {
            name: "bad_name".to_string(),
        })
    );
}

#[test]
fn tool_specs_and_model_calls_are_validated_without_partial_progress() {
    let mut engine = AgentEngine::default();
    let allowed = ToolSpecId::new("domain".to_string(), "allowed".to_string()).unwrap();
    let duplicate = engine.handle(Notice::SpawnAgent {
        tool_specs: vec![allowed.clone(), allowed.clone()],
        enable_embedded_tools: false,
    });
    assert_eq!(
        duplicate,
        Err(Error::DuplicateToolSpec {
            spec_id: allowed.clone(),
        })
    );
    assert_eq!(engine.agents.len(), 0);

    let reserved = ToolSpecId::new("embedded".to_string(), "custom".to_string()).unwrap();
    assert_eq!(
        engine.handle(Notice::SpawnAgent {
            tool_specs: vec![reserved.clone()],
            enable_embedded_tools: false,
        }),
        Err(Error::ReservedToolDomain { spec_id: reserved })
    );
    assert_eq!(engine.agents.len(), 0);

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
    let denied = ToolSpecId::new("domain".to_string(), "denied".to_string()).unwrap();
    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: call_id.clone(),
            tools: vec![tool("denied", denied.clone())],
        }),
        Err(Error::UnauthorizedToolSpec { spec_id: denied })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: agent_id.clone(),
                call_id: call_id.clone(),
                tools: vec![tool("allowed", allowed)],
            })
            .is_ok()
    );
}

#[test]
fn standby_target_and_late_notification_finish_are_rejected() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (observed_id, observed_call) = spawn(&mut engine, false);
    engine
        .handle(Notice::ModelFinish {
            agent_id: observed_id.clone(),
            call_id: observed_call.clone(),
            tools: Vec::new(),
        })
        .unwrap();
    assert_eq!(
        engine.handle(Notice::WatchAgent {
            target_id: observed_id.clone(),
            target_call_id: observed_call,
            wait: AgentWait::new(waiter_id, waiter_tool, WaitMode::Blocking),
        }),
        Err(Error::TargetNotRunning {
            agent_id: observed_id,
        })
    );

    let watch_id = WatchId::new();
    assert_eq!(
        engine.handle(Notice::NotifyAgentFinish {
            watch_id: watch_id.clone(),
        }),
        Err(Error::UnknownWatch { watch_id })
    );
}

#[test]
fn blocking_notification_finish_cascades_notifications() {
    let mut engine = AgentEngine::default();
    let (grand_id, _, grand_tool) = make_waiter(&mut engine);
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
    let parent_call = engine
        .agents
        .get(&parent_id)
        .and_then(AgentRun::model_call_id)
        .cloned()
        .unwrap();
    engine
        .handle(Notice::WatchAgent {
            target_id: parent_id.clone(),
            target_call_id: parent_call,
            wait: AgentWait::new(grand_id, grand_tool, WaitMode::Blocking),
        })
        .unwrap();
    let child_done = engine
        .handle(Notice::ModelFinish {
            agent_id: child_id.clone(),
            call_id: child_call.clone(),
            tools: Vec::new(),
        })
        .unwrap();
    let Ready::NotifyAgent { watch_id, .. } = &child_done[1] else {
        panic!("expected child notification");
    };
    let parent_done = engine
        .handle(Notice::NotifyAgentFinish {
            watch_id: watch_id.clone(),
        })
        .unwrap();
    assert!(matches!(
        parent_done.as_slice(),
        [Ready::Standby { .. }, Ready::NotifyAgent { .. }]
    ));
}

#[test]
fn freeing_a_whole_subtree_silently_drops_internal_watches() {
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
            agent_id: child_id, ..
        },
    ] = child_ready.as_slice()
    else {
        panic!("expected child call");
    };
    assert_eq!(
        engine
            .handle(Notice::FreeAgent {
                agent_id: parent_id.clone(),
            })
            .unwrap(),
        vec![Ready::AgentsFreed {
            agents: vec![parent_id, child_id.clone()],
        }]
    );
}

#[test]
fn calling_an_existing_agent_does_not_change_its_parent() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, parent_tool) = make_waiter(&mut engine);
    let child_ready = engine
        .handle(Notice::AttachAgent {
            parent_id: parent_id.clone(),
            call_id: parent_tool,
            wait_mode: WaitMode::NonBlocking,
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
    engine
        .handle(Notice::ModelFinish {
            agent_id: child_id.clone(),
            call_id: child_call.clone(),
            tools: Vec::new(),
        })
        .unwrap();

    assert!(
        engine
            .handle(Notice::CallAgent {
                agent_id: child_id.clone(),
                wait: None,
                tool_specs: Vec::new(),
                enable_embedded_tools: false,
            })
            .is_ok()
    );
    assert_eq!(engine.tree.parent(child_id), Some(&parent_id));
}

#[test]
fn successful_resubmission_registers_original_wait() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (observed_id, observed_call) = spawn(&mut engine, false);
    let retry_ready = engine
        .handle(Notice::CallAgent {
            agent_id: observed_id.clone(),
            wait: Some(AgentWait::new(
                waiter_id.clone(),
                waiter_tool.clone(),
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
        .handle(Notice::ModelFinish {
            agent_id: observed_id.clone(),
            call_id: observed_call,
            tools: Vec::new(),
        })
        .unwrap();
    let called = engine
        .handle(Notice::CallAgent {
            agent_id: observed_id.clone(),
            wait: Some(AgentWait::new(
                waiter_id.clone(),
                waiter_tool,
                WaitMode::Blocking,
            )),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [Ready::CallModel { call_id, .. }] = called.as_slice() else {
        panic!("expected retried model call");
    };
    let finished = engine
        .handle(Notice::ModelFinish {
            agent_id: observed_id,
            call_id: call_id.clone(),
            tools: Vec::new(),
        })
        .unwrap();
    assert!(matches!(
        finished.as_slice(),
        [Ready::Standby { .. }, Ready::NotifyAgent {
            waiter_id: notified,
            ..
        }] if notified == &waiter_id
    ));
}

#[test]
fn freeing_buffered_waiter_makes_resubmission_unknown() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (observed_id, _) = spawn(&mut engine, false);
    let retry_ready = engine
        .handle(Notice::CallAgent {
            agent_id: observed_id.clone(),
            wait: Some(AgentWait::new(
                waiter_id.clone(),
                waiter_tool.clone(),
                WaitMode::Blocking,
            )),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        })
        .unwrap();
    let [Ready::RetryLater { .. }] = retry_ready.as_slice() else {
        panic!("expected retry");
    };

    assert_eq!(
        engine
            .handle(Notice::FreeAgent {
                agent_id: waiter_id.clone(),
            })
            .unwrap(),
        vec![Ready::AgentsFreed {
            agents: vec![waiter_id.clone()],
        }]
    );
    assert_eq!(
        engine.handle(Notice::CallAgent {
            agent_id: observed_id.clone(),
            wait: Some(AgentWait::new(
                waiter_id.clone(),
                waiter_tool.clone(),
                WaitMode::Blocking,
            )),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        }),
        Err(Error::UnknownAgent {
            agent_id: waiter_id,
        })
    );
    assert!(engine.agents.contains_key(&observed_id));
}

#[test]
fn free_preserves_unprocessed_notice_without_redelivery() {
    let mut engine = AgentEngine::default();
    let (waiter_id, _, waiter_tool) = make_waiter(&mut engine);
    let (observed_id, observed_call) = spawn(&mut engine, false);
    engine
        .handle(Notice::WatchAgent {
            target_id: observed_id.clone(),
            target_call_id: observed_call.clone(),
            wait: AgentWait::new(waiter_id, waiter_tool, WaitMode::Blocking),
        })
        .unwrap();
    let completed = engine
        .handle(Notice::ModelFinish {
            agent_id: observed_id.clone(),
            call_id: observed_call,
            tools: Vec::new(),
        })
        .unwrap();
    let Ready::NotifyAgent { watch_id, .. } = &completed[1] else {
        panic!("expected standby notification");
    };
    let watch_id = watch_id.clone();

    let freed = engine
        .handle(Notice::FreeAgent {
            agent_id: observed_id,
        })
        .unwrap();
    assert!(matches!(freed.as_slice(), [Ready::AgentsFreed { .. }]));
    assert!(
        engine
            .handle(Notice::NotifyAgentFinish {
                watch_id: watch_id.clone(),
            })
            .is_ok()
    );
    assert_eq!(
        engine.handle(Notice::NotifyAgentFinish {
            watch_id: watch_id.clone(),
        }),
        Err(Error::UnknownWatch { watch_id })
    );
}

#[test]
fn freeing_attached_leaf_preserves_its_parent() {
    let mut engine = AgentEngine::default();
    let (parent_id, _, parent_tool) = make_waiter(&mut engine);
    let leaf_ready = engine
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
            agent_id: leaf_id,
            call_id: leaf_call,
            ..
        },
    ] = leaf_ready.as_slice()
    else {
        panic!("expected leaf call");
    };

    let freed = engine
        .handle(Notice::FreeAgent {
            agent_id: leaf_id.clone(),
        })
        .unwrap();
    assert!(matches!(
        freed.first(),
        Some(Ready::AgentsFreed { agents }) if agents == &vec![leaf_id.clone()]
    ));
    assert!(engine.agents.contains_key(&parent_id));
    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: leaf_id.clone(),
            call_id: leaf_call.clone(),
            tools: Vec::new(),
        }),
        Err(Error::UnknownAgent {
            agent_id: leaf_id.clone(),
        })
    );
}
