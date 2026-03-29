use ratatui::{
    prelude::*,
    style::{Modifier, Style},
    text::Span,
    widgets::{Cell, Row, Table, TableState},
};

use crate::{
    app::App,
    metrics::common::{PlatformKind, PlatformProcessExt},
    state::sort,
};

use super::{format_bytes, theme};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let card = theme::card_area(frame, area);
    let show_swap = app.capabilities().per_process_swap;
    let show_footprint = app.capabilities().footprint_metric;
    let show_working_set = app.capabilities().working_set_metric;
    let show_pressure = app.platform() == PlatformKind::Macos && show_footprint;
    let pressure_context =
        show_pressure.then(|| sort::disk_pressure_context(app.processes(), app.system()));

    let header = if show_swap {
        Row::new(vec!["PID", "Process", "Resident", "Virtual", "VmSwap"])
    } else if show_pressure {
        Row::new(vec![
            "PID",
            "Process",
            "Resident",
            "Press",
            "Footprint",
            "Virtual",
        ])
    } else if show_working_set {
        Row::new(vec!["PID", "Process", "Working Set", "Private"])
    } else if show_footprint {
        Row::new(vec!["PID", "Process", "Resident", "Footprint", "Virtual"])
    } else {
        Row::new(vec!["PID", "Process", "Resident", "Virtual"])
    }
    .style(
        Style::default()
            .fg(theme::CYAN)
            .bg(theme::PANEL_BG)
            .add_modifier(Modifier::BOLD),
    );

    let rows = app.processes().iter().enumerate().map(|(index, process)| {
        let resident_color = usage_tint(process.memory.resident_bytes, app);
        let row_style = if index % 2 == 0 {
            Style::default().bg(theme::PANEL_BG)
        } else {
            Style::default().bg(theme::PANEL_ALT)
        };
        let mut cells = vec![
            Cell::from(process.pid.to_string()).style(Style::default().fg(theme::MUTED)),
            Cell::from(process.name.clone()).style(Style::default().fg(theme::TEXT)),
        ];
        if show_swap {
            cells.push(
                Cell::from(format_bytes(process.memory.resident_bytes)).style(
                    Style::default()
                        .fg(resident_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            cells.push(
                Cell::from(
                    process
                        .memory
                        .virtual_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::BLUE)),
            );
            cells.push(
                Cell::from(
                    process
                        .memory
                        .swap_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::MAGENTA)),
            );
        } else if show_working_set {
            let (working_set, private_usage) = match &process.platform_ext {
                PlatformProcessExt::Windows(ext) => (
                    ext.working_set_bytes
                        .unwrap_or(process.memory.resident_bytes),
                    ext.private_usage_bytes,
                ),
                _ => (process.memory.resident_bytes, None),
            };
            cells.push(
                Cell::from(format_bytes(working_set)).style(
                    Style::default()
                        .fg(resident_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            cells.push(
                Cell::from(
                    private_usage
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::BLUE)),
            );
        } else if let Some(context) = pressure_context.as_ref() {
            cells.push(
                Cell::from(format_bytes(process.memory.resident_bytes)).style(
                    Style::default()
                        .fg(resident_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            let pressure = sort::disk_pressure_percent(process, context);
            cells.insert(
                3,
                Cell::from(format!("{pressure:>3}%")).style(
                    Style::default()
                        .fg(theme::severity_color(f64::from(pressure) / 100.0))
                        .add_modifier(Modifier::BOLD),
                ),
            );

            let footprint = match &process.platform_ext {
                PlatformProcessExt::Macos(ext) => ext.footprint_bytes,
                _ => None,
            };

            cells.insert(
                4,
                Cell::from(
                    footprint
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::YELLOW)),
            );
            cells.push(
                Cell::from(
                    process
                        .memory
                        .virtual_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::BLUE)),
            );
        } else if show_footprint {
            cells.push(
                Cell::from(format_bytes(process.memory.resident_bytes)).style(
                    Style::default()
                        .fg(resident_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            let footprint = match &process.platform_ext {
                PlatformProcessExt::Macos(ext) => ext.footprint_bytes,
                _ => None,
            };

            cells.insert(
                3,
                Cell::from(
                    footprint
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::YELLOW)),
            );
            cells.push(
                Cell::from(
                    process
                        .memory
                        .virtual_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::BLUE)),
            );
        } else {
            cells.push(
                Cell::from(format_bytes(process.memory.resident_bytes)).style(
                    Style::default()
                        .fg(resident_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            cells.push(
                Cell::from(
                    process
                        .memory
                        .virtual_bytes
                        .map(format_bytes)
                        .unwrap_or_else(|| "-".to_string()),
                )
                .style(Style::default().fg(theme::BLUE)),
            );
        }
        Row::new(cells).style(row_style)
    });

    let widths = if show_swap {
        vec![
            Constraint::Length(8),
            Constraint::Percentage(36),
            Constraint::Length(14),
            Constraint::Length(14),
            Constraint::Length(14),
        ]
    } else if show_working_set {
        vec![
            Constraint::Length(8),
            Constraint::Percentage(46),
            Constraint::Length(16),
            Constraint::Length(16),
        ]
    } else if show_pressure {
        vec![
            Constraint::Length(8),
            Constraint::Percentage(28),
            Constraint::Length(14),
            Constraint::Length(8),
            Constraint::Length(14),
            Constraint::Length(14),
        ]
    } else if show_footprint {
        vec![
            Constraint::Length(8),
            Constraint::Percentage(34),
            Constraint::Length(14),
            Constraint::Length(14),
            Constraint::Length(14),
        ]
    } else {
        vec![
            Constraint::Length(8),
            Constraint::Percentage(44),
            Constraint::Length(14),
            Constraint::Length(14),
        ]
    };

    let table = Table::new(rows, widths)
        .header(header)
        .block(theme::panel_block(
            theme::titled("proc", theme::GREEN),
            theme::GREEN,
        ))
        .row_highlight_style(
            Style::default()
                .fg(theme::BG)
                .bg(theme::GREEN)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol(Span::styled(
            ">> ",
            Style::default()
                .fg(theme::GREEN)
                .bg(theme::PANEL_BG)
                .add_modifier(Modifier::BOLD),
        ));

    let mut state = TableState::default();
    state.select(app.selected_index());
    frame.render_stateful_widget(table, card, &mut state);
}

fn usage_tint(resident_bytes: u64, app: &App) -> Color {
    let total = app
        .system()
        .map(|system| system.memory.total_bytes)
        .unwrap_or_default();
    if total == 0 {
        return theme::TEXT;
    }

    theme::severity_color(resident_bytes as f64 / total as f64)
}
