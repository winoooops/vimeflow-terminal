// Fork-owned tests for the vimeflow tab island.
use super::*;

fn three_tabs(focused: usize) -> ClientShellSnapshot {
    let mut projected = snapshot();
    projected.tabs[0].focused = focused == 1;
    for number in 2..=3 {
        let mut tab = projected.tabs[0].clone();
        tab.tab_id = format!("tab_{number}");
        tab.number = number;
        tab.label = if number == 2 {
            "build".into()
        } else {
            number.to_string()
        };
        tab.custom_label = number == 2;
        tab.focused = number == focused;
        projected.tabs.push(tab);
    }
    projected
}

fn composed(config: &Config, projected: ClientShellSnapshot) -> (ClientShellState, String) {
    let mut state = ClientShellState::new(ClientShellConfig::from_config(config));
    state.set_snapshot(Box::new(projected));
    state.set_pane_surface(surface());
    let frame = state.compose(106, 20).expect("tab island frame");
    let tab_row = frame
        .cells
        .iter()
        .take(frame.width as usize)
        .map(|cell| cell.symbol.as_str())
        .collect::<String>();
    (state, tab_row)
}

fn mouse(state: &mut ClientShellState, kind: MouseEventKind, rect: Rect) -> ClientShellInput {
    state.handle_raw_events(vec![RawInputEvent::Mouse(crossterm::event::MouseEvent {
        kind,
        column: rect.x,
        row: rect.y,
        modifiers: KeyModifiers::empty(),
    })])
}

#[test]
fn the_island_is_the_default_tab_bar() {
    let (state, tab_row) = composed(&Config::default(), three_tabs(1));

    assert!(tab_row.contains('\u{e0b6}'), "capsule caps: {tab_row}");
    assert!(
        !tab_row.contains("build"),
        "inactive tabs are dots: {tab_row}"
    );
    let markers = &state.hits.tabs;
    assert_eq!(
        markers
            .iter()
            .map(|(_, id)| id.as_str())
            .collect::<Vec<_>>(),
        ["tab_1", "tab_2", "tab_3"]
    );
    assert_eq!(markers[1].0.width, 1, "an inactive dot is one cell");
    assert!(
        state.hits.new_tab.is_empty(),
        "the island has no new-tab button"
    );
}

#[test]
fn the_active_tab_shows_its_custom_name() {
    let (_, tab_row) = composed(&Config::default(), three_tabs(2));
    assert!(tab_row.contains("⬤ build"), "active title: {tab_row}");

    let mut config = Config::default();
    config.ui.island.active_title = false;
    let (_, tab_row) = composed(&config, three_tabs(2));
    assert!(!tab_row.contains("build"), "titles off: {tab_row}");
}

#[test]
fn clicking_a_marker_focuses_its_tab() {
    let (mut state, _) = composed(&Config::default(), three_tabs(1));
    let third = state.hits.tabs[2].0;

    let down = mouse(&mut state, MouseEventKind::Down(MouseButton::Left), third);
    assert!(down.actions.is_empty(), "focus waits for release");
    let up = mouse(&mut state, MouseEventKind::Up(MouseButton::Left), third);
    assert!(matches!(
        &up.actions[..],
        [ClientShellAction::Endpoint { request, .. }]
            if matches!(&request.method, crate::api::schema::Method::TabFocus(target) if target.tab_id == "tab_3")
    ));
}

#[test]
fn labels_and_numbers_display_modes_render_every_tab() {
    let mut config = Config::default();
    config.ui.island.display = crate::config::IslandDisplayConfig::Labels;
    let (_, tab_row) = composed(&config, three_tabs(1));
    assert!(tab_row.contains("build"), "labels: {tab_row}");

    config.ui.island.display = crate::config::IslandDisplayConfig::Numbers;
    let (_, tab_row) = composed(&config, three_tabs(1));
    assert!(
        tab_row.contains('3') && !tab_row.contains("build"),
        "numbers: {tab_row}"
    );
}

#[test]
fn classic_restores_the_labeled_strip() {
    let (state, tab_row) = composed(&classic_tab_bar_config(), three_tabs(1));
    assert!(tab_row.contains("build"), "classic labels: {tab_row}");
    assert!(!tab_row.contains('\u{e0b6}'), "no capsule: {tab_row}");
    assert!(
        !state.hits.new_tab.is_empty(),
        "classic keeps the new-tab button"
    );
}

#[test]
fn tab_bar_style_reloads_live() {
    let mut config = Config::default();
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
    config.ui.tab_bar_style = crate::config::TabBarStyleConfig::Classic;
    config.ui.island.position = crate::config::IslandPositionConfig::Left;
    state.config.apply_live_config(&config, &[], &[]);
    assert_eq!(
        state.config.tab_bar_style,
        crate::config::TabBarStyleConfig::Classic
    );
    assert_eq!(
        state.config.island.position,
        crate::config::IslandPositionConfig::Left
    );
}
