pub mod dashboard;
pub mod detail;
pub mod footer;
pub mod header;
pub mod meters;
pub mod panels;
pub mod process_table;
pub mod theme;

use ratatui::prelude::*;
use ratatui::{
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
};

use crate::app::{App, KillTarget};

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(theme::root_style()), area);
    let chrome = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });
    let layout = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(10),
        Constraint::Length(1),
        Constraint::Length(2),
    ])
    .split(chrome);

    header::render(frame, layout[0], app);
    dashboard::render(frame, layout[2], app);
    footer::render(frame, layout[4], app);

    if let Some(target) = app.kill_confirmation() {
        render_kill_confirmation(frame, area, target);
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_string();
    }

    let percent = (part as f64 / total as f64) * 100.0;
    format!("{percent:.1}%")
}

fn render_kill_confirmation(frame: &mut Frame, area: Rect, target: &KillTarget) {
    let popup_area = centered_rect(area, 56, 7);
    frame.render_widget(Clear, popup_area);

    let lines = vec![
        Line::from(vec![
            theme::stat_label("process: "),
            theme::stat_value(target.name().to_string(), theme::TEXT),
        ]),
        Line::from(vec![
            theme::stat_label("pid: "),
            theme::stat_value(target.pid().to_string(), theme::CYAN),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "Enter / y",
                Style::default().fg(theme::RED).add_modifier(Modifier::BOLD),
            ),
            theme::muted(" confirm kill    "),
            theme::stat_value("n / Esc".to_string(), theme::GREEN),
            theme::muted(" cancel"),
        ]),
    ];

    let popup = Paragraph::new(lines).block(theme::panel_block(
        theme::titled("Kill Process?", theme::RED),
        theme::RED,
    ));
    frame.render_widget(popup, popup_area);
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let popup_width = width.min(area.width.saturating_sub(2)).max(1);
    let popup_height = height.min(area.height.saturating_sub(2)).max(1);
    let x = area.x + (area.width.saturating_sub(popup_width)) / 2;
    let y = area.y + (area.height.saturating_sub(popup_height)) / 2;

    Rect::new(x, y, popup_width, popup_height)
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn format_bytes_uses_binary_steps_with_decimal_labels() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(5 * 1024 * 1024 * 1024), "5.0 GB");
    }
}
