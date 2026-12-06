use ratatui::layout::{Alignment, Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Paragraph, Row, Table, TableState,
};
use ratatui::Frame;

use crate::state::{DrillLevel, TuiApp};
use crate::theme;
use crate::views::albums::render_albums;
use crate::views::highlight::{highlighted_spans, match_style, selected_style};
use crate::views::tracks::render_tracks;

pub fn render_artists(frame: &mut Frame, area: Rect, app: &TuiApp) {
    match &app.drill {
        DrillLevel::Root => {
            let artists = app.visible_artists();
            let block = Block::default()
                .title(Span::styled(" Artists ", theme::table_header()))
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(theme::border_focused())
                .padding(Padding::horizontal(1));

            if artists.is_empty() {
                let msg = if app.is_scanning {
                    "Scanning music directory..."
                } else if !app.search_query.is_empty() {
                    "No artists match your search."
                } else {
                    "No artists found."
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
            let use_hits =
                !app.search_query.trim().is_empty() && app.label_hits.len() == artists.len();

            let rows: Vec<Row> = artists
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let idx = if use_hits {
                        app.label_hits[i].indices.as_slice()
                    } else {
                        &[]
                    };
                    let albums_cell =
                        Line::from(Span::styled(format!("{}", a.album_count), theme::muted_text()))
                            .alignment(Alignment::Right);
                    let tracks_cell =
                        Line::from(Span::styled(format!("{}", a.track_count), theme::muted_text()))
                            .alignment(Alignment::Right);
                    Row::new(vec![
                        Cell::from(Line::from(highlighted_spans(&a.name, idx, base, hl))),
                        Cell::from(albums_cell),
                        Cell::from(tracks_cell),
                    ])
                })
                .collect();

            let table = Table::new(
                rows,
                [
                    Constraint::Min(20),
                    Constraint::Length(8),
                    Constraint::Length(8),
                ],
            )
            .header(
                Row::new([
                    Cell::from("Artist"),
                    Cell::from(Line::from("Albums").alignment(Alignment::Right)),
                    Cell::from(Line::from("Tracks").alignment(Alignment::Right)),
                ])
                .style(theme::table_header()),
            )
            .block(block)
            .highlight_symbol("▸ ")
            .row_highlight_style(selected_style());

            let mut state = TableState::default();
            state.select(Some(app.selected));
            frame.render_stateful_widget(table, area, &mut state);
        }
        DrillLevel::ArtistAlbums(artist) => {
            let title = format!(" Artist: {artist} ");
            render_albums(frame, area, app, &title);
        }
        DrillLevel::AlbumTracks { album, artist } => {
            let tracks = app.tracks_for_active_album();
            let title = format!(" {artist} — {album} ");
            render_tracks(frame, area, app, &tracks, &title);
        }
    }
}
