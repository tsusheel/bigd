use ratatui::style::Style;
use ratatui::text::Span;

use crate::theme;

/// Builds spans with matched character indices highlighted.
pub fn highlighted_spans(
    text: &str,
    indices: &[u32],
    base: Style,
    highlight: Style,
) -> Vec<Span<'static>> {
    if indices.is_empty() {
        return vec![Span::styled(text.to_string(), base)];
    }

    let mut spans = Vec::new();
    let mut current = String::new();
    let mut current_is_match = false;

    for (idx, ch) in text.chars().enumerate() {
        let is_match = indices.binary_search(&(idx as u32)).is_ok();
        if idx == 0 {
            current_is_match = is_match;
        } else if is_match != current_is_match {
            let style = if current_is_match { highlight } else { base };
            spans.push(Span::styled(std::mem::take(&mut current), style));
            current_is_match = is_match;
        }
        current.push(ch);
    }

    if !current.is_empty() {
        let style = if current_is_match { highlight } else { base };
        spans.push(Span::styled(current, style));
    }
    spans
}

pub fn match_style() -> Style {
    theme::match_highlight()
}

pub fn selected_style() -> Style {
    theme::selected_focused()
}
