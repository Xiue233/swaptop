use std::time::Instant;

use crate::metrics::common::{
    Capabilities, LinuxProcessExt, LinuxSystemExt, MacosProcessExt, MacosSystemExt, MemorySummary,
    PlatformKind, PlatformProcessExt, PlatformSystemExt, ProcessMemorySummary, ProcessSnapshot,
    SwapActivity, SwapSummary, SystemSnapshot, WindowsProcessExt, WindowsSystemExt,
};

use super::MetricsBackend;

pub struct MockBackend {
    platform: PlatformKind,
    tick: u64,
}

impl MockBackend {
    pub const fn new(platform: PlatformKind) -> Self {
        Self { platform, tick: 0 }
    }
}

impl MetricsBackend for MockBackend {
    fn platform(&self) -> PlatformKind {
        self.platform
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::for_platform(self.platform)
    }

    fn sample_system(&mut self) -> Result<SystemSnapshot, Box<dyn std::error::Error>> {
        self.tick += 1;

        let memory_total = gib(32);
        let memory_used = gib(10) + mib((self.tick as u64 * 192) % 4096);
        let swap_total = gib(8);
        let swap_used = mib((self.tick as u64 * 64) % 4096);

        Ok(SystemSnapshot {
            platform: self.platform,
            collected_at: Instant::now(),
            memory: MemorySummary {
                total_bytes: memory_total,
                used_bytes: memory_used,
                available_bytes: memory_total.saturating_sub(memory_used),
            },
            swap: Some(SwapSummary {
                total_bytes: swap_total,
                used_bytes: swap_used,
            }),
            activity: if self.capabilities().swap_activity {
                Some(SwapActivity {
                    in_per_sec: 12 + self.tick % 17,
                    out_per_sec: 6 + (self.tick * 2) % 13,
                })
            } else {
                None
            },
            platform_ext: match self.platform {
                PlatformKind::Linux => PlatformSystemExt::Linux(LinuxSystemExt {
                    swap_in_pages: Some(4_096 + self.tick * 17),
                    swap_out_pages: Some(2_048 + self.tick * 11),
                    disk_device_name: Some("nvme0n1".to_string()),
                    disk_total_read_bytes: Some(gib(640) + mib(self.tick * 72)),
                    disk_total_write_bytes: Some(gib(480) + mib(self.tick * 64)),
                    disk_read_bytes_per_sec: Some(mib(18) + mib((self.tick * 2) % 15)),
                    disk_write_bytes_per_sec: Some(mib(9) + mib((self.tick * 3) % 12)),
                }),
                PlatformKind::Macos => PlatformSystemExt::Macos(MacosSystemExt {
                    compressor_bytes: Some(gib(2) + mib(self.tick * 18)),
                    compression_bytes: Some(gib(8) + mib(self.tick * 121)),
                    decompression_bytes: Some(gib(6) + mib(self.tick * 97)),
                    pagein_bytes: Some(mib(512) + mib(self.tick * 11)),
                    pageout_bytes: Some(mib(64) + mib(self.tick * 7)),
                    swapin_bytes: Some(mib(128) + mib(self.tick * 5)),
                    swapout_bytes: Some(mib(96) + mib(self.tick * 4)),
                    disk_total_read_bytes: Some(gib(520) + mib(self.tick * 96)),
                    disk_total_write_bytes: Some(gib(410) + mib(self.tick * 88)),
                    disk_read_bytes_per_sec: Some(mib(24) + mib((self.tick * 3) % 21)),
                    disk_write_bytes_per_sec: Some(mib(10) + mib((self.tick * 2) % 14)),
                    disk_life_used_percent: Some(1),
                    disk_life_remaining_percent: Some(99),
                    disk_smart_status: Some("Verified".to_string()),
                }),
                PlatformKind::Windows => PlatformSystemExt::Windows(WindowsSystemExt {
                    commit_limit_bytes: Some(gib(40)),
                    commit_total_bytes: Some(gib(18) + mib((self.tick * 45) % 512)),
                    commit_available_bytes: Some(gib(22) - mib((self.tick * 21) % 256)),
                    commit_peak_bytes: Some(gib(26) + mib((self.tick * 39) % 768)),
                    disk_total_read_bytes: Some(gib(980) + mib(self.tick * 84)),
                    disk_total_write_bytes: Some(gib(760) + mib(self.tick * 70)),
                    disk_read_bytes_per_sec: Some(mib(22) + mib((self.tick * 4) % 19)),
                    disk_write_bytes_per_sec: Some(mib(11) + mib((self.tick * 3) % 16)),
                }),
            },
        })
    }

    fn sample_processes(&mut self) -> Result<Vec<ProcessSnapshot>, Box<dyn std::error::Error>> {
        let amplitude = mib(96);
        let process_names = [
            "Firefox",
            "Docker Desktop",
            "rust-analyzer",
            "Postgres",
            "Code",
            "Slack",
            "Terminal",
        ];

        let processes = process_names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let pid = 1_000 + index as u32 * 17;
                let baseline = gib(1) + mib((index as u64 + 1) * 420);
                let delta = ((self.tick + index as u64 * 3) % 7) * (amplitude / 6);
                let resident = baseline + delta;
                let swap_bytes = if self.capabilities().per_process_swap {
                    Some(mib((index as u64 * 40 + self.tick * 9) % 700))
                } else {
                    None
                };

                ProcessSnapshot {
                    pid,
                    name: (*name).to_string(),
                    memory: ProcessMemorySummary {
                        resident_bytes: resident,
                        virtual_bytes: Some(resident + gib(1)),
                        swap_bytes,
                    },
                    platform_ext: match self.platform {
                        PlatformKind::Linux => PlatformProcessExt::Linux(LinuxProcessExt {
                            vm_swap_bytes: swap_bytes,
                            pss_bytes: Some(resident.saturating_sub(mib(96))),
                            swap_pss_bytes: swap_bytes.map(|bytes| bytes / 2),
                        }),
                        PlatformKind::Macos => PlatformProcessExt::Macos(MacosProcessExt {
                            footprint_bytes: Some(resident + mib(128)),
                            pageins: Some(240 + self.tick * 3 + index as u64 * 17),
                        }),
                        PlatformKind::Windows => PlatformProcessExt::Windows(WindowsProcessExt {
                            working_set_bytes: Some(resident),
                            private_usage_bytes: Some(resident + mib(96)),
                            page_fault_count: Some(800 + self.tick as u32 * 7 + index as u32 * 31),
                        }),
                    },
                }
            })
            .collect();

        Ok(processes)
    }
}

const fn mib(value: u64) -> u64 {
    value * 1024 * 1024
}

const fn gib(value: u64) -> u64 {
    mib(value * 1024)
}
