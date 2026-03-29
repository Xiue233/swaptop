use ratatui::{prelude::*, text::Line, widgets::Paragraph};

use crate::{app::App, metrics::common::PlatformSystemExt};

use super::super::{
    format_bytes, format_percent,
    meters::{self, MeterRow},
    theme,
};

pub fn render_memory(frame: &mut Frame, area: Rect, app: &App) {
    let Some(system) = app.system() else {
        render_empty(frame, area, "mem".to_string(), theme::GREEN);
        return;
    };

    let used_ratio = ratio(system.memory.used_bytes, system.memory.total_bytes);
    let available_ratio = ratio(system.memory.available_bytes, system.memory.total_bytes);

    let mut rows = vec![
        MeterRow::plain(
            "Total",
            format_bytes(system.memory.total_bytes),
            theme::TEXT,
        ),
        MeterRow::meter(
            "Used",
            format_bytes(system.memory.used_bytes),
            format_percent(system.memory.used_bytes, system.memory.total_bytes),
            used_ratio,
            theme::severity_color(used_ratio),
        ),
        MeterRow::meter(
            "Available",
            format_bytes(system.memory.available_bytes),
            format_percent(system.memory.available_bytes, system.memory.total_bytes),
            available_ratio,
            theme::CYAN,
        ),
    ];

    if let PlatformSystemExt::Macos(ext) = &system.platform_ext {
        let compressed = ext.compressor_bytes.unwrap_or_default();
        rows.push(MeterRow::meter(
            "Compressed",
            format_bytes(compressed),
            format_percent(compressed, system.memory.total_bytes),
            ratio(compressed, system.memory.total_bytes),
            theme::MAGENTA,
        ));
    }

    meters::render_panel(frame, area, "mem".to_string(), theme::GREEN, &rows);
}

pub fn render_swap(frame: &mut Frame, area: Rect, app: &App) {
    let Some(system) = app.system() else {
        render_empty(frame, area, swap_title(app.platform()), theme::MAGENTA);
        return;
    };

    let title = swap_title(system.platform);
    let rows = match system.swap.as_ref() {
        Some(swap) if swap.total_bytes == 0 && swap.used_bytes == 0 => vec![
            MeterRow::plain(
                swap_used_label(system.platform),
                "0 B".to_string(),
                theme::GREEN,
            ),
            MeterRow::plain("Mode", "on demand".to_string(), theme::CYAN),
        ],
        Some(swap) => {
            let used_ratio = ratio(swap.used_bytes, swap.total_bytes);
            vec![
                MeterRow::meter(
                    swap_used_label(system.platform),
                    format_bytes(swap.used_bytes),
                    format_percent(swap.used_bytes, swap.total_bytes),
                    used_ratio,
                    theme::severity_color(used_ratio),
                ),
                MeterRow::plain(
                    swap_total_label(system.platform),
                    format_bytes(swap.total_bytes),
                    theme::TEXT,
                ),
            ]
        }
        None => vec![MeterRow::plain(
            "State",
            "unsupported".to_string(),
            theme::MUTED,
        )],
    };

    meters::render_panel(frame, area, title, theme::MAGENTA, &rows);
}

pub fn render_activity(frame: &mut Frame, area: Rect, app: &App) {
    let Some(system) = app.system() else {
        render_empty(frame, area, "activity".to_string(), theme::BLUE);
        return;
    };

    let (in_label, out_label) = activity_labels(system.platform);
    let rows = match system.activity.as_ref() {
        Some(activity) => vec![
            MeterRow::plain(in_label, format!("{} /s", activity.in_per_sec), theme::BLUE),
            MeterRow::plain(
                out_label,
                format!("{} /s", activity.out_per_sec),
                theme::CYAN,
            ),
        ],
        None => vec![MeterRow::plain(
            "State",
            "unsupported".to_string(),
            theme::MUTED,
        )],
    };

    meters::render_panel(frame, area, "activity".to_string(), theme::BLUE, &rows);
}

pub fn render_disk(frame: &mut Frame, area: Rect, app: &App) {
    let Some(system) = app.system() else {
        render_empty(frame, area, "disk".to_string(), theme::ORANGE);
        return;
    };

    let rows = match &system.platform_ext {
        PlatformSystemExt::Linux(ext) => vec![
            MeterRow::plain(
                "device",
                ext.disk_device_name
                    .clone()
                    .unwrap_or_else(|| "-".to_string()),
                theme::TEXT,
            ),
            MeterRow::plain(
                "read /s",
                format_rate(ext.disk_read_bytes_per_sec),
                theme::BLUE,
            ),
            MeterRow::plain(
                "write /s",
                format_rate(ext.disk_write_bytes_per_sec),
                theme::CYAN,
            ),
            MeterRow::plain(
                "total read",
                format_optional_bytes(ext.disk_total_read_bytes),
                theme::TEXT,
            ),
            MeterRow::plain(
                "total write",
                format_optional_bytes(ext.disk_total_write_bytes),
                theme::TEXT,
            ),
        ],
        PlatformSystemExt::Macos(ext) => vec![
            MeterRow::plain(
                "read /s",
                format_rate(ext.disk_read_bytes_per_sec),
                theme::BLUE,
            ),
            MeterRow::plain(
                "write /s",
                format_rate(ext.disk_write_bytes_per_sec),
                theme::CYAN,
            ),
            MeterRow::plain(
                "total read",
                format_optional_bytes(ext.disk_total_read_bytes),
                theme::TEXT,
            ),
            MeterRow::plain(
                "total write",
                format_optional_bytes(ext.disk_total_write_bytes),
                theme::TEXT,
            ),
            MeterRow::plain(
                "ssd life",
                format_disk_life(
                    ext.disk_life_remaining_percent,
                    ext.disk_life_used_percent,
                    ext.disk_smart_status.as_deref(),
                ),
                disk_life_color(ext.disk_life_used_percent, ext.disk_smart_status.as_deref()),
            ),
        ],
        PlatformSystemExt::Windows(ext) => vec![
            MeterRow::plain("scope", "system".to_string(), theme::TEXT),
            MeterRow::plain(
                "read /s",
                format_rate(ext.disk_read_bytes_per_sec),
                theme::BLUE,
            ),
            MeterRow::plain(
                "write /s",
                format_rate(ext.disk_write_bytes_per_sec),
                theme::CYAN,
            ),
            MeterRow::plain(
                "total read",
                format_optional_bytes(ext.disk_total_read_bytes),
                theme::TEXT,
            ),
            MeterRow::plain(
                "total write",
                format_optional_bytes(ext.disk_total_write_bytes),
                theme::TEXT,
            ),
        ],
        _ => vec![MeterRow::plain(
            "State",
            "unsupported".to_string(),
            theme::MUTED,
        )],
    };

    meters::render_panel(frame, area, "disk".to_string(), theme::ORANGE, &rows);
}

pub fn render_native(frame: &mut Frame, area: Rect, app: &App) {
    let Some(system) = app.system() else {
        render_empty(
            frame,
            area,
            format!("native {}", app.platform()),
            theme::YELLOW,
        );
        return;
    };

    let native_title = format!("native {}", system.platform);
    match &system.platform_ext {
        PlatformSystemExt::Macos(ext) => {
            let rows = vec![
                MeterRow::meter(
                    "compressor",
                    format_bytes(ext.compressor_bytes.unwrap_or_default()),
                    format_percent(
                        ext.compressor_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    ratio(
                        ext.compressor_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    theme::GREEN,
                ),
                MeterRow::meter(
                    "compressions",
                    format_bytes(ext.compression_bytes.unwrap_or_default()),
                    format_percent(
                        ext.compression_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    ratio(
                        ext.compression_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    )
                    .min(1.0),
                    theme::MAGENTA,
                ),
                MeterRow::meter(
                    "decompress",
                    format_bytes(ext.decompression_bytes.unwrap_or_default()),
                    format_percent(
                        ext.decompression_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    ratio(
                        ext.decompression_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    )
                    .min(1.0),
                    theme::CYAN,
                ),
                MeterRow::meter(
                    "swapins",
                    format_bytes(ext.swapin_bytes.unwrap_or_default()),
                    format_percent(
                        ext.swapin_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    ratio(
                        ext.swapin_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    )
                    .min(1.0),
                    theme::BLUE,
                ),
                MeterRow::meter(
                    "swapouts",
                    format_bytes(ext.swapout_bytes.unwrap_or_default()),
                    format_percent(
                        ext.swapout_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    ),
                    ratio(
                        ext.swapout_bytes.unwrap_or_default(),
                        system.memory.total_bytes,
                    )
                    .min(1.0),
                    theme::YELLOW,
                ),
            ];
            meters::render_panel(frame, area, native_title, theme::YELLOW, &rows);
        }
        PlatformSystemExt::Linux(ext) => {
            let rows = vec![
                MeterRow::plain(
                    "swap in",
                    ext.swap_in_pages.unwrap_or_default().to_string(),
                    theme::BLUE,
                ),
                MeterRow::plain(
                    "swap out",
                    ext.swap_out_pages.unwrap_or_default().to_string(),
                    theme::CYAN,
                ),
            ];
            meters::render_panel(frame, area, native_title, theme::YELLOW, &rows);
        }
        PlatformSystemExt::Windows(ext) => {
            let rows = vec![
                MeterRow::meter(
                    "commit used",
                    format_optional_bytes(ext.commit_total_bytes),
                    match (ext.commit_total_bytes, ext.commit_limit_bytes) {
                        (Some(total), Some(limit)) => format_percent(total, limit),
                        _ => "-".to_string(),
                    },
                    match (ext.commit_total_bytes, ext.commit_limit_bytes) {
                        (Some(total), Some(limit)) => ratio(total, limit),
                        _ => 0.0,
                    },
                    theme::BLUE,
                ),
                MeterRow::plain(
                    "commit limit",
                    format_optional_bytes(ext.commit_limit_bytes),
                    theme::CYAN,
                ),
                MeterRow::plain(
                    "headroom",
                    format_optional_bytes(ext.commit_available_bytes),
                    theme::GREEN,
                ),
                MeterRow::plain(
                    "commit peak",
                    format_optional_bytes(ext.commit_peak_bytes),
                    theme::YELLOW,
                ),
            ];
            meters::render_panel(frame, area, native_title, theme::YELLOW, &rows);
        }
        PlatformSystemExt::None => render_empty(frame, area, native_title, theme::YELLOW),
    }
}

fn render_empty(frame: &mut Frame, area: Rect, title: String, accent: Color) {
    let card = theme::card_area(frame, area);
    let empty = Paragraph::new(Line::from(theme::muted("waiting for metrics")))
        .block(theme::panel_block(Line::from(title), accent));
    frame.render_widget(empty, card);
}

fn activity_labels(platform: crate::metrics::common::PlatformKind) -> (&'static str, &'static str) {
    match platform {
        crate::metrics::common::PlatformKind::Macos => ("swap in", "swap out"),
        _ => ("swap in", "swap out"),
    }
}

fn swap_title(platform: crate::metrics::common::PlatformKind) -> String {
    match platform {
        crate::metrics::common::PlatformKind::Windows => "commit".to_string(),
        _ => "swap".to_string(),
    }
}

fn swap_used_label(platform: crate::metrics::common::PlatformKind) -> &'static str {
    match platform {
        crate::metrics::common::PlatformKind::Windows => "Used",
        _ => "Used",
    }
}

fn swap_total_label(platform: crate::metrics::common::PlatformKind) -> &'static str {
    match platform {
        crate::metrics::common::PlatformKind::Windows => "Limit",
        _ => "Total",
    }
}

fn ratio(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn format_rate(bytes_per_sec: Option<u64>) -> String {
    bytes_per_sec
        .map(|bytes| format!("{}/s", format_bytes(bytes)))
        .unwrap_or_else(|| "-".to_string())
}

fn format_optional_bytes(bytes: Option<u64>) -> String {
    bytes.map(format_bytes).unwrap_or_else(|| "-".to_string())
}

fn format_disk_life(
    life_remaining_percent: Option<u8>,
    life_used_percent: Option<u8>,
    smart_status: Option<&str>,
) -> String {
    let mut parts = Vec::new();

    if let Some(status) = smart_status {
        parts.push(status.to_string());
    }
    if let Some(remaining) = life_remaining_percent {
        parts.push(format!("{remaining}% left"));
    }
    if let Some(used) = life_used_percent {
        parts.push(format!("{used}% used"));
    }

    if parts.is_empty() {
        "-".to_string()
    } else {
        parts.join("  ")
    }
}

fn disk_life_color(life_used_percent: Option<u8>, smart_status: Option<&str>) -> Color {
    match smart_status {
        Some(status) if !status.eq_ignore_ascii_case("verified") => theme::RED,
        _ => match life_used_percent {
            Some(used) if used >= 95 => theme::RED,
            Some(used) if used >= 80 => theme::ORANGE,
            Some(used) if used >= 60 => theme::YELLOW,
            Some(_) => theme::GREEN,
            None => theme::MUTED,
        },
    }
}
