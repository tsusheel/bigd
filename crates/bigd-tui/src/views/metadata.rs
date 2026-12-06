use bigd_core::format_duration;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Padding, Paragraph, Row, Table, TableState,
};
use ratatui::Frame;

use crate::metadata_state::{MetadataField, MetadataViewState};
use crate::theme;

pub fn render_metadata(frame: &mut Frame, area: Rect, meta: &mut MetadataViewState) {
    if meta.edit_mode {
        render_edit_mode(frame, area, meta);
    } else {
        render_view_mode(frame, area, meta);
    }
}

fn render_view_mode(frame: &mut Frame, area: Rect, meta: &mut MetadataViewState) {
    let block = Block::default()
        .title(Span::styled(" View ", theme::table_header()))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::symmetric(2, 1));

    let m = &meta.original;
    let mut lines: Vec<Line<'static>> = Vec::new();

    lines.push(Line::from(Span::styled("Tags", theme::table_header())));
    for field in MetadataField::ALL {
        let val = meta.field_value(field);
        let display = if val.is_empty() { "—".to_string() } else { val };
        lines.push(kv_line(field.label(), &display));
    }

    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "Audio & File",
        theme::table_header(),
    )));
    lines.push(kv_line("Path", &m.path.display().to_string()));
    lines.push(kv_line("Format", m.codec.as_deref().unwrap_or("—")));
    lines.push(kv_line("Duration", &format_duration(m.duration_secs)));
    lines.push(kv_line(
        "Bitrate",
        &m.bitrate
            .map(|b| format!("{b} kbps"))
            .unwrap_or_else(|| "—".to_string()),
    ));
    lines.push(kv_line(
        "Sample Rate",
        &m.sample_rate
            .map(|r| format!("{r} Hz"))
            .unwrap_or_else(|| "—".to_string()),
    ));
    lines.push(kv_line(
        "Channels",
        &m.channels
            .map(|c| c.to_string())
            .unwrap_or_else(|| "—".to_string()),
    ));
    lines.push(kv_line("Size", &format_size(m.file_size)));

    if !m.raw_tags.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            "All Tags",
            theme::table_header(),
        )));
        for (k, v) in &m.raw_tags {
            lines.push(kv_line(k, v));
        }
    }

    let inner_height = block.inner(area).height as usize;
    let max_scroll = lines.len().saturating_sub(inner_height) as u16;
    meta.scroll = meta.scroll.min(max_scroll);

    frame.render_widget(
        Paragraph::new(lines).scroll((meta.scroll, 0)).block(block),
        area,
    );
}

fn render_edit_mode(frame: &mut Frame, area: Rect, meta: &MetadataViewState) {
    let title = if meta.dirty {
        " Edit [unsaved] "
    } else {
        " Edit "
    };
    let block = Block::default()
        .title(Span::styled(title, theme::status_highlight()))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .padding(Padding::symmetric(2, 1));

    let rows: Vec<Row> = MetadataField::ALL
        .iter()
        .map(|&field| {
            let is_editing = meta.editing_field == Some(field);
            let value_cell = if is_editing {
                Cell::from(Line::from(vec![
                    Span::styled(meta.field_buffer.clone(), theme::primary_text()),
                    Span::styled("_", theme::status_highlight()),
                ]))
            } else {
                let val = meta.field_value(field);
                if val.is_empty() {
                    Cell::from(Span::styled("—", theme::muted_text()))
                } else {
                    Cell::from(Span::styled(val, theme::primary_text()))
                }
            };

            Row::new(vec![
                Cell::from(Span::styled(field.label(), theme::muted_text())),
                value_cell,
            ])
        })
        .collect();

    let table = Table::new(rows, [Constraint::Length(16), Constraint::Min(20)])
        .header(
            Row::new([Cell::from("Field"), Cell::from("Value")]).style(theme::table_header()),
        )
        .block(block)
        .highlight_symbol("▸ ")
        .row_highlight_style(theme::selected_focused());

    let mut state = TableState::default();
    state.select(Some(meta.selected_field));
    frame.render_stateful_widget(table, area, &mut state);
}

fn kv_line(key: &str, val: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {key:<18}"), theme::muted_text()),
        Span::styled(val.to_string(), theme::primary_text()),
    ])
}

fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes as f64 >= MB {
        format!("{:.2} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}
