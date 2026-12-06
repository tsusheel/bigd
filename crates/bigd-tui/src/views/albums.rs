use bigd_core::format_duration;
use ratatui::layout::{Alignment, Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Paragraph, Row, Table, TableState,
};
use ratatui::Frame;

use crate::state::{DrillLevel, TuiApp};
use crate::theme;
use crate::views::highlight::{highlighted_spans, match_style, selected_style};
use crate::views::tracks::render_tracks;

pub fn render_albums(frame: &mut Frame, area: Rect, app: &TuiApp, title: &str) {
    if let DrillLevel::AlbumTracks { album, artist } = &app.drill {
        let tracks = app.visible_tracks();
        let header = format!(" {artist} — {album} ");
        render_tracks(frame, area, app, &tracks, &header);
        return;
    }

    let albums = app.visible_albums();
    let block = Block::default()
        .title(Span::styled(title, theme::table_header()))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::horizontal(1));

    if albums.is_empty() {
        let msg = if app.is_scanning {
            "Scanning music directory..."
        } else if !app.search_query.is_empty() {
            "No albums match your search."
        } else {
            "No albums found."
        };
        frame.render_widget(
            Paragraph::new(msg)
                .style(theme::muted_text())
                .block(block),
            area,
        );
        return;
    }

    let base = theme::primary_text();
    let hl = match_style();
    let use_hits = !app.search_query.trim().is_empty() && app.label_hits.len() == albums.len();

    let compact = area.width < 65;
    let rows: Vec<Row> = albums
        .iter()
        .enumerate()
        .map(|(i, album)| {
            let idx = if use_hits {
                app.label_hits[i].indices.as_slice()
            } else {
                &[]
            };
            let tracks_cell =
                Line::from(Span::styled(format!("{}", album.track_count), theme::muted_text()))
                    .alignment(Alignment::Right);
            let dur_cell = Line::from(Span::styled(
                format_duration(album.total_duration_secs),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);

            if compact {
                Row::new(vec![
                    Cell::from(Line::from(highlighted_spans(&album.name, idx, base, hl))),
                    Cell::from(tracks_cell),
                    Cell::from(dur_cell),
                ])
            } else {
                Row::new(vec![
                    Cell::from(Line::from(highlighted_spans(&album.name, idx, base, hl))),
                    Cell::from(Span::styled(album.artist.clone(), theme::muted_text())),
                    Cell::from(tracks_cell),
                    Cell::from(dur_cell),
                ])
            }
        })
        .collect();

    let (widths, header) = if compact {
        (
            vec![
                Constraint::Min(12),
                Constraint::Length(7),
                Constraint::Length(8),
            ],
            Row::new([
                Cell::from("Album"),
                Cell::from(Line::from("Tracks").alignment(Alignment::Right)),
                Cell::from(Line::from("Time").alignment(Alignment::Right)),
            ]),
        )
    } else {
        (
            vec![
                Constraint::Percentage(48),
                Constraint::Percentage(32),
                Constraint::Length(8),
                Constraint::Length(9),
            ],
            Row::new([
                Cell::from("Album"),
                Cell::from("Artist"),
                Cell::from(Line::from("Tracks").alignment(Alignment::Right)),
                Cell::from(Line::from("Time").alignment(Alignment::Right)),
            ]),
        )
    };

    let table = Table::new(rows, widths)
        .header(header.style(theme::table_header()))
        .block(block)
        .highlight_symbol("▸ ")
        .row_highlight_style(selected_style());

    let mut state = TableState::default();
    state.select(Some(app.selected));
    frame.render_stateful_widget(table, area, &mut state);
}
