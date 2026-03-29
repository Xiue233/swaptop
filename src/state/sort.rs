use std::cmp::Ordering;

use crate::metrics::common::{PlatformKind, PlatformProcessExt, ProcessSnapshot, SystemSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Memory,
    Name,
    Swap,
    DiskPressure,
}

pub fn sort_processes(
    processes: &mut [ProcessSnapshot],
    key: SortKey,
    descending: bool,
    system: Option<&SystemSnapshot>,
) {
    let disk_context = disk_pressure_context(processes, system);
    processes.sort_by(|left, right| compare_processes(left, right, key, descending, &disk_context));
}

pub fn disk_pressure_context(
    processes: &[ProcessSnapshot],
    system: Option<&SystemSnapshot>,
) -> DiskPressureContext {
    DiskPressureContext::new(processes, system)
}

pub fn disk_pressure_percent(process: &ProcessSnapshot, context: &DiskPressureContext) -> u8 {
    (disk_pressure_score(process, context) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8
}

fn compare_processes(
    left: &ProcessSnapshot,
    right: &ProcessSnapshot,
    key: SortKey,
    descending: bool,
    disk_context: &DiskPressureContext,
) -> Ordering {
    let ordering = match key {
        SortKey::Memory => left
            .memory
            .resident_bytes
            .cmp(&right.memory.resident_bytes)
            .then_with(|| left.name.cmp(&right.name)),
        SortKey::Name => left
            .name
            .cmp(&right.name)
            .then_with(|| left.memory.resident_bytes.cmp(&right.memory.resident_bytes)),
        SortKey::Swap => compare_optional_bytes(
            left.memory.swap_bytes,
            right.memory.swap_bytes,
            &left.name,
            &right.name,
        ),
        SortKey::DiskPressure => compare_disk_pressure(left, right, disk_context),
    };

    if descending {
        ordering.reverse()
    } else {
        ordering
    }
}

fn compare_optional_bytes(
    left: Option<u64>,
    right: Option<u64>,
    left_name: &str,
    right_name: &str,
) -> Ordering {
    left.unwrap_or_default()
        .cmp(&right.unwrap_or_default())
        .then_with(|| left.is_some().cmp(&right.is_some()))
        .then_with(|| left_name.cmp(right_name))
}

fn compare_disk_pressure(
    left: &ProcessSnapshot,
    right: &ProcessSnapshot,
    context: &DiskPressureContext,
) -> Ordering {
    disk_pressure_score(left, context)
        .total_cmp(&disk_pressure_score(right, context))
        .then_with(|| {
            macos_footprint_bytes(left)
                .cmp(&macos_footprint_bytes(right))
                .then_with(|| left.memory.resident_bytes.cmp(&right.memory.resident_bytes))
                .then_with(|| left.name.cmp(&right.name))
        })
}

fn disk_pressure_score(process: &ProcessSnapshot, context: &DiskPressureContext) -> f64 {
    let footprint_score =
        normalized_u64(macos_footprint_bytes(process), context.max_footprint_bytes);
    let pagein_score = normalized_u64(macos_pageins(process), context.max_pageins);
    let pagein_weight = (0.25 + context.swap_pressure).clamp(0.25, 0.60);
    let footprint_weight = 1.0 - pagein_weight;

    (footprint_score * footprint_weight) + (pagein_score * pagein_weight)
}

fn normalized_u64(value: u64, max: u64) -> f64 {
    if max == 0 {
        0.0
    } else {
        value as f64 / max as f64
    }
}

fn macos_footprint_bytes(process: &ProcessSnapshot) -> u64 {
    match &process.platform_ext {
        PlatformProcessExt::Macos(ext) => {
            ext.footprint_bytes.unwrap_or(process.memory.resident_bytes)
        }
        _ => process.memory.resident_bytes,
    }
}

fn macos_pageins(process: &ProcessSnapshot) -> u64 {
    match &process.platform_ext {
        PlatformProcessExt::Macos(ext) => ext.pageins.unwrap_or_default(),
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DiskPressureContext {
    max_footprint_bytes: u64,
    max_pageins: u64,
    swap_pressure: f64,
}

impl DiskPressureContext {
    fn new(processes: &[ProcessSnapshot], system: Option<&SystemSnapshot>) -> Self {
        let max_footprint_bytes = processes
            .iter()
            .map(macos_footprint_bytes)
            .max()
            .unwrap_or_default();
        let max_pageins = processes
            .iter()
            .map(macos_pageins)
            .max()
            .unwrap_or_default();
        let swap_pressure = system
            .filter(|system| system.platform == PlatformKind::Macos)
            .map(|system| {
                let swapout_rate = system
                    .activity
                    .as_ref()
                    .map(|activity| activity.out_per_sec)
                    .unwrap_or_default();
                let swap_used_ratio = system
                    .swap
                    .as_ref()
                    .map(|swap| {
                        if swap.total_bytes == 0 {
                            0.0
                        } else {
                            swap.used_bytes as f64 / swap.total_bytes as f64
                        }
                    })
                    .unwrap_or_default();

                ((swapout_rate as f64 / 32.0).clamp(0.0, 1.0) * 0.30)
                    + (swap_used_ratio.clamp(0.0, 1.0) * 0.20)
            })
            .unwrap_or_default();

        Self {
            max_footprint_bytes,
            max_pageins,
            swap_pressure,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use crate::metrics::common::{
        MacosProcessExt, MemorySummary, PlatformKind, PlatformProcessExt, PlatformSystemExt,
        ProcessMemorySummary, ProcessSnapshot, SwapActivity, SwapSummary, SystemSnapshot,
    };

    use super::{SortKey, sort_processes};

    #[test]
    fn sorts_by_memory_descending() {
        let mut processes = vec![process("b", 32), process("a", 128), process("c", 64)];
        sort_processes(&mut processes, SortKey::Memory, true, None);
        let names: Vec<_> = processes
            .iter()
            .map(|process| process.name.as_str())
            .collect();
        assert_eq!(names, vec!["a", "c", "b"]);
    }

    #[test]
    fn sorts_by_name_ascending() {
        let mut processes = vec![process("z", 1), process("a", 3), process("m", 2)];
        sort_processes(&mut processes, SortKey::Name, false, None);
        let names: Vec<_> = processes
            .iter()
            .map(|process| process.name.as_str())
            .collect();
        assert_eq!(names, vec!["a", "m", "z"]);
    }

    #[test]
    fn sorts_by_swap_descending() {
        let mut processes = vec![
            process_with_swap("gamma", 64, Some(32)),
            process_with_swap("alpha", 128, Some(256)),
            process_with_swap("beta", 96, None),
        ];

        sort_processes(&mut processes, SortKey::Swap, true, None);
        let names: Vec<_> = processes
            .iter()
            .map(|process| process.name.as_str())
            .collect();
        assert_eq!(names, vec!["alpha", "gamma", "beta"]);
    }

    #[test]
    fn sorts_by_disk_pressure_for_macos() {
        let mut processes = vec![
            macos_process("Browser", 700, 1200, 18),
            macos_process("Editor", 900, 900, 3),
            macos_process("Simulator", 850, 1500, 12),
        ];

        sort_processes(
            &mut processes,
            SortKey::DiskPressure,
            true,
            Some(&macos_system()),
        );

        let names: Vec<_> = processes
            .iter()
            .map(|process| process.name.as_str())
            .collect();
        assert_eq!(names, vec!["Browser", "Simulator", "Editor"]);
    }

    fn process(name: &str, resident_bytes: u64) -> ProcessSnapshot {
        ProcessSnapshot {
            pid: resident_bytes as u32,
            name: name.to_string(),
            memory: ProcessMemorySummary {
                resident_bytes,
                virtual_bytes: None,
                swap_bytes: None,
            },
            platform_ext: PlatformProcessExt::None,
        }
    }

    fn process_with_swap(
        name: &str,
        resident_bytes: u64,
        swap_bytes: Option<u64>,
    ) -> ProcessSnapshot {
        ProcessSnapshot {
            pid: resident_bytes as u32,
            name: name.to_string(),
            memory: ProcessMemorySummary {
                resident_bytes,
                virtual_bytes: None,
                swap_bytes,
            },
            platform_ext: PlatformProcessExt::None,
        }
    }

    fn macos_process(
        name: &str,
        resident_bytes: u64,
        footprint_bytes: u64,
        pageins: u64,
    ) -> ProcessSnapshot {
        ProcessSnapshot {
            pid: resident_bytes as u32,
            name: name.to_string(),
            memory: ProcessMemorySummary {
                resident_bytes,
                virtual_bytes: None,
                swap_bytes: None,
            },
            platform_ext: PlatformProcessExt::Macos(MacosProcessExt {
                footprint_bytes: Some(footprint_bytes),
                pageins: Some(pageins),
            }),
        }
    }

    fn macos_system() -> SystemSnapshot {
        SystemSnapshot {
            platform: PlatformKind::Macos,
            collected_at: Instant::now(),
            memory: MemorySummary {
                total_bytes: 1_000,
                used_bytes: 700,
                available_bytes: 300,
            },
            swap: Some(SwapSummary {
                total_bytes: 100,
                used_bytes: 40,
            }),
            activity: Some(SwapActivity {
                in_per_sec: 2,
                out_per_sec: 16,
            }),
            platform_ext: PlatformSystemExt::None,
        }
    }
}
