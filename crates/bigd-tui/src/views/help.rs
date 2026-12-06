use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph};
use ratatui::Frame;

use crate::theme;

const HELP_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Navigation",
        &[
            ("j / k, ↓ / ↑", "Move down / up"),
            ("h / l, ← / →", "Go back / open or switch pane"),
            ("gg / G", "Jump to first / last item"),
            ("Enter", "Open item or play selected track"),
        ],
    ),
    (
        "Views & Layout",
        &[
            ("1 / 2 / 3 / 4", "Tracks / Artists / Albums / Queue"),
            ("v", "Toggle Tabbed / Multi-Pane view"),
            ("b", "Enter Blind Mode (random, minimal)"),
            ("Tab", "Cycle pane focus (Multi-Pane)"),
        ],
    ),
    (
        "Search & Commands",
        &[
            ("/", "Start fuzzy search"),
            ("n / N", "Next / previous search match"),
            ("Esc", "Clear search or go back"),
            (":", "Enter command mode"),
        ],
    ),
    (
        "Commands",
        &[
            (":rescan", "Rescan configured music directories"),
            (":vol <0-150>", "Set volume percentage (e.g. :vol 80)"),
            (":clear", "Clear playback queue and stop"),
            (":q / :quit", "Quit BIGD"),
        ],
    ),
    (
        "Playback & Queue",
        &[
            ("Space", "Play or pause"),
            ("] / [", "Next / previous track"),
            ("> / <", "Seek forward / backward (5s)"),
            ("+ / -", "Volume up / down"),
            ("a / d", "Add to queue / remove from queue"),
        ],
    ),
    (
        "General",
        &[
            ("?", "Toggle this keybindings window"),
            ("q", "Close help or quit"),
        ],
    ),
];

const BLIND_HELP_GROUPS: &[(&str, &[(&str, &str)])] = &[(
    "Blind Mode",
    &[
        ("Space", "Play or pause"),
        ("]", "Next random track"),
        ("+ / -", "Volume up / down"),
        ("b", "Exit blind mode"),
        ("?", "Toggle this help window"),
        ("q", "Close help or quit"),
    ],
)];

pub fn render_help(frame: &mut Frame, blind_mode: bool, scroll: &mut u16) {
    let groups = if blind_mode {
        BLIND_HELP_GROUPS
    } else {
        HELP_GROUPS
    };
    let height = if blind_mode { 12 } else { 30 };
    let area = centered_rect(64, height, frame.area());
    frame.render_widget(Clear, area);

    let title = if blind_mode {
        " Blind Mode Keybindings "
    } else {
        " Keybindings & Commands "
    };
    let block = Block::default()
        .title(Span::styled(title, theme::table_header()))
        .title_bottom(Line::from(Span::styled(
            " j/k: scroll · ? / Esc / q to close ",
            theme::muted_text(),
        )))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::symmetric(2, 1));

    let mut lines: Vec<Line<'static>> = Vec::new();
    for (group_idx, (group_name, bindings)) in groups.iter().enumerate() {
        if group_idx > 0 {
            lines.push(Line::default());
        }
        lines.push(Line::from(Span::styled(
            (*group_name).to_string(),
            theme::table_header(),
        )));
        for (key, desc) in *bindings {
            lines.push(Line::from(vec![
                Span::styled(format!("  {key:<16}"), theme::status_highlight()),
                Span::styled((*desc).to_string(), theme::primary_text()),
            ]));
        }
    }

    let inner_height = block.inner(area).height as usize;
    let max_scroll = lines.len().saturating_sub(inner_height) as u16;
    *scroll = (*scroll).min(max_scroll);

    frame.render_widget(
        Paragraph::new(lines)
            .scroll((*scroll, 0))
            .block(block),
        area,
    );
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width.saturating_sub(4));
    let h = height.min(area.height.saturating_sub(2));

    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((area.height.saturating_sub(h)) / 2),
            Constraint::Length(h),
            Constraint::Min(0),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length((area.width.saturating_sub(w)) / 2),
            Constraint::Length(w),
            Constraint::Min(0),
        ])
        .split(vert[1])[1]
}
