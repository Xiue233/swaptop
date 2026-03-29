use ratatui::{
    prelude::*,
    text::{Line, Span},
    widgets::{Block, Padding},
};

pub const BG: Color = Color::Rgb(8, 10, 14);
pub const PANEL_BG: Color = Color::Rgb(17, 21, 27);
pub const PANEL_ALT: Color = Color::Rgb(12, 16, 21);
pub const BORDER: Color = Color::Rgb(72, 80, 90);
pub const TEXT: Color = Color::Rgb(245, 247, 250);
pub const MUTED: Color = Color::Rgb(163, 172, 184);
pub const BAR_EMPTY: Color = Color::Rgb(68, 74, 82);
pub const CYAN: Color = Color::Rgb(94, 232, 255);
pub const BLUE: Color = Color::Rgb(112, 140, 255);
pub const GREEN: Color = Color::Rgb(54, 208, 186);
pub const YELLOW: Color = Color::Rgb(255, 196, 56);
pub const ORANGE: Color = Color::Rgb(255, 137, 46);
pub const RED: Color = Color::Rgb(244, 92, 72);
pub const MAGENTA: Color = Color::Rgb(228, 112, 181);

pub fn root_style() -> Style {
    Style::default().bg(BG).fg(TEXT)
}

pub fn card_area(frame: &mut Frame, area: Rect) -> Rect {
    frame.render_widget(Block::new().style(Style::default().bg(PANEL_ALT)), area);
    area.inner(Margin {
        horizontal: 1,
        vertical: 0,
    })
}

pub fn panel_block<'a>(title: impl Into<Line<'a>>, _accent: Color) -> Block<'a> {
    Block::bordered()
        .title(title.into())
        .border_style(Style::default().fg(BORDER))
        .padding(Padding::new(1, 1, 0, 0))
        .style(Style::default().bg(PANEL_BG).fg(TEXT))
}

pub fn titled<'a>(label: &'a str, accent: Color) -> Line<'a> {
    Line::from(Span::styled(
        label,
        Style::default().fg(accent).add_modifier(Modifier::BOLD),
    ))
}

pub fn stat_label<'a>(label: &'a str) -> Span<'a> {
    Span::styled(label, Style::default().fg(MUTED))
}

pub fn stat_value<'a>(value: String, color: Color) -> Span<'a> {
    Span::styled(
        value,
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    )
}

pub fn muted<'a>(value: &'a str) -> Span<'a> {
    Span::styled(value, Style::default().fg(MUTED))
}

pub fn severity_color(ratio: f64) -> Color {
    if ratio >= 0.9 {
        RED
    } else if ratio >= 0.75 {
        ORANGE
    } else if ratio >= 0.55 {
        YELLOW
    } else {
        GREEN
    }
}
