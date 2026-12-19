//! Keyboard navigation of the agent cards (fork: `keys.focus_agents`).
//!
//! Selectability, dedup order, panel layout and the formatters all come from
//! `herdr_agent_watcher::sidebar`, so herdr and the watcher can never disagree
//! about what a trace row is. What lives here is only the client's interaction
//! state; the server never hears about it.
//!
//! `ClientShellMode::Agents` has three zones, innermost first: reading an open
//! trace, walking the selected card's traces, and moving a cursor between
//! cards. The cursor deliberately does not move pane focus — focusing a pane
//! can switch workspace and tab, so driving it from `j`/`k` would throw the
//! main view around on every keystroke. Enter commits.

use herdr_agent_watcher::daemon::store::PaneTelemetry;
use herdr_agent_watcher::sidebar::dialog::{self, Panel, Row};
use herdr_agent_watcher::sidebar::format;
use herdr_agent_watcher::sidebar::view::{call_id, newest_selectable_id, selectable_call};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Clear, Paragraph, Widget},
};
use serde_json::Value;

use super::*;

/// Navigation state for the agent cards. Pane ids are the snapshot's public
/// ids; trace ids are the watcher's `toolUseId`, which is only unique within
/// a pane, so the two are always held together.
#[derive(Default)]
pub(super) struct ClientAgentNav {
    /// Card the keyboard cursor sits on while the mode is active. That card
    /// expands instead of the focused pane's.
    pub(super) card_cursor: Option<String>,
    /// Selected trace row as `(anchor pane, toolUseId)`. A click can set this
    /// outside the mode, on the focused pane's expanded card.
    pub(super) trace_focus: Option<(String, String)>,
    /// Open trace detail. A snapshot taken at open, so a call falling off the
    /// ring never rewrites text under a reading user.
    pub(super) trace_panel: Option<Panel>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    Card,
    Trace,
    Reading,
}

impl ClientShellState {
    fn agent_cards_visible(&self) -> bool {
        self.hits.agent_cards && !self.hits.agent_body.is_empty()
    }

    fn agent_card_pane_ids(&self) -> Vec<String> {
        let Some(snapshot) = self.snapshot.as_deref() else {
            return Vec::new();
        };
        super::agent_sidebar::card_agents(snapshot, &self.config)
            .0
            .into_iter()
            .map(|agent| agent.pane_id.clone())
            .collect()
    }

    fn focused_agent_card(&self) -> Option<String> {
        let ids = self.agent_card_pane_ids();
        self.snapshot
            .as_deref()?
            .agents
            .iter()
            .find(|agent| agent.focused && ids.contains(&agent.pane_id))
            .map(|agent| agent.pane_id.clone())
    }

    fn agent_trace_telemetry(&self, pane_id: &str) -> Option<PaneTelemetry> {
        let agent = self
            .snapshot
            .as_deref()?
            .agents
            .iter()
            .find(|agent| agent.pane_id == pane_id)?;
        serde_json::from_value(agent.telemetry.clone()?).ok()
    }

    /// Selectable ids newest-first, under the same newest-shadows-older dedup
    /// the card renders with, so index arithmetic here matches the rows on
    /// screen.
    fn trace_selectable_ids(&self, pane_id: &str) -> Vec<String> {
        let Some(telemetry) = self.agent_trace_telemetry(pane_id) else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        telemetry
            .tool_calls
            .iter()
            .rev()
            .filter_map(|call| {
                let id = call_id(call)?;
                if !seen.insert(id.to_string()) {
                    return None;
                }
                selectable_call(call).then(|| id.to_string())
            })
            .collect()
    }

    /// The card traces navigate: the keyboard cursor while the mode is up,
    /// otherwise the focused pane's card, which is the only expanded one.
    pub(super) fn trace_anchor_pane(&self) -> Option<String> {
        self.agent_nav
            .card_cursor
            .clone()
            .or_else(|| self.focused_agent_card())
    }

    /// Enters the card zone, starting on the focused pane's card so the mode
    /// starts where the eye is. Refused when no card is on screen: a mode with
    /// nothing to show would still capture every key.
    pub(super) fn enter_agents_mode(&mut self) -> bool {
        self.exit_agents_mode();
        if !self.agent_cards_visible() {
            return false;
        }
        let ids = self.agent_card_pane_ids();
        let Some(first) = ids.first().cloned() else {
            return false;
        };
        let start = self.focused_agent_card().unwrap_or(first);
        self.agent_nav.card_cursor = Some(start);
        self.mode = ClientShellMode::Agents;
        true
    }

    pub(super) fn exit_agents_mode(&mut self) {
        self.agent_nav = ClientAgentNav::default();
        if self.mode == ClientShellMode::Agents {
            self.mode = self.copy_or_terminal_mode();
        }
    }

    fn move_card_cursor(&mut self, delta: isize) {
        let ids = self.agent_card_pane_ids();
        if ids.is_empty() {
            return;
        }
        let current = self
            .agent_nav
            .card_cursor
            .as_ref()
            .and_then(|cursor| ids.iter().position(|id| id == cursor))
            .unwrap_or(0);
        // Clamped, no wrap — same as the trace zone and the card list.
        let next = current
            .saturating_add_signed(delta)
            .min(ids.len().saturating_sub(1));
        self.agent_nav.card_cursor = Some(ids[next].clone());
    }

    /// Enter on a card commits: the only path in the mode that moves pane
    /// focus, and it leaves the mode so keys go back to the agent.
    fn commit_card_cursor(&mut self, outcome: &mut ClientShellInput) {
        let Some(pane_id) = self.agent_nav.card_cursor.clone() else {
            return;
        };
        self.exit_agents_mode();
        self.push_endpoint_method(
            crate::api::schema::Method::PaneFocus(crate::api::schema::PaneTarget { pane_id }),
            outcome,
        );
    }

    /// `l` descends into the cursor card's ring, landing on the newest
    /// selectable row — resolved against the canonical ring, not the rendered
    /// window, which may not contain it.
    fn descend_to_traces(&mut self) {
        let Some(pane) = self.agent_nav.card_cursor.clone() else {
            return;
        };
        let Some(id) = self
            .agent_trace_telemetry(&pane)
            .and_then(|telemetry| newest_selectable_id(&telemetry.tool_calls))
        else {
            return;
        };
        self.agent_nav.trace_focus = Some((pane, id));
    }

    fn move_trace_selection(&mut self, delta: isize) {
        let Some((pane, current)) = self.agent_nav.trace_focus.clone() else {
            return;
        };
        let ids = self.trace_selectable_ids(&pane);
        let Some(index) = ids.iter().position(|id| *id == current) else {
            return;
        };
        let next = index
            .saturating_add_signed(delta)
            .min(ids.len().saturating_sub(1));
        if let Some(id) = ids.get(next) {
            self.agent_nav.trace_focus = Some((pane, id.clone()));
        }
    }

    fn open_trace_detail(&mut self) -> bool {
        let Some((pane, id)) = self.agent_nav.trace_focus.clone() else {
            return false;
        };
        // Same refusal the other panels make: a panel too small to read would
        // still capture every key.
        if !trace_panel_fits(self.hits.trace_panel_area) {
            return false;
        }
        let Some(call) = self.agent_trace_telemetry(&pane).and_then(|telemetry| {
            telemetry
                .tool_calls
                .iter()
                .rev()
                .find(|call| call_id(call) == Some(id.as_str()))
                .cloned()
        }) else {
            return false;
        };
        self.agent_nav.trace_panel = Some(trace_panel(&call, now_unix_ms()));
        self.agent_nav.card_cursor = Some(pane);
        self.mode = ClientShellMode::Agents;
        true
    }

    fn scroll_trace_detail(&mut self, delta: isize) {
        let width = trace_panel_width(self.hits.trace_panel_area);
        let Some(panel) = self.agent_nav.trace_panel.as_mut() else {
            return;
        };
        // Bounded by the *rendered* line count at the drawn width: bounding by
        // logical rows would strand the tail of a wrapped args preview.
        let rendered = dialog::line_count(panel, width);
        panel.offset = panel
            .offset
            .saturating_add_signed(delta)
            .min(rendered.saturating_sub(1));
    }

    /// Drops navigation state that no longer names something on screen. Runs
    /// before each frame, against the snapshot the frame will draw.
    pub(super) fn reconcile_agent_nav(&mut self) {
        let nav = &self.agent_nav;
        if nav.card_cursor.is_none() && nav.trace_focus.is_none() && nav.trace_panel.is_none() {
            if self.mode == ClientShellMode::Agents {
                self.mode = self.copy_or_terminal_mode();
            }
            return;
        }
        // Mouse-only trace selection has no cursor or panel and stays valid
        // outside the mode.
        if (self.mode != ClientShellMode::Agents
            && (nav.card_cursor.is_some() || nav.trace_panel.is_some()))
            || self.sidebar_collapsed
            || self.config.agents_view != crate::config::AgentsViewConfig::Cards
        {
            self.exit_agents_mode();
            return;
        }
        // A cursor whose card left the list (pane closed, hidden as idle)
        // takes the mode with it rather than silently retargeting.
        if let Some(cursor) = &self.agent_nav.card_cursor {
            if !self.agent_card_pane_ids().contains(cursor) {
                self.exit_agents_mode();
                return;
            }
        }
        let Some((pane, id)) = self.agent_nav.trace_focus.clone() else {
            return;
        };
        if self.trace_anchor_pane().as_deref() != Some(pane.as_str()) {
            self.exit_agents_mode();
            return;
        }
        let ids = self.trace_selectable_ids(&pane);
        if ids.contains(&id) {
            return;
        }
        // The id was evicted: snap to the newest surviving row, or fall back
        // to the card zone when the ring emptied.
        self.agent_nav.trace_focus = ids.first().map(|newest| (pane, newest.clone()));
    }

    pub(super) fn route_agents_key(
        &mut self,
        key: &crate::input::TerminalKey,
        outcome: &mut ClientShellInput,
    ) {
        outcome.repaint = true;
        if self.config.keybinds.matches_prefix(key) {
            self.exit_agents_mode();
            self.mode = ClientShellMode::Prefix;
            return;
        }
        // `h` always goes up exactly one level; `esc`/`q` leave the mode
        // outright, except while reading, where the panel is what closes.
        let zone = if self.agent_nav.trace_panel.is_some() {
            Zone::Reading
        } else if self.agent_nav.trace_focus.is_some() {
            Zone::Trace
        } else {
            Zone::Card
        };
        match (zone, key.code) {
            (Zone::Reading, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h')) => {
                // Closing keeps the zone and the selection, so close-and-reopen
                // lands where you left.
                self.agent_nav.trace_panel = None;
            }
            (Zone::Reading, KeyCode::Char('j') | KeyCode::Down) => self.scroll_trace_detail(1),
            (Zone::Reading, KeyCode::Char('k') | KeyCode::Up) => self.scroll_trace_detail(-1),

            (Zone::Trace, KeyCode::Char('h') | KeyCode::Left) => {
                self.agent_nav.trace_focus = None;
            }
            (Zone::Trace, KeyCode::Esc | KeyCode::Char('q')) => self.exit_agents_mode(),
            (Zone::Trace, KeyCode::Char('j') | KeyCode::Down) => self.move_trace_selection(1),
            (Zone::Trace, KeyCode::Char('k') | KeyCode::Up) => self.move_trace_selection(-1),
            (Zone::Trace, KeyCode::Char('o') | KeyCode::Enter) => {
                self.open_trace_detail();
            }

            (Zone::Card, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('h')) => {
                self.exit_agents_mode();
            }
            (Zone::Card, KeyCode::Char('j') | KeyCode::Down) => self.move_card_cursor(1),
            (Zone::Card, KeyCode::Char('k') | KeyCode::Up) => self.move_card_cursor(-1),
            (Zone::Card, KeyCode::Char('l') | KeyCode::Right) => self.descend_to_traces(),
            (Zone::Card, KeyCode::Enter) => self.commit_card_cursor(outcome),
            _ => outcome.repaint = false,
        }
    }

    /// While a trace is open the panel owns the mouse: the wheel scrolls it and
    /// nothing underneath can be clicked through it.
    pub(super) fn handle_trace_panel_mouse(
        &mut self,
        mouse: crossterm::event::MouseEvent,
        outcome: &mut ClientShellInput,
    ) -> bool {
        use crossterm::event::MouseEventKind;
        if self.agent_nav.trace_panel.is_none() {
            return false;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll_trace_detail(-1),
            MouseEventKind::ScrollDown => self.scroll_trace_detail(1),
            _ => return true,
        }
        outcome.repaint = true;
        true
    }

    /// A click on a trace row selects it; a click on the already selected row
    /// opens it. Resolved before the card hit, because a trace row sits inside
    /// its card's rect and the more specific target has to win.
    pub(super) fn handle_trace_click(
        &mut self,
        point: (u16, u16),
        outcome: &mut ClientShellInput,
    ) -> bool {
        let Some((_, pane, id)) = self
            .hits
            .agent_traces
            .iter()
            .find(|(rect, _, _)| super::contains(*rect, point))
            .cloned()
        else {
            return false;
        };
        let already = self
            .agent_nav
            .trace_focus
            .as_ref()
            .is_some_and(|(focus_pane, focus_id)| *focus_pane == pane && *focus_id == id);
        if already {
            self.open_trace_detail();
        } else {
            self.agent_nav.trace_focus = Some((pane, id));
        }
        outcome.repaint = true;
        true
    }
}

/// The panel's drawn width. Shared with the scroll bound: the watcher's
/// `line_count` wraps at this width, and feeding it the unclamped area width
/// would undercount wrapped lines and strand the tail of a long args preview.
pub(super) fn trace_panel_width(area: Rect) -> u16 {
    area.width.saturating_sub(4).min(60)
}

/// The watcher owns four border/footer rows; leave at least one body row
/// inside the panel and one margin row above and below it.
pub(super) fn trace_panel_fits(area: Rect) -> bool {
    trace_panel_width(area) >= 5 && area.height >= 7
}

/// Draws the open trace centred over `area`, returning the rect it covers.
pub(super) fn render_trace_detail(
    buffer: &mut Buffer,
    area: Rect,
    panel: &Panel,
    palette: &crate::app::state::Palette,
) -> Option<Rect> {
    if !trace_panel_fits(area) {
        return None;
    }
    let width = trace_panel_width(area);
    let height = dialog::line_count(panel, width)
        .saturating_add(4)
        .min(area.height.saturating_sub(2) as usize) as u16;
    let rect = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    Clear.render(rect, buffer);
    for (offset, line) in dialog::render(panel, rect.width, rect.height)
        .into_iter()
        .enumerate()
        .take(rect.height as usize)
    {
        let spans = line.into_iter().map(|span| {
            Span::styled(
                span.text,
                crate::agent_cards::view::palette_style(span.style, palette),
            )
        });
        Paragraph::new(Line::from_iter(spans))
            .style(Style::default().bg(palette.panel_bg))
            .render(
                Rect::new(rect.x, rect.y + offset as u16, rect.width, 1),
                buffer,
            );
    }
    Some(rect)
}

fn now_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

/// Mirrors the watcher's own `trace_snapshot`, which is private to its shell.
/// Every field convention it relies on — `timestamp` being an ISO-8601 string,
/// the `?`/`—` fallbacks, the settled-only status — comes from the shared
/// formatters rather than a second parser.
fn trace_panel(call: &Value, now_unix_ms: u64) -> Panel {
    let tool = format::sanitise(call.get("tool").and_then(Value::as_str).unwrap_or("?"));
    let tool = if tool.is_empty() { "?" } else { &tool };

    let failed = call.get("status").and_then(Value::as_str) == Some("failed");
    let mut status = if failed {
        "✕ failed".to_string()
    } else {
        "✓ done".to_string()
    };
    if let Some(duration) = call.get("durationMs").and_then(Value::as_u64) {
        status.push_str(&format!(" · {}", format::duration_ms(duration)));
    }

    let when = call
        .get("timestamp")
        .and_then(Value::as_str)
        .and_then(|stamp| {
            format::parse_iso8601_ms(stamp).map(|then| {
                format!(
                    "{} · {}",
                    format::sanitise(stamp),
                    format::age(then, now_unix_ms)
                )
            })
        })
        .unwrap_or_else(|| "—".into());

    let mut rows = vec![
        Row::Entry {
            label: "status".into(),
            value: status,
            enabled: false,
        },
        Row::Entry {
            label: "when".into(),
            value: when,
            enabled: false,
        },
        Row::Rule,
    ];

    let args = call.get("args").and_then(Value::as_str).unwrap_or("");
    if args.is_empty() {
        rows.push(Row::Text("(no arguments retained)".into()));
    } else if let Ok(value) = serde_json::from_str::<Value>(args) {
        let pretty =
            serde_json::to_string_pretty(&value).unwrap_or_else(|_| format::sanitise(args));
        rows.extend(pretty.split('\n').map(|line| Row::Text(line.into())));
    } else {
        rows.push(Row::Text(format::sanitise(args)));
    }

    Panel {
        title: format!("Trace — {tool}"),
        rows,
        footer: "j/k scroll · esc close".into(),
        cursor: None,
        offset: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_756_000_000_000;

    fn rows_text(panel: &Panel) -> Vec<String> {
        panel
            .rows
            .iter()
            .map(|row| match row {
                Row::Entry { label, value, .. } => format!("{label}: {value}"),
                Row::Note(text) | Row::Warn(text) | Row::Text(text) => text.clone(),
                Row::Rule => "---".into(),
            })
            .collect()
    }

    #[test]
    fn status_line_carries_the_watcher_duration_format() {
        let panel = trace_panel(
            &serde_json::json!({
                "tool": "Bash", "status": "done", "durationMs": 1400, "args": ""
            }),
            NOW,
        );

        assert_eq!(panel.title, "Trace — Bash");
        assert_eq!(rows_text(&panel)[0], "status: ✓ done · 1.4s");
        assert_eq!(panel.cursor, None, "the panel scrolls, it does not select");
    }

    #[test]
    fn failed_calls_and_missing_metadata_use_the_documented_fallbacks() {
        let panel = trace_panel(
            &serde_json::json!({"tool": "", "status": "failed", "args": ""}),
            NOW,
        );
        let rows = rows_text(&panel);

        assert_eq!(panel.title, "Trace — ?", "an empty tool renders ?");
        assert_eq!(rows[0], "status: ✕ failed", "no duration segment, no ·");
        assert_eq!(rows[1], "when: —", "a missing timestamp renders an em dash");
        assert_eq!(
            rows[3], "(no arguments retained)",
            "the panel is never blank"
        );
    }

    #[test]
    fn json_args_pretty_print_and_plain_args_stay_verbatim() {
        let pretty = trace_panel(
            &serde_json::json!({
                "tool": "Edit", "status": "done", "args": r#"{"path":"a.rs"}"#
            }),
            NOW,
        );
        assert!(rows_text(&pretty)
            .iter()
            .any(|row| row.contains("\"path\"")));
        assert!(pretty.rows.len() > 4, "one row per pretty-printed line");

        let verbatim = trace_panel(
            &serde_json::json!({
                "tool": "Bash", "status": "done", "args": "cargo test --all"
            }),
            NOW,
        );
        assert_eq!(rows_text(&verbatim)[3], "cargo test --all");
    }

    #[test]
    fn timestamp_is_parsed_as_iso8601_and_frozen_into_the_row() {
        let panel = trace_panel(
            &serde_json::json!({
                "tool": "Read", "status": "done", "args": "",
                "timestamp": "2026-09-01T10:00:00.000Z"
            }),
            NOW,
        );

        let when = &rows_text(&panel)[1];
        assert!(
            when.starts_with("when: 2026-09-01T10:00:00.000Z · "),
            "reading the ISO string as epoch millis would render an em dash: {when}"
        );
    }

    #[test]
    fn trace_detail_renders_short_body_and_refuses_cramped_areas() {
        let panel = || Panel {
            title: "Trace — Bash".into(),
            rows: vec![
                Row::Entry {
                    label: "status".into(),
                    value: "done".into(),
                    enabled: false,
                },
                Row::Rule,
                Row::Text("echo readable".into()),
            ],
            footer: "esc close".into(),
            cursor: None,
            offset: 0,
        };
        let palette = crate::app::state::Palette::catppuccin();
        for (height, drawn) in [(20, true), (7, true), (6, false)] {
            let area = Rect::new(0, 0, 80, height);
            let mut buffer = Buffer::empty(area);
            let rect = render_trace_detail(&mut buffer, area, &panel(), &palette);
            assert_eq!(rect.is_some(), drawn, "height {height}");
            let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            assert_eq!(text.contains("Trace"), drawn, "height {height}: {text}");
        }
    }
}
