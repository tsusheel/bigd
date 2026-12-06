use bigd_core::{format_duration, Track};
use ratatui::layout::{Alignment, Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Row, Table, TableState,
};
use ratatui::Frame;

use crate::state::TuiApp;
use crate::theme;
use crate::views::highlight::{highlighted_spans, match_style, selected_style};

pub fn render_tracks(frame: &mut Frame, area: Rect, app: &TuiApp, tracks: &[&Track], title: &str) {
    let block = Block::default()
        .title(Span::styled(title, theme::table_header()))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::horizontal(1));

    if tracks.is_empty() {
        let msg = if app.is_scanning {
            "Scanning music directory..."
        } else if !app.search_query.is_empty() {
            "No tracks match your search."
        } else {
            "No tracks found. Pass a music directory or run :rescan."
        };
        let empty = ratatui::widgets::Paragraph::new(msg)
            .style(theme::muted_text())
            .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let base = theme::primary_text();
    let hl = match_style();
    let use_hits = !app.search_query.trim().is_empty() && app.track_hits.len() == tracks.len();

    let compact = area.width < 65;
    let rows: Vec<Row> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (ti, ai, ali) = if use_hits {
                let h = &app.track_hits[i];
                (
                    h.title_indices.as_slice(),
                    h.artist_indices.as_slice(),
                    h.album_indices.as_slice(),
                )
            } else {
                (&[][..], &[][..], &[][..])
            };

            let dur = Line::from(Span::styled(
                format_duration(t.duration_secs),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);
            if compact {
                Row::new(vec![
                    Cell::from(Line::from(highlighted_spans(&t.title, ti, base, hl))),
                    Cell::from(Line::from(highlighted_spans(&t.artist, ai, base, hl))),
                    Cell::from(dur),
                ])
            } else {
                Row::new(vec![
                    Cell::from(Line::from(highlighted_spans(&t.title, ti, base, hl))),
                    Cell::from(Line::from(highlighted_spans(&t.artist, ai, base, hl))),
                    Cell::from(Line::from(highlighted_spans(&t.album, ali, base, hl))),
                    Cell::from(dur),
                ])
            }
        })
        .collect();

    let (widths, header) = if compact {
        (
            vec![
                Constraint::Percentage(55),
                Constraint::Percentage(30),
                Constraint::Length(8),
            ],
            Row::new([
                Cell::from("Title"),
                Cell::from("Artist"),
                Cell::from(Line::from("Time").alignment(Alignment::Right)),
            ]),
        )
    } else {
        (
            vec![
                Constraint::Percentage(40),
                Constraint::Percentage(26),
                Constraint::Percentage(26),
                Constraint::Length(8),
            ],
            Row::new([
                Cell::from("Title"),
                Cell::from("Artist"),
                Cell::from("Album"),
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
