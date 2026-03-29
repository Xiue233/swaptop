use ratatui::{
    prelude::*,
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    app::App,
    metrics::common::{PlatformProcessExt, ProcessSnapshot},
    state::sort,
};

use super::{format_bytes, theme};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let card = theme::card_area(frame, area);
    let lines = match app.selected_process() {
        Some(process) => build_lines(process, app),
        None => vec![
            Line::from(theme::muted("no process selected")),
            Line::from(""),
        ],
    };

    let widget = Paragraph::new(lines).block(theme::panel_block(
        theme::titled("Selection", theme::YELLOW),
        theme::YELLOW,
    ));
    frame.render_widget(widget, card);
}

fn build_lines(process: &ProcessSnapshot, app: &App) -> Vec<Line<'static>> {
    let mut lines = vec![
        stat_line("pid", process.pid.to_string(), theme::CYAN),
        stat_line("name", process.name.clone(), theme::TEXT),
    ];

    match &process.platform_ext {
        PlatformProcessExt::Linux(ext) => {
            lines.push(stat_line(
                "resident",
                format_bytes(process.memory.resident_bytes),
                theme::GREEN,
            ));
            lines.push(stat_line(
                "virtual",
                process
                    .memory
                    .virtual_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::BLUE,
            ));
            lines.push(stat_line(
                "vm swap",
                ext.vm_swap_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::MAGENTA,
            ));
            lines.push(stat_line(
                "pss",
                ext.pss_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::YELLOW,
            ));
            lines.push(stat_line(
                "swap pss",
                ext.swap_pss_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::ORANGE,
            ));
        }
        PlatformProcessExt::Macos(ext) => {
            lines.push(stat_line(
                "resident",
                format_bytes(process.memory.resident_bytes),
                theme::GREEN,
            ));
            lines.push(stat_line(
                "virtual",
                process
                    .memory
                    .virtual_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::BLUE,
            ));
            lines.push(stat_line(
                "footprint",
                ext.footprint_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::YELLOW,
            ));
        }
        PlatformProcessExt::Windows(ext) => {
            lines.push(stat_line(
                "working set",
                ext.working_set_bytes
                    .or(Some(process.memory.resident_bytes))
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::CYAN,
            ));
            lines.push(stat_line(
                "private",
                ext.private_usage_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::BLUE,
            ));
            lines.push(stat_line(
                "faults",
                ext.page_fault_count
                    .map(|count| count.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                theme::MAGENTA,
            ));
        }
        PlatformProcessExt::None => {
            lines.push(stat_line(
                "resident",
                format_bytes(process.memory.resident_bytes),
                theme::GREEN,
            ));
            lines.push(stat_line(
                "virtual",
                process
                    .memory
                    .virtual_bytes
                    .map(format_bytes)
                    .unwrap_or_else(|| "-".to_string()),
                theme::BLUE,
            ));
            lines.push(Line::from(vec![
                theme::stat_label("native metric: "),
                theme::muted("unavailable"),
            ]));
        }
    }

    if let PlatformProcessExt::Macos(ext) = &process.platform_ext {
        let pressure_context = sort::disk_pressure_context(app.processes(), app.system());
        lines.push(stat_line(
            "pageins",
            ext.pageins
                .map(|pageins| pageins.to_string())
                .unwrap_or_else(|| "-".to_string()),
            theme::MAGENTA,
        ));
        lines.push(stat_line(
            "pressure",
            format!(
                "{}%",
                sort::disk_pressure_percent(process, &pressure_context)
            ),
            theme::ORANGE,
        ));
    }

    lines
}

fn stat_line(label: &'static str, value: String, color: Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label}: "), Style::default().fg(theme::MUTED)),
        Span::styled(
            value,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ])
}
