use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier};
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
            ("M", "Open metadata viewer/editor for track"),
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
            ("m", "Toggle mute"),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpContext {
    Normal,
    Blind,
    Metadata,
}

const METADATA_HELP_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Metadata View Mode",
        &[
            ("j / k, ↓ / ↑", "Scroll metadata"),
            ("gg / G", "Jump to top / bottom"),
            ("e", "Enter Edit Mode"),
            ("Space / [ / ]", "Play/pause, prev/next track"),
            ("m", "Toggle mute"),
            ("Esc / q / h / M", "Return to library"),
        ],
    ),
    (
        "Metadata Edit Mode",
        &[
            ("j / k", "Select tag field"),
            ("Enter / e", "Edit selected field"),
            ("s", "Save changes to audio file"),
            ("Esc / q", "Exit Edit Mode"),
        ],
    ),
];

pub fn render_help(frame: &mut Frame, ctx: HelpContext, scroll: &mut u16) {
    let (groups, height, title) = match ctx {
        HelpContext::Blind => (BLIND_HELP_GROUPS, 12, " Blind Mode Keybindings "),
        HelpContext::Metadata => (METADATA_HELP_GROUPS, 19, " Metadata Keybindings "),
        HelpContext::Normal => (HELP_GROUPS, 30, " Keybindings & Commands "),
    };
    let area = centered_rect(64, height, frame.area());
    dim_background(frame);
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(Span::styled(title, theme::table_header()))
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

fn dim_background(frame: &mut Frame) {
    let buf = frame.buffer_mut();
    for cell in &mut buf.content {
        cell.modifier.insert(Modifier::DIM);
        if let Color::Rgb(r, g, b) = cell.fg {
            cell.fg = Color::Rgb(r / 3, g / 3, b / 3);
        }
        if let Color::Rgb(r, g, b) = cell.bg {
            cell.bg = Color::Rgb(r / 3, g / 3, b / 3);
        }
    }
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
