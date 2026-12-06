use ratatui::style::{Color, Modifier, Style};

// Modern, calm, high-contrast palette (Tokyo-Night / Slate inspired).
const ACCENT: Color = Color::Rgb(125, 207, 255); // Calm sky-cyan
const TEXT: Color = Color::Rgb(220, 226, 240); // Crisp off-white
const MUTED: Color = Color::Rgb(138, 148, 173); // Readable slate-gray
const HIGHLIGHT: Color = Color::Rgb(255, 203, 107); // Warm gold for search matches
const SEL_BG: Color = Color::Rgb(41, 49, 68); // Subtle slate selection bar
const SEL_UNFOCUSED_BG: Color = Color::Rgb(30, 35, 48);
const BORDER_DIM: Color = Color::Rgb(68, 76, 98);
const GAUGE_BG: Color = Color::Rgb(45, 52, 70);

pub fn title_brand() -> Style {
    Style::default()
        .fg(Color::Rgb(18, 22, 32))
        .bg(ACCENT)
        .add_modifier(Modifier::BOLD)
}

pub fn active_tab() -> Style {
    Style::default()
        .fg(ACCENT)
        .bg(SEL_BG)
        .add_modifier(Modifier::BOLD)
}

pub fn inactive_tab() -> Style {
    Style::default().fg(MUTED)
}

pub fn table_header() -> Style {
    Style::default()
        .fg(ACCENT)
        .add_modifier(Modifier::BOLD)
}

pub fn primary_text() -> Style {
    Style::default().fg(TEXT)
}

pub fn muted_text() -> Style {
    Style::default().fg(MUTED)
}

pub fn match_highlight() -> Style {
    Style::default()
        .fg(HIGHLIGHT)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

pub fn selected_focused() -> Style {
    Style::default()
        .bg(SEL_BG)
        .fg(TEXT)
        .add_modifier(Modifier::BOLD)
}

pub fn selected_unfocused() -> Style {
    Style::default()
        .bg(SEL_UNFOCUSED_BG)
        .fg(MUTED)
}

pub fn border_focused() -> Style {
    Style::default().fg(ACCENT)
}

pub fn border_unfocused() -> Style {
    Style::default().fg(BORDER_DIM)
}

pub fn now_playing_title() -> Style {
    Style::default()
        .fg(ACCENT)
        .add_modifier(Modifier::BOLD)
}

pub fn gauge_bar() -> Style {
    Style::default().fg(ACCENT).bg(GAUGE_BG)
}

pub fn status_highlight() -> Style {
    Style::default()
        .fg(HIGHLIGHT)
        .add_modifier(Modifier::BOLD)
}
