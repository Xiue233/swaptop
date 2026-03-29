use std::{fmt, time::Instant};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    Linux,
    Macos,
    Windows,
}

impl PlatformKind {
    pub const fn current() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::Linux
        }
        #[cfg(target_os = "macos")]
        {
            Self::Macos
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
    }
}

impl fmt::Display for PlatformKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Linux => formatter.write_str("Linux"),
            Self::Macos => formatter.write_str("macOS"),
            Self::Windows => formatter.write_str("Windows"),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetricAvailability<T> {
    Supported(T),
    Unsupported,
    Unavailable,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    pub per_process_swap: bool,
    pub system_swap_usage: bool,
    pub swap_activity: bool,
    pub memory_compression: bool,
    pub footprint_metric: bool,
    pub working_set_metric: bool,
}

impl Capabilities {
    pub const fn for_platform(platform: PlatformKind) -> Self {
        match platform {
            PlatformKind::Linux => Self {
                per_process_swap: true,
                system_swap_usage: true,
                swap_activity: true,
                memory_compression: false,
                footprint_metric: false,
                working_set_metric: false,
            },
            PlatformKind::Macos => Self {
                per_process_swap: false,
                system_swap_usage: true,
                swap_activity: true,
                memory_compression: true,
                footprint_metric: true,
                working_set_metric: false,
            },
            PlatformKind::Windows => Self {
                per_process_swap: false,
                system_swap_usage: true,
                swap_activity: false,
                memory_compression: false,
                footprint_metric: false,
                working_set_metric: true,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct MemorySummary {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct SwapSummary {
    pub total_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct SwapActivity {
    pub in_per_sec: u64,
    pub out_per_sec: u64,
}

#[derive(Debug, Clone)]
pub struct ProcessMemorySummary {
    pub resident_bytes: u64,
    pub virtual_bytes: Option<u64>,
    pub swap_bytes: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct SystemSnapshot {
    pub platform: PlatformKind,
    pub collected_at: Instant,
    pub memory: MemorySummary,
    pub swap: Option<SwapSummary>,
    pub activity: Option<SwapActivity>,
    pub platform_ext: PlatformSystemExt,
}

#[derive(Debug, Clone)]
pub struct ProcessSnapshot {
    pub pid: u32,
    pub name: String,
    pub memory: ProcessMemorySummary,
    pub platform_ext: PlatformProcessExt,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum PlatformSystemExt {
    Linux(LinuxSystemExt),
    Macos(MacosSystemExt),
    Windows(WindowsSystemExt),
    None,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum PlatformProcessExt {
    Linux(LinuxProcessExt),
    Macos(MacosProcessExt),
    Windows(WindowsProcessExt),
    None,
}

#[derive(Debug, Clone)]
pub struct LinuxSystemExt {
    pub swap_in_pages: Option<u64>,
    pub swap_out_pages: Option<u64>,
    pub disk_device_name: Option<String>,
    pub disk_total_read_bytes: Option<u64>,
    pub disk_total_write_bytes: Option<u64>,
    pub disk_read_bytes_per_sec: Option<u64>,
    pub disk_write_bytes_per_sec: Option<u64>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct MacosSystemExt {
    pub compressor_bytes: Option<u64>,
    pub compression_bytes: Option<u64>,
    pub decompression_bytes: Option<u64>,
    pub pagein_bytes: Option<u64>,
    pub pageout_bytes: Option<u64>,
    pub swapin_bytes: Option<u64>,
    pub swapout_bytes: Option<u64>,
    pub disk_total_read_bytes: Option<u64>,
    pub disk_total_write_bytes: Option<u64>,
    pub disk_read_bytes_per_sec: Option<u64>,
    pub disk_write_bytes_per_sec: Option<u64>,
    pub disk_life_used_percent: Option<u8>,
    pub disk_life_remaining_percent: Option<u8>,
    pub disk_smart_status: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WindowsSystemExt {
    pub commit_limit_bytes: Option<u64>,
    pub commit_total_bytes: Option<u64>,
    pub commit_available_bytes: Option<u64>,
    pub commit_peak_bytes: Option<u64>,
    pub disk_total_read_bytes: Option<u64>,
    pub disk_total_write_bytes: Option<u64>,
    pub disk_read_bytes_per_sec: Option<u64>,
    pub disk_write_bytes_per_sec: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct LinuxProcessExt {
    pub vm_swap_bytes: Option<u64>,
    pub pss_bytes: Option<u64>,
    pub swap_pss_bytes: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct MacosProcessExt {
    pub footprint_bytes: Option<u64>,
    pub pageins: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct WindowsProcessExt {
    pub working_set_bytes: Option<u64>,
    pub private_usage_bytes: Option<u64>,
    pub page_fault_count: Option<u32>,
}
