use bigd_core::format_duration;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Paragraph, Row, Table, TableState,
};
use ratatui::Frame;

use crate::state::{PaneFocus, TuiApp};
use crate::theme;
use crate::views::highlight::highlighted_spans;

pub fn render_multi_pane(frame: &mut Frame, area: Rect, app: &TuiApp) {
    if area.width >= 100 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(24),
                Constraint::Percentage(28),
                Constraint::Percentage(48),
            ])
            .split(area);

        render_artists_pane(frame, cols[0], app);
        render_albums_pane(frame, cols[1], app);
        render_tracks_pane(frame, cols[2], app);
    } else if area.width >= 60 {
        match app.pane_focus {
            PaneFocus::Artists | PaneFocus::Albums => {
                let cols = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
                    .split(area);
                render_artists_pane(frame, cols[0], app);
                render_albums_pane(frame, cols[1], app);
            }
            PaneFocus::Tracks => {
                let cols = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
                    .split(area);
                render_albums_pane(frame, cols[0], app);
                render_tracks_pane(frame, cols[1], app);
            }
        }
    } else {
        match app.pane_focus {
            PaneFocus::Artists => render_artists_pane(frame, area, app),
            PaneFocus::Albums => render_albums_pane(frame, area, app),
            PaneFocus::Tracks => render_tracks_pane(frame, area, app),
        }
    }
}

fn pane_block(title: &str, focused: bool) -> Block<'_> {
    let border_style = if focused {
        theme::border_focused()
    } else {
        theme::border_unfocused()
    };
    let title_style = if focused {
        theme::table_header()
    } else {
        theme::muted_text()
    };
    Block::default()
        .title(Span::styled(title, title_style))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .padding(Padding::horizontal(1))
}

fn render_artists_pane(frame: &mut Frame, area: Rect, app: &TuiApp) {
    let focused = app.pane_focus == PaneFocus::Artists;
    let block = pane_block(" Artists ", focused);
    let artists = app.pane_artists();

    if artists.is_empty() {
        let msg = if app.is_scanning {
            "Scanning..."
        } else {
            "No artists"
        };
        frame.render_widget(
            Paragraph::new(msg).style(theme::muted_text()).block(block),
            area,
        );
        return;
    }

    let base = theme::primary_text();
    let hl = theme::match_highlight();
    let use_hits =
        focused && !app.search_query.trim().is_empty() && app.label_hits.len() == artists.len();

    let rows: Vec<Row> = artists
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let idx = if use_hits {
                app.label_hits[i].indices.as_slice()
            } else {
                &[]
            };
            let count = Line::from(Span::styled(
                format!("{}", a.album_count),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);
            Row::new(vec![
                Cell::from(Line::from(highlighted_spans(&a.name, idx, base, hl))),
                Cell::from(count),
            ])
        })
        .collect();

    let hl_style = if focused {
        theme::selected_focused()
    } else {
        theme::selected_unfocused()
    };
    let table = Table::new(rows, [Constraint::Min(8), Constraint::Length(4)])
        .block(block)
        .highlight_symbol(if focused { "▸ " } else { "  " })
        .row_highlight_style(hl_style);

    let mut state = TableState::default();
    state.select(Some(app.pane_artist_idx));
    frame.render_stateful_widget(table, area, &mut state);
}

fn render_albums_pane(frame: &mut Frame, area: Rect, app: &TuiApp) {
    let focused = app.pane_focus == PaneFocus::Albums;
    let block = pane_block(" Albums ", focused);
    let albums = app.pane_albums();

    if albums.is_empty() {
        frame.render_widget(
            Paragraph::new("No albums").style(theme::muted_text()).block(block),
            area,
        );
        return;
    }

    let base = theme::primary_text();
    let hl = theme::match_highlight();
    let use_hits =
        focused && !app.search_query.trim().is_empty() && app.label_hits.len() == albums.len();

    let rows: Vec<Row> = albums
        .iter()
        .enumerate()
        .map(|(i, album)| {
            let idx = if use_hits {
                app.label_hits[i].indices.as_slice()
            } else {
                &[]
            };
            let count = Line::from(Span::styled(
                format!("{}", album.track_count),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);
            Row::new(vec![
                Cell::from(Line::from(highlighted_spans(&album.name, idx, base, hl))),
                Cell::from(count),
            ])
        })
        .collect();

    let hl_style = if focused {
        theme::selected_focused()
    } else {
        theme::selected_unfocused()
    };
    let table = Table::new(rows, [Constraint::Min(8), Constraint::Length(4)])
        .block(block)
        .highlight_symbol(if focused { "▸ " } else { "  " })
        .row_highlight_style(hl_style);

    let mut state = TableState::default();
    state.select(Some(app.pane_album_idx));
    frame.render_stateful_widget(table, area, &mut state);
}

fn render_tracks_pane(frame: &mut Frame, area: Rect, app: &TuiApp) {
    let focused = app.pane_focus == PaneFocus::Tracks;
    let block = pane_block(" Tracks ", focused);
    let tracks = app.pane_tracks();

    if tracks.is_empty() {
        frame.render_widget(
            Paragraph::new("No tracks").style(theme::muted_text()).block(block),
            area,
        );
        return;
    }

    let base = theme::primary_text();
    let hl = theme::match_highlight();
    let use_hits =
        focused && !app.search_query.trim().is_empty() && app.track_hits.len() == tracks.len();

    let rows: Vec<Row> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let ti = if use_hits {
                app.track_hits[i].title_indices.as_slice()
            } else {
                &[]
            };
            let num = t
                .track_number
                .map(|n| format!("{n:02}"))
                .unwrap_or_else(|| "--".to_string());
            let dur = Line::from(Span::styled(
                format_duration(t.duration_secs),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);
            Row::new(vec![
                Cell::from(Span::styled(num, theme::muted_text())),
                Cell::from(Line::from(highlighted_spans(&t.title, ti, base, hl))),
                Cell::from(dur),
            ])
        })
        .collect();

    let hl_style = if focused {
        theme::selected_focused()
    } else {
        theme::selected_unfocused()
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(7),
        ],
    )
    .header(
        Row::new([
            Cell::from("#"),
            Cell::from("Title"),
            Cell::from(Line::from("Time").alignment(Alignment::Right)),
        ])
        .style(theme::table_header()),
    )
    .block(block)
    .highlight_symbol(if focused { "▸ " } else { "  " })
    .row_highlight_style(hl_style);

    let mut state = TableState::default();
    state.select(Some(app.pane_track_idx));
    frame.render_stateful_widget(table, area, &mut state);
}
