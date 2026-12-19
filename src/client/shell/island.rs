//! The tab island (fork: `ui.tab_bar_style = "island"`, the default).
//!
//! One marker per tab of the focused workspace inside a capsule: the active
//! tab as an elongated pill, the rest as dots, numbers or labels. Marker
//! colours are positional (before or after the active tab), never agent
//! state. Wide workspaces page in stable blocks with a `‹n/m›` indicator.
//! Design: `docs/vimeflow/specs/2026-08-30-dynamic-island-tab-bar-design.md`.
//!
//! Layout is a pure function of the tab names, the active index and
//! `[ui.island]`, so it can be tested as a table of inputs.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::{Paragraph, Widget},
};
use unicode_width::UnicodeWidthStr;

use crate::config::{IslandCapsConfig, IslandConfig, IslandDisplayConfig, IslandPositionConfig};

use super::*;

const LEFT_CAP: &str = "\u{e0b6}";
const RIGHT_CAP: &str = "\u{e0b4}";
const ROUND_DOT: &str = "⬤";
const CAPSULE_PADDING_BUDGET: usize = 1;
const MARKER_GAP: usize = 1;
const MAX_PAGE_SIZE: usize = 10;
const ACTIVE_TITLE_MAX_WIDTH: usize = 10;
const LABEL_MAX_WIDTH: usize = 16;

/// What the island draws: each tab's custom name (`None` when unnamed), in
/// order, and which one is active.
pub(super) struct IslandInput<'a> {
    pub(super) names: Vec<Option<&'a str>>,
    pub(super) active_tab: usize,
    pub(super) config: &'a IslandConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PagePlan {
    start: usize,
    page_size: usize,
    total_pages: usize,
    indicator_width: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MarkerLayout {
    tab_idx: usize,
    rect: Rect,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IslandLayout {
    display: IslandDisplayConfig,
    active_title_budget: usize,
    capsule: Rect,
    indicator: Option<(Rect, String)>,
    markers: Vec<MarkerLayout>,
}

fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

fn display_width_u16(text: &str) -> u16 {
    u16::try_from(display_width(text)).unwrap_or(u16::MAX)
}

fn digits(value: usize) -> usize {
    value.max(1).ilog10() as usize + 1
}

fn caps_width(caps: IslandCapsConfig) -> usize {
    match caps {
        IslandCapsConfig::Round => 2,
        IslandCapsConfig::Square => 0,
    }
}

fn capsule_padding(caps: IslandCapsConfig, adjacent_marker_cap: bool) -> usize {
    match (caps, adjacent_marker_cap) {
        (IslandCapsConfig::Round, true) => 0,
        _ => 1,
    }
}

/// Widest a marker can be on this island, whichever tab is active, so the
/// page plan never changes as the active tab moves within a page.
fn marker_budget(
    display: IslandDisplayConfig,
    tab_count: usize,
    caps: IslandCapsConfig,
    active_title: bool,
) -> usize {
    let active_width = (match display {
        IslandDisplayConfig::Dots | IslandDisplayConfig::Numbers if active_title => {
            ACTIVE_TITLE_MAX_WIDTH
        }
        IslandDisplayConfig::Dots => 3,
        IslandDisplayConfig::Numbers => digits(tab_count) + 2,
        IslandDisplayConfig::Labels => LABEL_MAX_WIDTH,
    }) + caps_width(caps);
    let inactive_width = match (display, caps) {
        (IslandDisplayConfig::Dots, _) => 1,
        (IslandDisplayConfig::Numbers, IslandCapsConfig::Round) => digits(tab_count) + 2,
        (IslandDisplayConfig::Numbers, IslandCapsConfig::Square) => digits(tab_count),
        (IslandDisplayConfig::Labels, caps) => LABEL_MAX_WIDTH + caps_width(caps),
    };
    active_width.max(inactive_width)
}

fn markers_width(count: usize, marker_width: usize) -> usize {
    count
        .saturating_mul(marker_width)
        .saturating_add(count.saturating_sub(1).saturating_mul(MARKER_GAP))
}

fn page_plan(
    tab_count: usize,
    active_tab: usize,
    area_width: usize,
    display: IslandDisplayConfig,
    caps: IslandCapsConfig,
    active_title: bool,
) -> PagePlan {
    let marker_width = marker_budget(display, tab_count, caps, active_title);
    let fixed_width = 2 * CAPSULE_PADDING_BUDGET + caps_width(caps);
    if tab_count <= MAX_PAGE_SIZE
        && fixed_width.saturating_add(markers_width(tab_count, marker_width)) <= area_width
    {
        return PagePlan {
            start: 0,
            page_size: tab_count.max(1),
            total_pages: 1,
            indicator_width: 0,
        };
    }

    let indicator_width = 2 * digits(tab_count) + 3;
    let available = area_width.saturating_sub(fixed_width + indicator_width);
    let markers_that_fit = if available < marker_width {
        0
    } else {
        (available + MARKER_GAP) / (marker_width + MARKER_GAP)
    };
    let page_size = markers_that_fit
        .clamp(1, MAX_PAGE_SIZE)
        .min(tab_count.max(1));
    let active_tab = active_tab.min(tab_count.saturating_sub(1));
    let start = active_tab / page_size * page_size;

    PagePlan {
        start,
        page_size,
        total_pages: tab_count.div_ceil(page_size).max(1),
        indicator_width,
    }
}

/// Strip control characters (newlines, tabs, CR, …) from a tab name and
/// reject anything that renders as nothing visible — zero rendered width or
/// whitespace only — so hostile API labels can never produce an invisible or
/// line-broken marker; the caller falls back to the index/untitled form on
/// None. Guards the class, not individual characters.
fn sanitized_label(name: &str) -> Option<String> {
    let cleaned: String = name.chars().filter(|c| !c.is_control()).collect();
    (display_width(&cleaned) > 0 && !cleaned.trim().is_empty()).then_some(cleaned)
}

fn marker_text_for_active(
    names: &[Option<&str>],
    tab_idx: usize,
    active_tab: usize,
    display: IslandDisplayConfig,
    caps: IslandCapsConfig,
    active_title_budget: usize,
) -> String {
    let active = tab_idx == active_tab;
    if !active && caps == IslandCapsConfig::Round && display == IslandDisplayConfig::Dots {
        return ROUND_DOT.to_string();
    }
    let custom_name = names
        .get(tab_idx)
        .copied()
        .flatten()
        .and_then(sanitized_label);
    // A real name supersedes the numbers-mode index entirely — the index is
    // only the default text an unnamed tab falls back to — while the dots
    // circle stays as the mode's shape mark beside the title.
    let titled = |mark: Option<&str>, untitled: String| {
        if active_title_budget == 0 {
            return untitled;
        }
        let Some(title) = custom_name.as_deref() else {
            return untitled;
        };
        let fixed_width = mark.map_or(0, |mark| display_width(mark) + 1) + 2;
        let untitled_width = display_width(&untitled);
        if fixed_width >= active_title_budget || untitled_width > active_title_budget {
            return untitled;
        }
        let title = crate::ui::truncate_end(title, active_title_budget - fixed_width);
        let padding = untitled_width.saturating_sub(fixed_width + display_width(&title));
        match mark {
            Some(mark) => format!(" {mark} {title}{} ", " ".repeat(padding)),
            None => format!(" {title}{} ", " ".repeat(padding)),
        }
    };
    match display {
        IslandDisplayConfig::Dots => {
            if active {
                titled(Some(ROUND_DOT), "   ".to_string())
            } else {
                "●".to_string()
            }
        }
        IslandDisplayConfig::Numbers => {
            let number = (tab_idx + 1).to_string();
            if active {
                titled(None, format!(" {number} "))
            } else if caps == IslandCapsConfig::Round {
                format!("{LEFT_CAP}{number}{RIGHT_CAP}")
            } else {
                number
            }
        }
        IslandDisplayConfig::Labels => {
            let name = custom_name.unwrap_or_else(|| (tab_idx + 1).to_string());
            if !active {
                let label = crate::ui::truncate_end(&name, LABEL_MAX_WIDTH - 2);
                return if caps == IslandCapsConfig::Round {
                    format!("{LEFT_CAP}{label}{RIGHT_CAP}")
                } else {
                    label
                };
            }
            let width = (display_width(&name) + 2).clamp(3, LABEL_MAX_WIDTH);
            let label = crate::ui::truncate_end(&name, width - 2);
            let padding = width - 2 - display_width(&label);
            format!(" {label}{} ", " ".repeat(padding))
        }
    }
}

fn layout_for_display(
    input: &IslandInput<'_>,
    area: Rect,
    display: IslandDisplayConfig,
    active_title: bool,
) -> Option<IslandLayout> {
    if area.width == 0 || area.height == 0 || input.names.is_empty() {
        return None;
    }
    let names = input.names.as_slice();
    let caps = input.config.caps;
    let active_tab = input.active_tab.min(names.len() - 1);
    let page = page_plan(
        names.len(),
        active_tab,
        usize::from(area.width),
        display,
        caps,
        active_title,
    );
    let page_end = (page.start + page.page_size).min(names.len());
    let candidate_layout = |candidate_active, active_title_budget| {
        let marker_texts = (page.start..page_end)
            .map(|tab_idx| {
                (
                    tab_idx,
                    marker_text_for_active(
                        names,
                        tab_idx,
                        candidate_active,
                        display,
                        caps,
                        active_title_budget,
                    ),
                )
            })
            .collect::<Vec<_>>();
        let marker_width = marker_texts
            .iter()
            .map(|(_, text)| display_width(text))
            .sum::<usize>()
            + marker_texts.len().saturating_sub(1) * MARKER_GAP
            + caps_width(caps);
        let has_cap = |tab_idx: usize| {
            tab_idx == candidate_active
                || (caps == IslandCapsConfig::Round
                    && matches!(
                        display,
                        IslandDisplayConfig::Numbers | IslandDisplayConfig::Labels
                    ))
        };
        let first_marker_has_cap = marker_texts.first().is_some_and(|(idx, _)| has_cap(*idx));
        let last_marker_has_cap = marker_texts.last().is_some_and(|(idx, _)| has_cap(*idx));
        let left_padding = capsule_padding(caps, page.indicator_width == 0 && first_marker_has_cap);
        let right_padding = capsule_padding(caps, last_marker_has_cap);
        let capsule_width =
            caps_width(caps) + left_padding + right_padding + page.indicator_width + marker_width;
        (marker_texts, left_padding, capsule_width)
    };
    let maximum_title_budget = if active_title
        && matches!(
            display,
            IslandDisplayConfig::Dots | IslandDisplayConfig::Numbers
        ) {
        ACTIVE_TITLE_MAX_WIDTH
    } else {
        0
    };
    let minimum_title_budget = match display {
        IslandDisplayConfig::Dots => 5,
        IslandDisplayConfig::Numbers => 3,
        IslandDisplayConfig::Labels => 1,
    };
    // Walk the title budget down until the widest candidate on this page fits,
    // so the capsule keeps one width whichever of its tabs is active.
    let (active_title_budget, (marker_texts, left_padding, content_width), base_capsule_width) =
        (minimum_title_budget..=maximum_title_budget)
            .rev()
            .chain(std::iter::once(0))
            .find_map(|active_title_budget| {
                let current = candidate_layout(active_tab, active_title_budget);
                let base_capsule_width = (page.start..page_end)
                    .filter(|candidate_active| *candidate_active != active_tab)
                    .map(|candidate_active| {
                        candidate_layout(candidate_active, active_title_budget).2
                    })
                    .fold(current.2, usize::max);
                (base_capsule_width <= usize::from(area.width)).then_some((
                    active_title_budget,
                    current,
                    base_capsule_width,
                ))
            })?;

    let content_offset = (base_capsule_width - content_width) / 2;
    let capsule_width = base_capsule_width as u16;
    let capsule_x = match input.config.position {
        IslandPositionConfig::Center => area.x + area.width.saturating_sub(capsule_width) / 2,
        IslandPositionConfig::Left => area.x,
    };
    let capsule = Rect::new(capsule_x, area.y, capsule_width, 1);
    let round_caps = caps == IslandCapsConfig::Round;
    let mut x = capsule.x + content_offset as u16 + left_padding as u16 + u16::from(round_caps);
    let indicator = (page.indicator_width > 0).then(|| {
        let rect = Rect::new(x, area.y, page.indicator_width as u16, 1);
        let current_page = page.start / page.page_size + 1;
        x += rect.width;
        (rect, format!("‹{current_page}/{}›", page.total_pages))
    });

    let mut markers = Vec::with_capacity(marker_texts.len());
    for (offset, (tab_idx, text)) in marker_texts.into_iter().enumerate() {
        if offset > 0 {
            x += MARKER_GAP as u16;
        }
        let active = tab_idx == active_tab;
        if active && round_caps {
            x += 1;
        }
        let rect = Rect::new(x, area.y, display_width_u16(&text), 1);
        x += rect.width;
        if active && round_caps {
            x += 1;
        }
        markers.push(MarkerLayout {
            tab_idx,
            rect,
            text,
        });
    }

    Some(IslandLayout {
        display,
        active_title_budget,
        capsule,
        indicator,
        markers,
    })
}

/// The configured display, or untitled dots when labels cannot fit: a long
/// label must never leave the active tab without a clickable marker.
fn layout(input: &IslandInput<'_>, area: Rect) -> Option<IslandLayout> {
    layout_for_display(input, area, input.config.display, input.config.active_title).or_else(|| {
        match input.config.display {
            IslandDisplayConfig::Labels => {
                layout_for_display(input, area, IslandDisplayConfig::Dots, false)
            }
            _ => None,
        }
    })
}

fn positional_fg(palette: &Palette, tab_idx: usize, active_tab: usize) -> Color {
    if tab_idx < active_tab {
        palette.overlay1
    } else {
        palette.overlay0
    }
}

fn panel_contrast_fg(palette: &Palette) -> Color {
    match palette.panel_bg {
        Color::Reset => palette.surface_dim,
        color => color,
    }
}

fn set_cell(buffer: &mut Buffer, x: u16, y: u16, symbol: &str, style: Style) {
    if let Some(cell) = buffer.cell_mut((x, y)) {
        cell.set_symbol(symbol).set_style(style);
    }
}

fn render_muted_stadium(buffer: &mut Buffer, palette: &Palette, rect: Rect, text: &str, fg: Color) {
    Paragraph::new(text)
        .style(Style::default().fg(fg).bg(palette.surface1))
        .render(rect, buffer);
    let cap_style = Style::default().fg(palette.surface1).bg(palette.surface0);
    set_cell(buffer, rect.x, rect.y, LEFT_CAP, cap_style);
    set_cell(buffer, rect.right() - 1, rect.y, RIGHT_CAP, cap_style);
}

fn render_layout(
    buffer: &mut Buffer,
    palette: &Palette,
    caps: IslandCapsConfig,
    layout: &IslandLayout,
    active_tab: usize,
) {
    let round_caps = caps == IslandCapsConfig::Round;
    let capsule_body = if round_caps {
        Rect::new(
            layout.capsule.x + 1,
            layout.capsule.y,
            layout.capsule.width - 2,
            1,
        )
    } else {
        layout.capsule
    };
    for x in capsule_body.x..capsule_body.right() {
        set_cell(
            buffer,
            x,
            capsule_body.y,
            " ",
            Style::default().bg(palette.surface0),
        );
    }
    if round_caps {
        let cap_style = Style::default().fg(palette.surface0).bg(palette.panel_bg);
        set_cell(
            buffer,
            layout.capsule.x,
            layout.capsule.y,
            LEFT_CAP,
            cap_style,
        );
        set_cell(
            buffer,
            layout.capsule.right() - 1,
            layout.capsule.y,
            RIGHT_CAP,
            cap_style,
        );
    }

    if let Some((rect, text)) = &layout.indicator {
        Paragraph::new(text.as_str())
            .style(Style::default().fg(palette.overlay0).bg(palette.surface0))
            .render(*rect, buffer);
    }

    for marker in &layout.markers {
        let active = active_tab == marker.tab_idx;
        let fg = positional_fg(palette, marker.tab_idx, active_tab);
        if !active
            && round_caps
            && matches!(
                layout.display,
                IslandDisplayConfig::Numbers | IslandDisplayConfig::Labels
            )
        {
            render_muted_stadium(buffer, palette, marker.rect, &marker.text, fg);
            continue;
        }
        let style = if active {
            Style::default()
                .fg(panel_contrast_fg(palette))
                .bg(palette.accent)
        } else {
            Style::default().fg(fg).bg(palette.surface0)
        };
        Paragraph::new(marker.text.as_str())
            .style(style)
            .render(marker.rect, buffer);
        if active && round_caps {
            let cap_style = Style::default().fg(palette.accent).bg(palette.surface0);
            set_cell(
                buffer,
                marker.rect.x - 1,
                marker.rect.y,
                LEFT_CAP,
                cap_style,
            );
            set_cell(
                buffer,
                marker.rect.right(),
                marker.rect.y,
                RIGHT_CAP,
                cap_style,
            );
        }
    }
}

/// Draws the island into `area` (the tab row minus its right-side status)
/// and records each marker as a tab hit, so clicks, right-clicks and the
/// rest of the tab input path work on markers unchanged.
pub(super) fn render_island(
    buffer: &mut Buffer,
    area: Rect,
    tabs: &[&ClientShellTab],
    config: &ClientShellConfig,
    hits: &mut ShellHitMap,
) {
    let input = IslandInput {
        names: tabs
            .iter()
            .map(|tab| tab.custom_label.then_some(tab.label.as_str()))
            .collect(),
        active_tab: tabs.iter().position(|tab| tab.focused).unwrap_or(0),
        config: &config.island,
    };
    let Some(layout) = layout(&input, area) else {
        return;
    };
    render_layout(
        buffer,
        &config.palette,
        config.island.caps,
        &layout,
        input.active_tab,
    );
    for marker in &layout.markers {
        if let Some(tab) = tabs.get(marker.tab_idx) {
            hits.tabs.push((marker.rect, tab.tab_id.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Island {
        names: Vec<Option<String>>,
        active_tab: usize,
        config: IslandConfig,
        palette: Palette,
    }

    impl Island {
        fn input(&self) -> IslandInput<'_> {
            IslandInput {
                names: self.names.iter().map(Option::as_deref).collect(),
                active_tab: self.active_tab,
                config: &self.config,
            }
        }

        fn name(&mut self, tab_idx: usize, name: &str) {
            self.names[tab_idx] = Some(name.to_string());
        }
    }

    /// `tab_count` tabs with tab 2 named "work", titles off — the fixture the
    /// cell-exact expectations below were written against.
    fn island(tab_count: usize, active_tab: usize) -> Island {
        let mut names = vec![None; tab_count];
        if tab_count > 1 {
            names[1] = Some("work".to_string());
        }
        Island {
            names,
            active_tab,
            config: IslandConfig {
                active_title: false,
                ..IslandConfig::default()
            },
            palette: Palette::catppuccin(),
        }
    }

    fn layout_of(island: &Island, area: Rect) -> Option<IslandLayout> {
        layout(&island.input(), area)
    }

    fn marker_text(island: &Island, tab_idx: usize, display: IslandDisplayConfig) -> String {
        marker_text_for_active(
            &island.input().names,
            tab_idx,
            island.active_tab,
            display,
            island.config.caps,
            0,
        )
    }

    fn titled_marker_text(island: &Island, tab_idx: usize, display: IslandDisplayConfig) -> String {
        marker_text_for_active(
            &island.input().names,
            tab_idx,
            island.active_tab,
            display,
            IslandCapsConfig::Round,
            ACTIVE_TITLE_MAX_WIDTH,
        )
    }

    fn rendered(island: &Island, area: Rect) -> Buffer {
        let mut buffer = Buffer::empty(Rect::new(0, 0, area.right(), area.bottom()));
        buffer.set_style(area, Style::default().bg(island.palette.panel_bg));
        if let Some(layout) = layout_of(island, area) {
            render_layout(
                &mut buffer,
                &island.palette,
                island.config.caps,
                &layout,
                island.active_tab,
            );
        }
        buffer
    }

    fn rect_text(buffer: &Buffer, rect: Rect) -> String {
        (rect.x..rect.x + rect.width)
            .map(|x| buffer[(x, rect.y)].symbol())
            .collect()
    }

    #[test]
    fn renders_all_display_modes_cell_exact() {
        let area = Rect::new(0, 0, 80, 1);
        for (display, expected) in [
            (
                IslandDisplayConfig::Dots,
                "\u{e0b6} ⬤ \u{e0b6}   \u{e0b4} ⬤ ⬤ \u{e0b4}",
            ),
            (
                IslandDisplayConfig::Numbers,
                "\u{e0b6}\u{e0b6}1\u{e0b4} \u{e0b6} 2 \u{e0b4} \u{e0b6}3\u{e0b4} \u{e0b6}4\u{e0b4}\u{e0b4}",
            ),
            (
                IslandDisplayConfig::Labels,
                "\u{e0b6}\u{e0b6}1\u{e0b4} \u{e0b6} work \u{e0b4} \u{e0b6}3\u{e0b4} \u{e0b6}4\u{e0b4}\u{e0b4}",
            ),
        ] {
            let mut island = island(4, 1);
            island.config.display = display;
            let layout = layout_of(&island, area).expect("island should fit");
            if display == IslandDisplayConfig::Numbers {
                assert_eq!(
                    layout
                        .markers
                        .iter()
                        .map(|marker| marker.rect.width)
                        .collect::<Vec<_>>(),
                    vec![3, 3, 3, 3]
                );
            }
            assert_eq!(rect_text(&rendered(&island, area), layout.capsule), expected);
        }
    }

    #[test]
    fn square_caps_preserve_flat_rendering() {
        let area = Rect::new(0, 0, 40, 1);
        let mut island = island(4, 1);
        let round_width = layout_of(&island, area)
            .expect("round island")
            .capsule
            .width;
        island.config.caps = IslandCapsConfig::Square;
        let layout = layout_of(&island, area).expect("square island");
        let buffer = rendered(&island, area);

        assert_eq!(round_width, layout.capsule.width + 4);
        assert_eq!(rect_text(&buffer, layout.capsule), " ●     ● ● ");
        assert_eq!(rect_text(&buffer, layout.markers[0].rect), "●");
    }

    #[test]
    fn renders_positional_colors_and_inactive_marker_clearance() {
        let island = island(4, 1);
        let palette = &island.palette;
        let area = Rect::new(0, 0, 40, 1);
        let layout = layout_of(&island, area).expect("island should fit");
        let buffer = rendered(&island, area);

        for x in [layout.capsule.x, layout.capsule.right() - 1] {
            let cell = &buffer[(x, area.y)];
            assert_eq!(cell.style().fg, Some(palette.surface0));
            assert_eq!(cell.style().bg, Some(palette.panel_bg));
        }
        assert_eq!(buffer[(layout.capsule.x, area.y)].symbol(), LEFT_CAP);
        assert_eq!(
            buffer[(layout.capsule.right() - 1, area.y)].symbol(),
            RIGHT_CAP
        );
        assert_eq!(layout.markers[0].rect.x, layout.capsule.x + 2);
        assert_eq!(
            layout.markers.last().expect("last marker").rect.right(),
            layout.capsule.right() - 2
        );
        for (marker_idx, fg) in [(0, palette.overlay1), (2, palette.overlay0)] {
            let cell = &buffer[(layout.markers[marker_idx].rect.x, area.y)];
            assert_eq!(cell.symbol(), ROUND_DOT);
            assert_eq!(cell.style().fg, Some(fg));
            assert_eq!(cell.style().bg, Some(palette.surface0));
        }
        for (x, symbol) in [
            (layout.markers[1].rect.x - 1, LEFT_CAP),
            (layout.markers[1].rect.right(), RIGHT_CAP),
        ] {
            let cell = &buffer[(x, area.y)];
            assert_eq!(cell.symbol(), symbol);
            assert_eq!(cell.style().fg, Some(palette.accent));
            assert_eq!(cell.style().bg, Some(palette.surface0));
        }
        for x in layout.markers[1].rect.x..layout.markers[1].rect.right() {
            assert_eq!(buffer[(x, area.y)].symbol(), " ");
            assert_eq!(buffer[(x, area.y)].style().bg, Some(palette.accent));
        }
        assert_eq!(buffer[(area.x, area.y)].style().bg, Some(palette.panel_bg));
    }

    #[test]
    fn renders_inactive_stadium_palette() {
        let mut island = island(3, 1);
        island.name(2, "later");
        let area = Rect::new(0, 0, 80, 1);

        for (display, labels) in [
            (IslandDisplayConfig::Numbers, ["1", "3"]),
            (IslandDisplayConfig::Labels, ["1", "later"]),
        ] {
            island.config.display = display;
            let layout = layout_of(&island, area).expect("stadium island");
            let buffer = rendered(&island, area);
            let palette = &island.palette;

            for ((marker_idx, fg), label) in [(0, palette.overlay1), (2, palette.overlay0)]
                .into_iter()
                .zip(labels)
            {
                let rect = layout.markers[marker_idx].rect;
                assert_eq!(
                    rect_text(&buffer, rect),
                    format!("{LEFT_CAP}{label}{RIGHT_CAP}")
                );
                for x in [rect.x, rect.right() - 1] {
                    let style = buffer[(x, rect.y)].style();
                    assert_eq!(style.fg, Some(palette.surface1));
                    assert_eq!(style.bg, Some(palette.surface0));
                }
                let body = &buffer[(rect.x + 1, rect.y)];
                assert_eq!(body.style().fg, Some(fg));
                assert_eq!(body.style().bg, Some(palette.surface1));
            }
        }
    }

    #[test]
    fn positions_capsule_center_or_left() {
        let area = Rect::new(5, 2, 30, 1);
        let mut island = island(4, 1);
        let centered = layout_of(&island, area).expect("centered island");
        assert_eq!(
            centered.capsule.x,
            area.x + (area.width - centered.capsule.width) / 2
        );

        island.config.position = IslandPositionConfig::Left;
        let left = layout_of(&island, area).expect("left island");
        assert_eq!(left.capsule.x, area.x);
    }

    #[test]
    fn capsule_width_is_stable_for_every_active_tab_on_the_page() {
        let area = Rect::new(0, 0, 200, 1);
        let mut island = island(4, 0);
        island.config.active_title = true;
        for (idx, name) in ["a", "docs", "really really really long label", "test"]
            .into_iter()
            .enumerate()
        {
            island.name(idx, name);
        }

        for display in [
            IslandDisplayConfig::Dots,
            IslandDisplayConfig::Numbers,
            IslandDisplayConfig::Labels,
        ] {
            let capsules = (0..island.names.len())
                .map(|active_tab| {
                    island.active_tab = active_tab;
                    layout_for_display(&island.input(), area, display, true)
                        .expect("candidate layout")
                        .capsule
                })
                .collect::<Vec<_>>();
            assert!(
                capsules.windows(2).all(|pair| pair[0] == pair[1]),
                "capsule moved in {display:?}: {capsules:?}"
            );
        }
    }

    #[test]
    fn narrow_active_titles_walk_down_while_the_untitled_page_fits() {
        for display in [IslandDisplayConfig::Dots, IslandDisplayConfig::Numbers] {
            let mut island = island(4, 0);
            island.name(0, "xxxxxxxxxxxxxxxxxxxxxxxx");
            let mut samples = Vec::new();

            for width in 13..=20 {
                let area = Rect::new(0, 0, width, 1);
                assert!(layout_for_display(&island.input(), area, display, false).is_some());
                let layout = layout_for_display(&island.input(), area, display, true)
                    .expect("titled island should degrade while its untitled page fits");
                assert_eq!(
                    layout
                        .markers
                        .iter()
                        .map(|marker| marker.tab_idx)
                        .collect::<Vec<_>>(),
                    vec![0]
                );
                let marker = layout.markers.first().expect("active marker");
                samples.push((layout.active_title_budget, marker.text.matches('x').count()));
            }

            assert!(samples.windows(2).all(|pair| pair[0].0 <= pair[1].0));
            assert!(samples.windows(2).all(|pair| pair[0].1 <= pair[1].1));
            assert_eq!(
                samples.last().map(|sample| sample.0),
                Some(ACTIVE_TITLE_MAX_WIDTH)
            );
        }
    }

    #[test]
    fn narrow_labels_fallback_matches_untitled_dots() {
        let area = Rect::new(0, 0, 15, 1);
        let mut labels = island(2, 1);
        labels.config.display = IslandDisplayConfig::Labels;
        labels.config.active_title = true;
        let dots = island(2, 1);

        let fallback = layout_of(&labels, area).expect("labels fallback");
        assert_eq!(fallback.display, IslandDisplayConfig::Dots);
        assert_eq!(fallback.active_title_budget, 0);
        assert_eq!(fallback, layout_of(&dots, area).expect("dots layout"));
        assert_eq!(rendered(&labels, area), rendered(&dots, area));
    }

    #[test]
    fn reserved_slack_centers_content_in_both_positions() {
        let area = Rect::new(5, 2, 80, 1);
        let mut island = island(2, 0);
        island.config.caps = IslandCapsConfig::Square;
        island.config.active_title = true;
        island.name(0, "a");
        island.name(1, "really really really long label");

        for position in [IslandPositionConfig::Center, IslandPositionConfig::Left] {
            island.config.position = position;
            let layout = layout_of(&island, area).expect("reserved layout");
            let marker_width = layout
                .markers
                .iter()
                .map(|marker| marker.rect.width)
                .sum::<u16>();
            let content_width = marker_width
                + layout.markers.len().saturating_sub(1) as u16 * MARKER_GAP as u16
                + 2;
            let slack = layout.capsule.width - content_width;
            assert!(slack > 0);
            let content_left = layout.markers.first().expect("first marker").rect.x - 1;
            let content_right = layout.markers.last().expect("last marker").rect.right() + 1;
            assert_eq!(content_left - layout.capsule.x, slack / 2);
            assert_eq!(layout.capsule.right() - content_right, slack - slack / 2);
            assert_eq!(
                layout.capsule.x,
                match position {
                    IslandPositionConfig::Center => {
                        area.x + (area.width - layout.capsule.width) / 2
                    }
                    IslandPositionConfig::Left => area.x,
                }
            );
        }
    }

    #[test]
    fn round_padding_follows_adjacent_rendered_elements() {
        let area = Rect::new(0, 0, 60, 1);
        let pill_first = layout_of(&island(2, 0), area).expect("two-tab island");
        assert_eq!(pill_first.markers[0].rect.x - 1, pill_first.capsule.x + 1);
        assert_eq!(
            pill_first.markers[1].rect.right() + 1,
            pill_first.capsule.right() - 1
        );

        for display in [IslandDisplayConfig::Numbers, IslandDisplayConfig::Labels] {
            let mut mini_last = island(2, 0);
            mini_last.config.display = display;
            let mini_last = layout_of(&mini_last, area).expect("mini-stadium last");
            assert_eq!(
                mini_last.markers[1].rect.right(),
                mini_last.capsule.right() - 1
            );

            let mut mini_first = island(2, 1);
            mini_first.config.display = display;
            let mini_first = layout_of(&mini_first, area).expect("mini-stadium first");
            assert_eq!(mini_first.markers[0].rect.x, mini_first.capsule.x + 1);
        }

        let pill_only = layout_of(&island(1, 0), area).expect("single-tab island");
        assert_eq!(pill_only.markers[0].rect.x - 1, pill_only.capsule.x + 1);
        assert_eq!(
            pill_only.markers[0].rect.right() + 1,
            pill_only.capsule.right() - 1
        );

        let mut paged = island(11, 10);
        paged.config.position = IslandPositionConfig::Left;
        let paged = layout_of(&paged, area).expect("paged island");
        assert_eq!(
            paged.indicator.expect("page indicator").0.x,
            paged.capsule.x + 2
        );
    }

    #[test]
    fn batches_in_stable_blocks_and_renders_the_active_page() {
        let area = Rect::new(0, 0, 60, 1);
        let plan = |active| {
            page_plan(
                11,
                active,
                60,
                IslandDisplayConfig::Dots,
                IslandCapsConfig::Round,
                false,
            )
        };
        let first = plan(0);
        assert_eq!(first.page_size, 8);
        assert_eq!(first.start, 0);
        assert_eq!(plan(5).start, first.start);
        let next = plan(10);
        assert_eq!(next.start, 8);
        assert_eq!(next.total_pages, 2);

        let island = island(11, 10);
        let layout = layout_of(&island, area).expect("second page island");
        assert_eq!(
            layout
                .markers
                .iter()
                .map(|marker| marker.tab_idx)
                .collect::<Vec<_>>(),
            vec![8, 9, 10]
        );
        assert_eq!(
            rect_text(&rendered(&island, area), layout.capsule),
            "\u{e0b6} ‹2/2›  ⬤ ⬤ \u{e0b6}   \u{e0b4} \u{e0b4}"
        );
    }

    #[test]
    fn marker_budgets_are_active_state_independent() {
        assert_eq!(capsule_padding(IslandCapsConfig::Round, true), 0);
        assert_eq!(capsule_padding(IslandCapsConfig::Round, false), 1);
        assert_eq!(capsule_padding(IslandCapsConfig::Square, true), 1);
        assert_eq!(capsule_padding(IslandCapsConfig::Square, false), 1);
        let untitled = |display, caps| marker_budget(display, 11, caps, false);
        assert_eq!(
            untitled(IslandDisplayConfig::Dots, IslandCapsConfig::Round),
            5
        );
        assert_eq!(
            untitled(IslandDisplayConfig::Numbers, IslandCapsConfig::Round),
            6
        );
        assert_eq!(
            untitled(IslandDisplayConfig::Numbers, IslandCapsConfig::Square),
            4
        );
        assert_eq!(
            untitled(IslandDisplayConfig::Labels, IslandCapsConfig::Round),
            18
        );
        assert_eq!(
            untitled(IslandDisplayConfig::Labels, IslandCapsConfig::Square),
            LABEL_MAX_WIDTH
        );
        assert_eq!(
            untitled(IslandDisplayConfig::Dots, IslandCapsConfig::Square),
            3
        );
        for display in [IslandDisplayConfig::Dots, IslandDisplayConfig::Numbers] {
            assert_eq!(
                marker_budget(display, 11, IslandCapsConfig::Round, true),
                ACTIVE_TITLE_MAX_WIDTH + 2
            );
            assert_eq!(
                marker_budget(display, 11, IslandCapsConfig::Square, true),
                ACTIVE_TITLE_MAX_WIDTH
            );
        }
    }

    #[test]
    fn active_title_composes_markers_and_preserves_untitled_forms() {
        let mut island = island(2, 1);
        assert_eq!(
            titled_marker_text(&island, 1, IslandDisplayConfig::Dots),
            " ⬤ work "
        );
        assert_eq!(
            titled_marker_text(&island, 1, IslandDisplayConfig::Numbers),
            " work "
        );

        island.names[1] = None;
        assert_eq!(
            titled_marker_text(&island, 1, IslandDisplayConfig::Dots),
            "   "
        );
        assert_eq!(
            titled_marker_text(&island, 1, IslandDisplayConfig::Numbers),
            " 2 "
        );

        island.name(1, "work");
        assert_eq!(marker_text(&island, 1, IslandDisplayConfig::Dots), "   ");
        assert_eq!(marker_text(&island, 1, IslandDisplayConfig::Numbers), " 2 ");
    }

    #[test]
    fn unrenderable_names_fall_back_to_the_index() {
        let mut island = island(2, 0);
        island.config.caps = IslandCapsConfig::Square;
        // Empty, zero-width, control-only and whitespace-only names all take
        // the index fallback; control characters inside a name are stripped.
        for (name, expected) in [
            ("", "2"),
            ("\u{200b}\u{200b}", "2"),
            ("\n\r\t", "2"),
            ("   ", "2"),
            ("\na\nb", "ab"),
        ] {
            island.name(1, name);
            assert_eq!(
                marker_text(&island, 1, IslandDisplayConfig::Labels),
                expected,
                "{name:?}"
            );
            island.active_tab = 1;
            if expected == "2" {
                assert_eq!(
                    titled_marker_text(&island, 1, IslandDisplayConfig::Numbers),
                    " 2 ",
                    "{name:?}"
                );
            }
            island.active_tab = 0;
        }
    }

    #[test]
    fn active_title_clamps_to_ten_cells() {
        let mut island = island(2, 1);
        island.name(1, "abcdefghijklmnop");

        for (display, expected) in [
            (IslandDisplayConfig::Dots, " ⬤ abcde… "),
            (IslandDisplayConfig::Numbers, " abcdefg… "),
        ] {
            let text = titled_marker_text(&island, 1, display);
            assert_eq!(text, expected);
            assert_eq!(display_width(&text), ACTIVE_TITLE_MAX_WIDTH);
        }
    }

    #[test]
    fn active_label_clamps_to_three_through_sixteen_cells() {
        let mut island = island(2, 1);
        island.name(1, "x");
        assert_eq!(marker_text(&island, 1, IslandDisplayConfig::Labels), " x ");

        island.name(1, "a very long island label");
        let long = marker_text(&island, 1, IslandDisplayConfig::Labels);
        assert_eq!(display_width(&long), LABEL_MAX_WIDTH);
        assert!(long.contains('…'));
    }

    #[test]
    fn oversized_label_island_falls_back_to_a_clickable_dot() {
        let area = Rect::new(0, 0, 27, 1);
        let mut island = island(11, 10);
        island.config.display = IslandDisplayConfig::Labels;
        island.name(10, "a very long island label");

        let layout = layout_of(&island, area).expect("fallback island");
        let marker = layout
            .markers
            .iter()
            .find(|marker| marker.tab_idx == 10)
            .expect("the active tab keeps a marker");
        assert!(marker.rect.width > 0);
        assert_eq!(
            rendered(&island, area)[(marker.rect.x, marker.rect.y)]
                .style()
                .bg,
            Some(island.palette.accent)
        );
    }

    #[test]
    fn inactive_markers_follow_the_display_and_caps_style() {
        let mut island = island(3, 2);
        let text = |island: &Island, idx, display, caps| {
            marker_text_for_active(&island.input().names, idx, 2, display, caps, 0)
        };
        use IslandCapsConfig::{Round, Square};
        use IslandDisplayConfig::{Dots, Labels, Numbers};
        assert_eq!(text(&island, 0, Dots, Round), ROUND_DOT);
        assert_eq!(text(&island, 0, Dots, Square), "●");
        for (idx, label) in [(0, "1"), (1, "work")] {
            assert_eq!(
                text(&island, idx, Labels, Round),
                format!("{LEFT_CAP}{label}{RIGHT_CAP}")
            );
            assert_eq!(text(&island, idx, Labels, Square), label);
        }
        assert_eq!(
            text(&island, 0, Numbers, Round),
            format!("{LEFT_CAP}1{RIGHT_CAP}")
        );
        assert_eq!(text(&island, 0, Numbers, Square), "1");

        island.name(0, "a very long inactive island label");
        let round = text(&island, 0, Labels, Round);
        let square = text(&island, 0, Labels, Square);
        assert_eq!(display_width(&round), LABEL_MAX_WIDTH);
        assert_eq!(display_width(&square), LABEL_MAX_WIDTH - 2);
        assert!(round.contains('…') && square.contains('…'));
    }
}
