use ratatui::{
    prelude::*,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{app::App, state::sort::SortKey};

use super::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let card = theme::card_area(frame, area);
    let sort_label = match app.sort_key() {
        SortKey::Memory => "memory",
        SortKey::Name => "name",
        SortKey::Swap => "swap",
        SortKey::DiskPressure => "disk",
    };
    let direction = if app.descending() { "desc" } else { "asc" };
    let error = app.last_error();
    let error_color = if error.is_some() {
        theme::RED
    } else {
        theme::GREEN
    };

    let text = if app.has_pending_kill_confirmation() {
        Line::from(vec![
            theme::stat_value("Enter/y".to_string(), theme::RED),
            theme::muted(" confirm kill  "),
            theme::stat_value("n/Esc".to_string(), theme::GREEN),
            theme::muted(" cancel  "),
            theme::stat_value("q".to_string(), theme::CYAN),
            theme::muted(" quit  "),
            theme::stat_label("error:"),
            theme::stat_value(error.unwrap_or("none").to_string(), error_color),
        ])
    } else {
        Line::from(vec![
            theme::stat_value("q".to_string(), theme::CYAN),
            theme::muted(" quit  "),
            theme::stat_value("j/k".to_string(), theme::CYAN),
            theme::muted(" move  "),
            theme::stat_value("g/G".to_string(), theme::CYAN),
            theme::muted(" jump  "),
            theme::stat_value("Enter".to_string(), theme::RED),
            theme::muted(" kill  "),
            theme::stat_value("m".to_string(), theme::CYAN),
            theme::muted(" memory  "),
            theme::stat_value("n".to_string(), theme::CYAN),
            theme::muted(" name  "),
            theme::stat_value("z".to_string(), theme::CYAN),
            theme::muted(" swap  "),
            theme::stat_value("s".to_string(), theme::CYAN),
            theme::muted(" disk  "),
            theme::stat_value("r".to_string(), theme::CYAN),
            theme::muted(" refresh  "),
            theme::stat_label("sort:"),
            theme::stat_value(format!("{sort_label} {direction}"), theme::BLUE),
            Span::raw("  "),
            theme::stat_label("error:"),
            theme::stat_value(error.unwrap_or("none").to_string(), error_color),
            Span::raw("  "),
            theme::stat_label("press:"),
            theme::stat_value("low".to_string(), theme::GREEN),
            Span::raw(" "),
            theme::stat_value("warm".to_string(), theme::YELLOW),
            Span::raw(" "),
            theme::stat_value("high".to_string(), theme::ORANGE),
            Span::raw(" "),
            theme::stat_value("crit".to_string(), theme::RED),
        ])
    };

    let paragraph = Paragraph::new(text).block(theme::panel_block(
        theme::titled("Keys", theme::MAGENTA),
        theme::MAGENTA,
    ));
    frame.render_widget(paragraph, card);
}
