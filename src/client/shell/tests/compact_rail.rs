// Fork-owned tests for the vimeflow collapsed-sidebar rail settings.
use super::*;
use crate::client::shell::render::sidebar::{
    compact_rail_agent_leading, compact_rail_agent_mark, RailLeading,
};
use crate::config::CompactRailLeadingConfig;
use crate::detect::Agent;

fn rail_agent(pane_id: &str, agent: &str, focused: bool) -> ClientShellAgent {
    ClientShellAgent {
        pane_id: pane_id.into(),
        workspace_id: "ws_1".into(),
        tab_id: "tab_1".into(),
        name: None,
        display_agent: None,
        agent: Some(agent.into()),
        title: None,
        terminal_title: None,
        terminal_title_stripped: None,
        agent_status: AgentStatus::Working,
        state_change_seq: 1,
        state_labels: Vec::new(),
        tokens: Vec::new(),
        focused,
        telemetry: None,
    }
}

fn collapsed_rail_rows(config: ClientShellConfig) -> Vec<String> {
    let mut projected = snapshot();
    projected.agents = vec![rail_agent("pane_1", "claude", true)];
    let mut state = ClientShellState::new(config);
    state.sidebar_collapsed = true;
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    let frame = state.compose(106, 20).expect("collapsed sidebar frame");
    let buffer = frame.to_ratatui_buffer().expect("collapsed sidebar buffer");
    let row = state.hits.agents.first().expect("agent row hit").0;
    let workspace = state.hits.workspaces[0].rect;
    [workspace, row]
        .iter()
        .map(|rect| {
            (rect.x..rect.x + rect.width)
                .map(|x| buffer[(x, rect.y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn compact_rail_agent_marks_are_unique_and_two_cells_wide() {
    let marks = Agent::ALL.map(compact_rail_agent_mark);
    for mark in marks {
        assert_eq!(unicode_width::UnicodeWidthStr::width(mark), 2, "{mark}");
    }
    let unique = marks.iter().collect::<std::collections::HashSet<_>>();
    assert_eq!(unique.len(), marks.len(), "agent marks must be unique");
}

#[test]
fn unset_leading_follows_compact_rail_numbers() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    for (numbers, expected) in [(true, RailLeading::Number(3)), (false, RailLeading::None)] {
        config.compact_rail_numbers = numbers;
        config.compact_rail_leading = None;
        assert_eq!(
            compact_rail_agent_leading(&config, 3, Some(Agent::Claude)),
            expected,
            "compact_rail_numbers={numbers}"
        );
    }
}

#[test]
fn explicit_leading_overrides_compact_rail_numbers() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.compact_rail_numbers = false;
    config.compact_rail_leading = Some(CompactRailLeadingConfig::Number);
    assert_eq!(
        compact_rail_agent_leading(&config, 2, None),
        RailLeading::Number(2)
    );
    config.compact_rail_numbers = true;
    config.compact_rail_leading = Some(CompactRailLeadingConfig::None);
    assert_eq!(
        compact_rail_agent_leading(&config, 2, None),
        RailLeading::None
    );
}

#[test]
fn agent_leading_uses_configured_mark_then_default_then_blank() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.compact_rail_leading = Some(CompactRailLeadingConfig::Agent);
    config
        .compact_rail_marks
        .insert("claude".into(), "CC".into());
    assert_eq!(
        compact_rail_agent_leading(&config, 1, Some(Agent::Claude)),
        RailLeading::Glyph("CC".into())
    );
    assert_eq!(
        compact_rail_agent_leading(&config, 1, Some(Agent::Codex)),
        RailLeading::Glyph("Cx".into())
    );
    assert_eq!(
        compact_rail_agent_leading(&config, 1, None),
        RailLeading::Glyph("  ".into())
    );
}

#[test]
fn collapsed_rail_renders_numbers_by_default() {
    let rows = collapsed_rail_rows(ClientShellConfig::from_config(&Config::default()));
    assert!(rows[0].starts_with("1 "), "workspace row: {:?}", rows[0]);
    assert!(rows[1].starts_with("1 "), "agent row: {:?}", rows[1]);
}

#[test]
fn collapsed_rail_renders_agent_marks() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.compact_rail_leading = Some(CompactRailLeadingConfig::Agent);
    let rows = collapsed_rail_rows(config);
    assert!(rows[1].starts_with("Cl"), "agent row: {:?}", rows[1]);
}

#[test]
fn collapsed_rail_centers_the_dot_without_numbers() {
    let mut config = ClientShellConfig::from_config(&Config::default());
    config.compact_rail_numbers = false;
    let rows = collapsed_rail_rows(config);
    for row in &rows {
        assert!(
            !row.chars().any(|ch| ch.is_ascii_digit()),
            "row should not show a position: {row:?}"
        );
    }
}
