use super::*;

use crate::engine::error::Error;
use crate::engine::notice::Notice;
use crate::engine::ready::Ready;
use crate::engine::tool::call::ToolCallId;
use crate::engine::tool::{ToolCallRef, ToolSpecId, ToolSpecIdError};

fn spec(domain: &str, name: &str) -> ToolSpecId {
    ToolSpecId::new(domain.to_string(), name.to_string()).unwrap()
}

fn tool(call_id: &str, spec_id: ToolSpecId) -> ToolCallRef {
    ToolCallRef::new(ToolCallId::new(call_id.to_string()), spec_id)
}

fn start_model(
    engine: &mut AgentEngine,
    agent_id: Option<AgentId>,
    tool_specs: Vec<ToolSpecId>,
    enable_embedded_tools: bool,
) -> (AgentId, crate::cell::id::ModelCallId, Vec<ToolSpecId>) {
    let ready = engine
        .handle(Notice::CallModel {
            agent_id,
            tool_specs,
            enable_embedded_tools,
        })
        .unwrap();

    let [
        Ready::CallModel {
            agent_id,
            call_id,
            tool_specs,
        },
    ] = ready.as_slice()
    else {
        panic!("expected one model-call token");
    };

    (agent_id.clone(), call_id.clone(), tool_specs.clone())
}

#[test]
fn tool_spec_id_requires_ascii_kebab_case() {
    assert_eq!(
        spec("weather", "get-forecast").to_string(),
        "weather/get-forecast"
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
fn tool_conflicts_use_the_complete_id() {
    let mut engine = AgentEngine::default();
    let (_, _, visible) = start_model(
        &mut engine,
        None,
        vec![spec("one", "search"), spec("two", "search")],
        false,
    );
    assert_eq!(visible, vec![spec("one", "search"), spec("two", "search")]);

    let duplicate = engine.handle(Notice::CallModel {
        agent_id: None,
        tool_specs: vec![spec("one", "search"), spec("one", "search")],
        enable_embedded_tools: false,
    });
    assert_eq!(
        duplicate,
        Err(Error::DuplicateToolSpec {
            spec_id: spec("one", "search"),
        })
    );
}

#[test]
fn embedded_domain_is_reserved_and_call_agent_is_explicitly_enabled() {
    let mut engine = AgentEngine::default();
    let reserved = engine.handle(Notice::CallModel {
        agent_id: None,
        tool_specs: vec![spec("embedded", "custom")],
        enable_embedded_tools: false,
    });
    assert_eq!(
        reserved,
        Err(Error::ReservedToolDomain {
            spec_id: spec("embedded", "custom"),
        })
    );

    let (_, _, visible) = start_model(&mut engine, None, Vec::new(), true);
    assert_eq!(visible, vec![ToolSpecId::call_agent()]);
}

#[test]
fn unknown_agent_is_rejected_and_busy_agent_keeps_its_tool_set() {
    let mut engine = AgentEngine::default();
    let unknown = AgentId::new();
    assert_eq!(
        engine.handle(Notice::CallModel {
            agent_id: Some(unknown.clone()),
            tool_specs: Vec::new(),
            enable_embedded_tools: false,
        }),
        Err(Error::UnknownAgent { agent_id: unknown })
    );

    let first_spec = spec("first", "tool");
    let (agent_id, call_id, _) = start_model(&mut engine, None, vec![first_spec.clone()], false);
    assert!(matches!(
        engine.handle(Notice::CallModel {
            agent_id: Some(agent_id.clone()),
            tool_specs: vec![spec("second", "tool")],
            enable_embedded_tools: false,
        }),
        Err(Error::AgentCell { .. })
    ));

    assert!(matches!(
        engine.handle(Notice::ModelFinish {
            agent_id,
            call_id,
            tools: vec![tool("call", first_spec)],
        }),
        Ok(ready) if matches!(ready.as_slice(), [Ready::CallTools { .. }])
    ));
}

#[test]
fn model_calls_are_authorized_by_the_current_round_tool_set() {
    let mut engine = AgentEngine::default();
    let allowed = spec("allowed", "tool");
    let (agent_id, call_id, _) = start_model(&mut engine, None, vec![allowed.clone()], false);

    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: call_id.clone(),
            tools: vec![tool("call", spec("other", "tool"))],
        }),
        Err(Error::UnauthorizedToolSpec {
            spec_id: spec("other", "tool"),
        })
    );

    let ready = engine
        .handle(Notice::ModelFinish {
            agent_id,
            call_id,
            tools: vec![tool("call", allowed)],
        })
        .unwrap();
    assert!(matches!(ready.as_slice(), [Ready::CallTools { .. }]));
}

#[test]
fn duplicate_tool_call_ids_do_not_advance_the_cell() {
    let mut engine = AgentEngine::default();
    let spec_id = spec("domain", "tool");
    let (agent_id, call_id, _) = start_model(&mut engine, None, vec![spec_id.clone()], false);

    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id: call_id.clone(),
            tools: vec![tool("same", spec_id.clone()), tool("same", spec_id.clone())],
        }),
        Err(Error::DuplicateToolCall {
            call_id: ToolCallId::new("same".to_string()),
        })
    );

    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id,
                call_id,
                tools: vec![tool("unique", spec_id)],
            })
            .is_ok()
    );
}

#[test]
fn ordinary_tools_are_grouped_and_agent_calls_are_intercepted() {
    let mut engine = AgentEngine::default();
    let ordinary = spec("domain", "ordinary");
    let (agent_id, call_id, _) = start_model(&mut engine, None, vec![ordinary.clone()], true);
    let ordinary_call = tool("ordinary-call", ordinary);

    let ready = engine
        .handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id,
            tools: vec![
                tool("agent-one", ToolSpecId::call_agent()),
                ordinary_call.clone(),
                tool("agent-two", ToolSpecId::call_agent()),
            ],
        })
        .unwrap();

    assert_eq!(
        ready,
        vec![
            Ready::CallTools {
                agent_id: agent_id.clone(),
                tools: vec![ordinary_call],
            },
            Ready::CallAgent {
                agent_id: agent_id.clone(),
                call_id: ToolCallId::new("agent-one".to_string()),
            },
            Ready::CallAgent {
                agent_id,
                call_id: ToolCallId::new("agent-two".to_string()),
            },
        ]
    );
}

#[test]
fn external_tool_finishes_control_when_an_agent_returns_to_standby() {
    let mut engine = AgentEngine::default();
    let (agent_id, call_id, _) = start_model(&mut engine, None, Vec::new(), true);
    engine
        .handle(Notice::ModelFinish {
            agent_id: agent_id.clone(),
            call_id,
            tools: vec![tool("child", ToolSpecId::call_agent())],
        })
        .unwrap();

    let ready = engine
        .handle(Notice::ToolFinish {
            agent_id: agent_id.clone(),
            call_id: ToolCallId::new("child".to_string()),
        })
        .unwrap();
    assert_eq!(ready, vec![Ready::Standby { agent_id }]);
}

#[test]
fn tool_sets_change_between_rounds_and_agents_are_isolated() {
    let mut engine = AgentEngine::default();
    let (first_agent, first_call, _) =
        start_model(&mut engine, None, vec![spec("round", "one")], false);
    let (second_agent, second_call, _) =
        start_model(&mut engine, None, vec![spec("other", "tool")], false);

    engine
        .handle(Notice::ModelFinish {
            agent_id: first_agent.clone(),
            call_id: first_call,
            tools: Vec::new(),
        })
        .unwrap();
    let (_, next_call, _) = start_model(
        &mut engine,
        Some(first_agent.clone()),
        vec![spec("round", "two")],
        false,
    );

    assert_eq!(
        engine.handle(Notice::ModelFinish {
            agent_id: first_agent,
            call_id: next_call,
            tools: vec![tool("old", spec("round", "one"))],
        }),
        Err(Error::UnauthorizedToolSpec {
            spec_id: spec("round", "one"),
        })
    );
    assert!(
        engine
            .handle(Notice::ModelFinish {
                agent_id: second_agent,
                call_id: second_call,
                tools: vec![tool("other", spec("other", "tool"))],
            })
            .is_ok()
    );
}

#[test]
fn cancel_clears_the_active_round_without_removing_the_agent() {
    let mut engine = AgentEngine::default();
    let (agent_id, _, _) = start_model(&mut engine, None, vec![spec("domain", "tool")], false);

    assert_eq!(
        engine.handle(Notice::Cancel {
            agent_id: agent_id.clone(),
        }),
        Ok(vec![Ready::Standby {
            agent_id: agent_id.clone(),
        }])
    );
    assert!(
        engine
            .handle(Notice::CallModel {
                agent_id: Some(agent_id),
                tool_specs: Vec::new(),
                enable_embedded_tools: false,
            })
            .is_ok()
    );
}
