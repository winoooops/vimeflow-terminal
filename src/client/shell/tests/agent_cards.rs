// Fork-owned tests for the vimeflow agent cards view.
use super::*;
use herdr_agent_watcher::daemon::store::PaneTelemetry;

fn card_agent(pane_id: &str, status: AgentStatus, focused: bool) -> ClientShellAgent {
    ClientShellAgent {
        pane_id: pane_id.into(),
        workspace_id: "ws_1".into(),
        tab_id: "tab_1".into(),
        name: None,
        display_agent: None,
        agent: Some("claude".into()),
        title: None,
        terminal_title: None,
        terminal_title_stripped: None,
        agent_status: status,
        state_change_seq: 1,
        state_labels: Vec::new(),
        tokens: Vec::new(),
        focused,
        telemetry: None,
    }
}

fn compose_text(config: &Config, agents: Vec<ClientShellAgent>) -> (ClientShellState, String) {
    let mut projected = snapshot();
    projected.agents = agents;
    let mut state = ClientShellState::new(ClientShellConfig::from_config(config));
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    let frame = state.compose(106, 30).expect("agent cards frame");
    let text = frame
        .cells
        .chunks(frame.width as usize)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    (state, text)
}

#[test]
fn cards_are_the_default_agent_view() {
    let (state, text) = compose_text(
        &Config::default(),
        vec![card_agent("pane_1", AgentStatus::Working, false)],
    );

    // A compact card is header, workspace task line and metrics.
    let (rect, pane_id) = state.hits.agents.first().expect("agent card hit");
    assert_eq!(pane_id, "pane_1");
    assert_eq!(rect.height, 3, "frame: {text}");
    assert!(text.contains("CLAUDE"), "frame: {text}");
    assert!(text.contains("0 calls"), "frame: {text}");
}

#[test]
fn snapshot_telemetry_reaches_the_card() {
    let mut telemetry = PaneTelemetry::with_agent("claude");
    telemetry.cwd = Some("/work/api".into());
    telemetry.title = Some(serde_json::json!({ "title": "port cards" }));
    let mut agent = card_agent("pane_1", AgentStatus::Working, false);
    agent.telemetry = Some(serde_json::to_value(&telemetry).expect("telemetry json"));

    let (_, text) = compose_text(&Config::default(), vec![agent]);

    // The 25-column sidebar truncates the line; the task is still the
    // telemetry's title rather than the stand-in card's bare workspace.
    assert!(text.contains("› port car"), "frame: {text}");
}

#[test]
fn hide_idle_drops_seen_idle_agents_and_counts_them() {
    let mut config = Config::default();
    config.ui.sidebar.agents_hide_idle = true;
    let (state, text) = compose_text(
        &config,
        vec![
            card_agent("pane_1", AgentStatus::Working, true),
            card_agent("pane_2", AgentStatus::Idle, false),
            card_agent("pane_3", AgentStatus::Blocked, false),
        ],
    );

    let listed = state
        .hits
        .agents
        .iter()
        .map(|(_, pane_id)| pane_id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(listed, ["pane_1", "pane_3"], "frame: {text}");
    assert!(text.contains("+1 idle hidden"), "frame: {text}");
}

#[test]
fn legacy_view_restores_upstream_token_rows() {
    let mut config = Config::default();
    config.ui.sidebar.agents_view = crate::config::AgentsViewConfig::Legacy;
    let (state, text) = compose_text(
        &config,
        vec![card_agent("pane_1", AgentStatus::Working, false)],
    );

    let (rect, _) = state.hits.agents.first().expect("agent row hit");
    assert_eq!(rect.height, 2, "frame: {text}");
    assert!(!text.contains("0 calls"), "frame: {text}");
}

#[test]
fn agent_telemetry_is_optional_on_the_wire() {
    let agent = card_agent("pane_1", AgentStatus::Working, false);
    let json = serde_json::to_value(&agent).expect("agent json");
    assert!(json.get("telemetry").is_none(), "{json}");
    let decoded: ClientShellAgent = serde_json::from_value(json).expect("upstream agent shape");
    assert_eq!(decoded, agent);
}
