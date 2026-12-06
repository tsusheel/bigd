use bigd_core::{format_duration, PlaybackState, PlaybackStatus};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, LineGauge, Padding, Paragraph};
use ratatui::Frame;

use crate::theme;

pub fn render_now_playing(frame: &mut Frame, area: Rect, playback: &PlaybackState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::border_unfocused())
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(10), Constraint::Length(10)])
        .split(rows[0]);

    let icon = match playback.status {
        PlaybackStatus::Playing => "▶",
        PlaybackStatus::Paused => "‖",
        PlaybackStatus::Stopped => "■",
    };

    let compact = area.width < 50;
    let info_line = if let Some(ref track) = playback.current_track {
        let mut spans = vec![Span::styled(
            format!("{icon} {} ", track.title),
            theme::now_playing_title(),
        )];
        if !compact {
            spans.push(Span::styled(
                format!("— {} · {}", track.artist, track.album),
                theme::muted_text(),
            ));
        }
        Line::from(spans)
    } else {
        Line::from(Span::styled(
            format!("{icon} Nothing playing"),
            theme::muted_text(),
        ))
    };
    frame.render_widget(Paragraph::new(info_line), top_cols[0]);

    let vol_pct = (playback.volume * 100.0).round() as u16;
    let vol_line = if playback.muted {
        Line::from(Span::styled("vol MUTE", theme::status_highlight()))
    } else {
        Line::from(Span::styled(format!("vol {vol_pct}%"), theme::muted_text()))
    }
    .alignment(Alignment::Right);
    frame.render_widget(Paragraph::new(vol_line), top_cols[1]);

    let bottom_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(10), Constraint::Length(15)])
        .split(rows[1]);

    let ratio = if playback.duration_secs > 0 {
        (playback.position_secs as f64 / playback.duration_secs as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if bottom_cols[0].width >= 8 {
        let gauge = LineGauge::default()
            .filled_style(theme::now_playing_title())
            .unfilled_style(theme::border_unfocused())
            .ratio(ratio)
            .label("");
        frame.render_widget(gauge, bottom_cols[0]);
    }

    let time_line = Line::from(Span::styled(
        format!(
            "{} / {}",
            format_duration(playback.position_secs),
            format_duration(playback.duration_secs)
        ),
        theme::primary_text(),
    ))
    .alignment(Alignment::Right);
    frame.render_widget(Paragraph::new(time_line), bottom_cols[1]);
}
