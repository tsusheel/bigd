use bigd_core::format_duration;
use ratatui::layout::{Alignment, Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Paragraph, Row, Table, TableState,
};
use ratatui::Frame;

use crate::state::TuiApp;
use crate::theme;
use crate::views::highlight::selected_style;

pub fn render_queue(frame: &mut Frame, area: Rect, app: &TuiApp) {
    let block = Block::default()
        .title(Span::styled(" Queue ", theme::table_header()))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::horizontal(1));
    let items = app.queue.items();

    if items.is_empty() {
        frame.render_widget(
            Paragraph::new("Queue is empty. Press Enter on a track or 'a' to add.")
                .style(theme::muted_text())
                .block(block),
            area,
        );
        return;
    }

    let compact = area.width < 65;
    let current = app.queue.current_index();
    let rows: Vec<Row> = items
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let is_current = current == Some(i);
            let title_style = if is_current {
                theme::now_playing_title()
            } else {
                theme::primary_text()
            };
            let num_text = if is_current {
                format!("▶ {:>2}", i + 1)
            } else {
                format!("  {:>2}", i + 1)
            };
            let dur = Line::from(Span::styled(
                format_duration(t.duration_secs),
                theme::muted_text(),
            ))
            .alignment(Alignment::Right);

            let num_cell = Cell::from(Span::styled(
                num_text,
                if is_current {
                    theme::now_playing_title()
                } else {
                    theme::muted_text()
                },
            ));

            if compact {
                Row::new(vec![
                    num_cell,
                    Cell::from(Span::styled(t.title.clone(), title_style)),
                    Cell::from(dur),
                ])
            } else {
                Row::new(vec![
                    num_cell,
                    Cell::from(Span::styled(t.title.clone(), title_style)),
                    Cell::from(Span::styled(t.artist.clone(), theme::muted_text())),
                    Cell::from(Span::styled(t.album.clone(), theme::muted_text())),
                    Cell::from(dur),
                ])
            }
        })
        .collect();

    let (widths, header) = if compact {
        (
            vec![
                Constraint::Length(5),
                Constraint::Min(10),
                Constraint::Length(8),
            ],
            Row::new([
                Cell::from("#"),
                Cell::from("Title"),
                Cell::from(Line::from("Time").alignment(Alignment::Right)),
            ]),
        )
    } else {
        (
            vec![
                Constraint::Length(5),
                Constraint::Percentage(40),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Length(8),
            ],
            Row::new([
                Cell::from("#"),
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
