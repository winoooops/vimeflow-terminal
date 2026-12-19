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

/// Tall enough for an expanded card with its traces next to a compact one.
const NAV_ROWS: u16 = 60;

fn traced_agent(pane_id: &str, focused: bool) -> ClientShellAgent {
    let mut telemetry = PaneTelemetry::with_agent("claude");
    telemetry.tool_calls.push_back(serde_json::json!({
        "toolUseId": "t1", "tool": "Read", "status": "done", "args": "src/main.rs"
    }));
    telemetry.tool_calls.push_back(serde_json::json!({
        "toolUseId": "t2", "tool": "Bash", "status": "done", "args": "cargo test --locked"
    }));
    let mut agent = card_agent(pane_id, AgentStatus::Working, focused);
    agent.telemetry = Some(serde_json::to_value(&telemetry).expect("telemetry json"));
    agent
}

fn nav_state(config: &Config, agents: Vec<ClientShellAgent>) -> ClientShellState {
    let mut projected = snapshot();
    projected.agents = agents;
    let mut state = ClientShellState::new(ClientShellConfig::from_config(config));
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    state.compose(106, NAV_ROWS).expect("agent cards frame");
    state
}

fn frame_text(state: &mut ClientShellState) -> String {
    let frame = state.compose(106, NAV_ROWS).expect("agent cards frame");
    frame
        .cells
        .chunks(frame.width as usize)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn focus_agents(state: &mut ClientShellState) {
    let mut outcome = ClientShellInput::default();
    state.record_binding(
        crate::input::KeybindMatch::Action(crate::input::KeybindAction::FocusAgents),
        &mut outcome,
    );
    assert!(
        outcome.actions.is_empty(),
        "navigation never reaches the server"
    );
}

fn card_height(state: &ClientShellState, pane_id: &str) -> u16 {
    state
        .hits
        .agents
        .iter()
        .find(|(_, id)| id == pane_id)
        .map(|(rect, _)| rect.height)
        .unwrap_or_else(|| panic!("{pane_id} has no card"))
}

#[test]
fn focus_agents_is_bound_to_prefix_a_by_default() {
    let keybinds = Config::default().keybinds();
    assert_eq!(
        keybinds.focus_agents.prefix_rhs_label().as_deref(),
        Some("a")
    );
}

#[test]
fn the_card_cursor_moves_without_focusing_and_enter_commits() {
    let mut state = nav_state(
        &Config::default(),
        vec![
            card_agent("pane_1", AgentStatus::Working, true),
            card_agent("pane_2", AgentStatus::Blocked, false),
        ],
    );
    focus_agents(&mut state);
    assert_eq!(state.mode, ClientShellMode::Agents);
    assert_eq!(state.agent_nav.card_cursor.as_deref(), Some("pane_1"));

    let moved = state.handle_input_bytes(b"j");
    assert!(moved.actions.is_empty(), "moving must not focus the pane");
    assert_eq!(state.agent_nav.card_cursor.as_deref(), Some("pane_2"));
    let text = frame_text(&mut state);
    assert!(text.contains("AGENTS"), "frame: {text}");
    assert!(
        card_height(&state, "pane_2") > card_height(&state, "pane_1"),
        "the cursor's card expands instead of the focused one: {text}"
    );

    // Clamped at the end, no wrap.
    state.handle_input_bytes(b"j");
    assert_eq!(state.agent_nav.card_cursor.as_deref(), Some("pane_2"));

    let commit = state.handle_input_bytes(b"\r");
    let [ClientShellAction::Endpoint { request, .. }] = &commit.actions[..] else {
        panic!("enter should focus the pane: {:?}", commit.actions);
    };
    assert!(matches!(
        &request.method,
        crate::api::schema::Method::PaneFocus(target) if target.pane_id == "pane_2"
    ));
    assert_eq!(state.mode, ClientShellMode::Terminal);
    assert!(state.agent_nav.card_cursor.is_none());
}

#[test]
fn descending_walks_traces_and_opens_the_detail_panel() {
    let mut state = nav_state(&Config::default(), vec![traced_agent("pane_1", true)]);
    focus_agents(&mut state);

    state.handle_input_bytes(b"l");
    assert_eq!(
        state.agent_nav.trace_focus,
        Some(("pane_1".into(), "t2".into())),
        "l lands on the newest selectable call"
    );
    state.handle_input_bytes(b"j");
    assert_eq!(state.agent_nav.trace_focus.as_ref().unwrap().1, "t1");
    state.handle_input_bytes(b"j");
    assert_eq!(state.agent_nav.trace_focus.as_ref().unwrap().1, "t1");
    state.handle_input_bytes(b"k");
    assert_eq!(state.agent_nav.trace_focus.as_ref().unwrap().1, "t2");

    let text = frame_text(&mut state);
    assert!(text.contains("TRACE"), "frame: {text}");
    assert!(
        state
            .hits
            .agent_traces
            .iter()
            .any(|(_, pane, id)| pane == "pane_1" && id == "t2"),
        "selected trace row is hit-testable"
    );

    state.handle_input_bytes(b"o");
    assert!(state.agent_nav.trace_panel.is_some());
    let text = frame_text(&mut state);
    assert!(text.contains("Trace — Bash"), "frame: {text}");
    assert!(text.contains("cargo test --locked"), "frame: {text}");

    // q closes the panel but keeps the selection; h climbs to the card zone.
    state.handle_input_bytes(b"q");
    assert!(state.agent_nav.trace_panel.is_none());
    assert_eq!(state.agent_nav.trace_focus.as_ref().unwrap().1, "t2");
    state.handle_input_bytes(b"h");
    assert!(state.agent_nav.trace_focus.is_none());
    assert_eq!(state.mode, ClientShellMode::Agents);
    state.handle_input_bytes(b"q");
    assert_eq!(state.mode, ClientShellMode::Terminal);
}

#[test]
fn focus_agents_is_refused_without_cards() {
    let mut config = Config::default();
    config.ui.sidebar.agents_view = crate::config::AgentsViewConfig::Legacy;
    let mut state = nav_state(
        &config,
        vec![card_agent("pane_1", AgentStatus::Working, true)],
    );
    focus_agents(&mut state);
    assert_eq!(state.mode, ClientShellMode::Terminal);

    let mut state = nav_state(&Config::default(), Vec::new());
    focus_agents(&mut state);
    assert_eq!(state.mode, ClientShellMode::Terminal);
}

#[test]
fn a_cursor_whose_card_left_the_list_ends_the_mode() {
    let mut state = nav_state(
        &Config::default(),
        vec![
            card_agent("pane_1", AgentStatus::Working, true),
            card_agent("pane_2", AgentStatus::Blocked, false),
        ],
    );
    focus_agents(&mut state);
    state.handle_input_bytes(b"j");

    let mut projected = snapshot();
    projected.agents = vec![card_agent("pane_1", AgentStatus::Working, true)];
    state.set_snapshot(Box::new(projected));
    state.compose(106, NAV_ROWS);

    assert_eq!(state.mode, ClientShellMode::Terminal);
    assert!(state.agent_nav.card_cursor.is_none());
}

#[test]
fn clicking_a_trace_selects_it_and_a_second_click_opens_it() {
    let mut state = nav_state(&Config::default(), vec![traced_agent("pane_1", true)]);
    let click = |state: &mut ClientShellState, rect: Rect| {
        state.handle_raw_events(vec![RawInputEvent::Mouse(crossterm::event::MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + 2,
            row: rect.y,
            modifiers: KeyModifiers::empty(),
        })])
    };
    let (rect, pane, id) = state.hits.agent_traces.first().cloned().unwrap_or_else(|| {
        panic!(
            "the focused card exports its trace rows: body {:?} cards {:?}",
            state.hits.agent_body, state.hits.agents
        )
    });

    let first = click(&mut state, rect);
    assert!(
        first.actions.is_empty(),
        "a trace click is not a pane click"
    );
    assert_eq!(state.agent_nav.trace_focus, Some((pane, id)));
    assert_eq!(
        state.mode,
        ClientShellMode::Terminal,
        "selection alone is modeless"
    );

    state.compose(106, NAV_ROWS);
    let rect = state.hits.agent_traces[0].0;
    click(&mut state, rect);
    assert!(state.agent_nav.trace_panel.is_some());
    assert_eq!(state.mode, ClientShellMode::Agents);
}
