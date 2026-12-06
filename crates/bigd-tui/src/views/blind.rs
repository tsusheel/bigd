use bigd_core::{PlaybackState, PlaybackStatus};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::theme;

pub fn render_blind(frame: &mut Frame, area: Rect, playback: &PlaybackState) {
    let icon = match playback.status {
        PlaybackStatus::Playing => "▶",
        PlaybackStatus::Paused => "‖",
        PlaybackStatus::Stopped => "■",
    };

    let center_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(area);

    let line = Line::from(vec![
        Span::styled(format!("{icon}  "), theme::now_playing_title()),
        Span::styled("blind", theme::primary_text()),
    ])
    .alignment(Alignment::Center);

    frame.render_widget(Paragraph::new(line), center_rows[1]);
}
