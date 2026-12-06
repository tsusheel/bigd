pub mod albums;
pub mod artists;
pub mod blind;
pub mod help;
pub mod highlight;
pub mod metadata;
pub mod multi_pane;
pub mod now_playing;
pub mod queue;
pub mod tracks;

use bigd_core::PlaybackState;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::keymap::{InputMode, Tab};
use crate::state::{TuiApp, ViewLayout};
use crate::theme;
use crate::views::albums::render_albums;
use crate::views::artists::render_artists;
use crate::views::blind::render_blind;
use crate::views::help::{render_help, HelpContext};
use crate::views::metadata::render_metadata;
use crate::views::multi_pane::render_multi_pane;
use crate::views::now_playing::render_now_playing;
use crate::views::queue::render_queue;
use crate::views::tracks::render_tracks;

/// Renders the entire BIGD terminal UI.
pub fn render(frame: &mut Frame, app: &mut TuiApp, playback: &PlaybackState) {
    if app.layout == ViewLayout::Blind {
        render_blind(frame, frame.area(), playback);
        if app.show_help {
            render_help(frame, HelpContext::Blind, &mut app.help_scroll);
        }
        return;
    }

    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(5),
            Constraint::Length(4),
            Constraint::Length(1),
        ])
        .split(frame.area());

    render_header(frame, layout[0], app);

    if let Some(ref mut meta) = app.metadata {
        render_metadata(frame, layout[1], meta);
    } else {
        match app.layout {
            ViewLayout::Blind => {}
            ViewLayout::MultiPane => render_multi_pane(frame, layout[1], app),
            ViewLayout::Tabbed => match app.tab {
                Tab::Tracks => {
                    let tracks = app.visible_tracks();
                    render_tracks(frame, layout[1], app, &tracks, " Tracks ");
                }
                Tab::Artists => render_artists(frame, layout[1], app),
                Tab::Albums => render_albums(frame, layout[1], app, " Albums "),
                Tab::Queue => render_queue(frame, layout[1], app),
            },
        }
    }

    render_now_playing(frame, layout[2], playback);
    render_footer(frame, layout[3], app);

    if app.show_help {
        let ctx = if app.metadata.is_some() {
            HelpContext::Metadata
        } else {
            HelpContext::Normal
        };
        render_help(frame, ctx, &mut app.help_scroll);
    }
}

fn render_header(frame: &mut Frame, area: ratatui::layout::Rect, app: &TuiApp) {
    let mut spans = vec![
        Span::styled(" BIGD ", theme::title_brand()),
        Span::raw(" "),
    ];

    if app.metadata.is_some() {
        if app.is_scanning {
            spans.push(Span::styled("[scanning...]", theme::status_highlight()));
        }
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(10), Constraint::Length(14)])
            .split(area);
        frame.render_widget(Paragraph::new(Line::from(spans)), cols[0]);
        let badge = Line::from(Span::styled(" Metadata ", theme::active_tab()))
            .alignment(Alignment::Right);
        frame.render_widget(Paragraph::new(badge), cols[1]);
        return;
    }

    if app.layout == ViewLayout::MultiPane {
        if app.is_scanning {
            spans.push(Span::styled("[scanning...]", theme::status_highlight()));
        }
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(10), Constraint::Length(14)])
            .split(area);
        frame.render_widget(Paragraph::new(Line::from(spans)), cols[0]);
        let badge = Line::from(Span::styled(" Multi-Pane ", theme::active_tab()))
            .alignment(Alignment::Right);
        frame.render_widget(Paragraph::new(badge), cols[1]);
        return;
    }

    let compact = area.width < 65;
    let tabs = if compact {
        [
            ("Trk", Tab::Tracks),
            ("Art", Tab::Artists),
            ("Alb", Tab::Albums),
            ("Que", Tab::Queue),
        ]
    } else {
        [
            ("Tracks", Tab::Tracks),
            ("Artists", Tab::Artists),
            ("Albums", Tab::Albums),
            ("Queue", Tab::Queue),
        ]
    };

    for (label, tab) in tabs {
        let style = if app.tab == tab {
            theme::active_tab()
        } else {
            theme::inactive_tab()
        };
        spans.push(Span::styled(format!(" {label} "), style));
        spans.push(Span::raw(" "));
    }

    if app.is_scanning {
        spans.push(Span::styled(" [scanning...]", theme::status_highlight()));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_footer(frame: &mut Frame, area: ratatui::layout::Rect, app: &TuiApp) {
    let line = match app.mode {
        InputMode::Search => Line::from(vec![
            Span::styled("/", theme::status_highlight()),
            Span::styled(&app.search_query, theme::primary_text()),
            Span::styled("_", theme::status_highlight()),
        ]),
        InputMode::Command => Line::from(vec![
            Span::styled(":", theme::table_header()),
            Span::styled(&app.command_input, theme::primary_text()),
            Span::styled("_", theme::table_header()),
        ]),
        InputMode::Normal => {
            if let Some(ref msg) = app.status_message {
                Line::from(Span::styled(msg.clone(), theme::primary_text()))
            } else if !app.search_query.is_empty() {
                Line::from(Span::styled(
                    format!("Filter: /{}  (Esc to clear)", app.search_query),
                    theme::status_highlight(),
                ))
            } else {
                Line::default()
            }
        }
    };
    frame.render_widget(Paragraph::new(line), area);
}
