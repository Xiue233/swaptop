use ratatui::{
    prelude::*,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;

use super::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let card = theme::card_area(frame, area);
    let sample_age = app
        .system()
        .map(|system| format!("{}s ago", system.collected_at.elapsed().as_secs()))
        .unwrap_or_else(|| "n/a".to_string());
    let title = Line::from(vec![
        Span::styled(
            "SwapTop",
            Style::default()
                .fg(theme::CYAN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        theme::stat_value(app.platform().to_string(), theme::BLUE),
        Span::raw("  "),
        theme::stat_label("refreshes:"),
        theme::stat_value(app.refresh_count().to_string(), theme::GREEN),
        Span::raw("  "),
        theme::stat_label("last sample:"),
        theme::stat_value(sample_age, theme::YELLOW),
        Span::raw("  "),
        theme::stat_label("status:"),
        theme::stat_value(app.status().to_string(), theme::TEXT),
    ]);

    let paragraph = Paragraph::new(title).block(theme::panel_block(
        theme::titled("Overview", theme::CYAN),
        theme::CYAN,
    ));
    frame.render_widget(paragraph, card);
}
