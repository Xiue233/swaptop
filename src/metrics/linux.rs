#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::{collections::HashMap, error::Error, fs, io, path::Path, time::Instant};

use super::{
    MetricsBackend,
    common::{
        Capabilities, LinuxProcessExt, LinuxSystemExt, MemorySummary, PlatformKind,
        PlatformProcessExt, PlatformSystemExt, ProcessMemorySummary, ProcessSnapshot, SwapActivity,
        SwapSummary, SystemSnapshot,
    },
};

const PROC_DIR: &str = "/proc";
const MEMINFO_PATH: &str = "/proc/meminfo";
const VMSTAT_PATH: &str = "/proc/vmstat";
const DISKSTATS_PATH: &str = "/proc/diskstats";
const SYS_BLOCK_PATH: &str = "/sys/block";
const DISKSTAT_SECTOR_BYTES: u64 = 512;

pub struct LinuxBackend {
    previous_sample: Option<PreviousVmStatSample>,
}

impl LinuxBackend {
    pub const fn new() -> Self {
        Self {
            previous_sample: None,
        }
    }
}

impl MetricsBackend for LinuxBackend {
    fn platform(&self) -> PlatformKind {
        PlatformKind::Linux
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::for_platform(PlatformKind::Linux)
    }

    fn sample_system(&mut self) -> Result<SystemSnapshot, Box<dyn Error>> {
        let meminfo = parse_meminfo(&fs::read_to_string(MEMINFO_PATH)?)?;
        let vmstat = parse_vmstat(&fs::read_to_string(VMSTAT_PATH)?)?;
        let collected_at = Instant::now();
        let disk_sample = read_disk_io_sample().ok();
        let disk_activity = self.compute_disk_activity(disk_sample.as_ref(), collected_at);
        let activity = self.compute_activity(&vmstat, collected_at);

        self.previous_sample = Some(PreviousVmStatSample {
            collected_at,
            swap_in_pages: vmstat.swap_in_pages,
            swap_out_pages: vmstat.swap_out_pages,
            disk_read_bytes: disk_sample.as_ref().map(|sample| sample.read_bytes),
            disk_write_bytes: disk_sample.as_ref().map(|sample| sample.write_bytes),
        });

        Ok(SystemSnapshot {
            platform: PlatformKind::Linux,
            collected_at,
            memory: MemorySummary {
                total_bytes: meminfo.mem_total_bytes,
                used_bytes: meminfo
                    .mem_total_bytes
                    .saturating_sub(meminfo.mem_available_bytes),
                available_bytes: meminfo.mem_available_bytes,
            },
            swap: Some(SwapSummary {
                total_bytes: meminfo.swap_total_bytes,
                used_bytes: meminfo
                    .swap_total_bytes
                    .saturating_sub(meminfo.swap_free_bytes),
            }),
            activity,
            platform_ext: PlatformSystemExt::Linux(LinuxSystemExt {
                swap_in_pages: vmstat.swap_in_pages,
                swap_out_pages: vmstat.swap_out_pages,
                disk_device_name: disk_sample
                    .as_ref()
                    .map(|sample| sample.device_name.clone()),
                disk_total_read_bytes: disk_sample.as_ref().map(|sample| sample.read_bytes),
                disk_total_write_bytes: disk_sample.as_ref().map(|sample| sample.write_bytes),
                disk_read_bytes_per_sec: disk_activity.map(|activity| activity.read_bytes_per_sec),
                disk_write_bytes_per_sec: disk_activity
                    .map(|activity| activity.write_bytes_per_sec),
            }),
        })
    }

    fn sample_processes(&mut self) -> Result<Vec<ProcessSnapshot>, Box<dyn Error>> {
        let mut processes = Vec::new();

        for entry in fs::read_dir(PROC_DIR)? {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => continue,
            };
            let Some(pid) = parse_pid(&entry.path()) else {
                continue;
            };
            let Some(process) = sample_process(pid) else {
                continue;
            };
            processes.push(process);
        }

        Ok(processes)
    }
}

impl LinuxBackend {
    fn compute_activity(
        &self,
        vmstat: &LinuxVmStat,
        collected_at: Instant,
    ) -> Option<SwapActivity> {
        let previous = self.previous_sample.as_ref()?;
        let current_in = vmstat.swap_in_pages?;
        let current_out = vmstat.swap_out_pages?;
        let previous_in = previous.swap_in_pages?;
        let previous_out = previous.swap_out_pages?;

        let elapsed = collected_at
            .duration_since(previous.collected_at)
            .as_secs_f64();
        if elapsed <= f64::EPSILON {
            return Some(SwapActivity {
                in_per_sec: 0,
                out_per_sec: 0,
            });
        }

        Some(SwapActivity {
            in_per_sec: rate_per_sec(current_in, previous_in, elapsed),
            out_per_sec: rate_per_sec(current_out, previous_out, elapsed),
        })
    }

    fn compute_disk_activity(
        &self,
        current_sample: Option<&LinuxDiskIoSample>,
        collected_at: Instant,
    ) -> Option<DiskActivity> {
        let current_sample = current_sample?;
        let Some(previous) = self.previous_sample.as_ref() else {
            return Some(DiskActivity {
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
            });
        };

        let elapsed = collected_at
            .duration_since(previous.collected_at)
            .as_secs_f64();
        if elapsed <= f64::EPSILON {
            return Some(DiskActivity {
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
            });
        }

        let previous_read = previous
            .disk_read_bytes
            .unwrap_or(current_sample.read_bytes);
        let previous_write = previous
            .disk_write_bytes
            .unwrap_or(current_sample.write_bytes);

        Some(DiskActivity {
            read_bytes_per_sec: rate_per_sec(current_sample.read_bytes, previous_read, elapsed),
            write_bytes_per_sec: rate_per_sec(current_sample.write_bytes, previous_write, elapsed),
        })
    }
}

#[derive(Clone, Copy)]
struct PreviousVmStatSample {
    collected_at: Instant,
    swap_in_pages: Option<u64>,
    swap_out_pages: Option<u64>,
    disk_read_bytes: Option<u64>,
    disk_write_bytes: Option<u64>,
}

struct LinuxMeminfo {
    mem_total_bytes: u64,
    mem_available_bytes: u64,
    swap_total_bytes: u64,
    swap_free_bytes: u64,
}

struct LinuxVmStat {
    swap_in_pages: Option<u64>,
    swap_out_pages: Option<u64>,
}

struct LinuxProcessStatus {
    name: String,
    resident_bytes: u64,
    virtual_bytes: Option<u64>,
    swap_bytes: Option<u64>,
}

struct LinuxDiskIoSample {
    device_name: String,
    read_bytes: u64,
    write_bytes: u64,
}

#[derive(Clone, Copy)]
struct DiskActivity {
    read_bytes_per_sec: u64,
    write_bytes_per_sec: u64,
}

struct LinuxSmapsRollup {
    pss_bytes: Option<u64>,
    swap_pss_bytes: Option<u64>,
}

fn parse_meminfo(text: &str) -> Result<LinuxMeminfo, io::Error> {
    let fields = parse_key_value_file(text);
    Ok(LinuxMeminfo {
        mem_total_bytes: parse_kib_field(&fields, "MemTotal")?,
        mem_available_bytes: parse_kib_field(&fields, "MemAvailable")?,
        swap_total_bytes: parse_kib_field(&fields, "SwapTotal")?,
        swap_free_bytes: parse_kib_field(&fields, "SwapFree")?,
    })
}

fn parse_vmstat(text: &str) -> Result<LinuxVmStat, io::Error> {
    let fields = parse_key_value_file(text);
    Ok(LinuxVmStat {
        swap_in_pages: parse_optional_u64_field(&fields, "pswpin")?,
        swap_out_pages: parse_optional_u64_field(&fields, "pswpout")?,
    })
}

fn parse_process_status(text: &str) -> Result<LinuxProcessStatus, io::Error> {
    let fields = parse_key_value_file(text);
    let name = fields
        .get("Name")
        .cloned()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing process name"))?;

    Ok(LinuxProcessStatus {
        name,
        resident_bytes: parse_kib_field(&fields, "VmRSS").unwrap_or_default(),
        virtual_bytes: parse_optional_kib_field(&fields, "VmSize")?,
        swap_bytes: parse_optional_kib_field(&fields, "VmSwap")?,
    })
}

fn parse_smaps_rollup(text: &str) -> Result<LinuxSmapsRollup, io::Error> {
    let fields = parse_key_value_file(text);
    Ok(LinuxSmapsRollup {
        pss_bytes: parse_optional_kib_field(&fields, "Pss")?,
        swap_pss_bytes: parse_optional_kib_field(&fields, "SwapPss")?,
    })
}

fn parse_key_value_file(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line
                .split_once(':')
                .or_else(|| line.split_once(char::is_whitespace))?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

fn parse_kib_field(fields: &HashMap<String, String>, key: &str) -> Result<u64, io::Error> {
    parse_optional_kib_field(fields, key)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("missing {key} field")))
}

fn parse_optional_kib_field(
    fields: &HashMap<String, String>,
    key: &str,
) -> Result<Option<u64>, io::Error> {
    Ok(parse_optional_u64_field(fields, key)?.map(kib_to_bytes))
}

fn parse_optional_u64_field(
    fields: &HashMap<String, String>,
    key: &str,
) -> Result<Option<u64>, io::Error> {
    let Some(value) = fields.get(key) else {
        return Ok(None);
    };
    let number = value
        .split_whitespace()
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("empty {key} field")))?;
    number.parse::<u64>().map(Some).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid {key} field: {error}"),
        )
    })
}

fn read_disk_io_sample() -> Result<LinuxDiskIoSample, io::Error> {
    let diskstats = fs::read_to_string(DISKSTATS_PATH)?;
    let devices = list_physical_block_devices()?;
    parse_diskstats_sample(&diskstats, &devices).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "no readable physical block devices found in /proc/diskstats",
        )
    })
}

fn list_physical_block_devices() -> Result<Vec<String>, io::Error> {
    let mut devices = Vec::new();

    for entry in fs::read_dir(SYS_BLOCK_PATH)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };

        if !is_physical_block_device(&entry.path(), &name) {
            continue;
        }

        devices.push(name);
    }

    devices.sort();
    Ok(devices)
}

fn is_physical_block_device(path: &Path, name: &str) -> bool {
    !matches!(
        name,
        _ if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram")
    ) && path.join("device").exists()
}

fn parse_diskstats_sample(text: &str, devices: &[String]) -> Option<LinuxDiskIoSample> {
    if devices.is_empty() {
        return None;
    }

    let mut matched_count = 0usize;
    let mut total_read_bytes = 0u64;
    let mut total_write_bytes = 0u64;

    for line in text.lines() {
        let Some((name, read_bytes, write_bytes)) = parse_diskstats_line(line) else {
            continue;
        };
        if !devices.iter().any(|device| device == &name) {
            continue;
        }

        matched_count += 1;
        total_read_bytes = total_read_bytes.saturating_add(read_bytes);
        total_write_bytes = total_write_bytes.saturating_add(write_bytes);
    }

    if matched_count == 0 {
        return None;
    }

    let device_name = if devices.len() == 1 {
        devices[0].clone()
    } else {
        format!("{} disks", devices.len())
    };

    Some(LinuxDiskIoSample {
        device_name,
        read_bytes: total_read_bytes,
        write_bytes: total_write_bytes,
    })
}

fn parse_diskstats_line(line: &str) -> Option<(String, u64, u64)> {
    let mut fields = line.split_whitespace();

    fields.next()?;
    fields.next()?;
    let name = fields.next()?.to_string();
    fields.next()?;
    fields.next()?;
    let read_sectors = fields.next()?.parse::<u64>().ok()?;
    fields.next()?;
    fields.next()?;
    fields.next()?;
    let write_sectors = fields.next()?.parse::<u64>().ok()?;

    Some((
        name,
        sectors_to_bytes(read_sectors),
        sectors_to_bytes(write_sectors),
    ))
}

fn parse_pid(path: &Path) -> Option<u32> {
    path.file_name()?.to_str()?.parse().ok()
}

fn sample_process(pid: u32) -> Option<ProcessSnapshot> {
    let status_path = format!("{PROC_DIR}/{pid}/status");
    let status = parse_process_status(&fs::read_to_string(status_path).ok()?).ok()?;
    let smaps_rollup = fs::read_to_string(format!("{PROC_DIR}/{pid}/smaps_rollup"))
        .ok()
        .and_then(|text| parse_smaps_rollup(&text).ok());

    Some(ProcessSnapshot {
        pid,
        name: status.name,
        memory: ProcessMemorySummary {
            resident_bytes: status.resident_bytes,
            virtual_bytes: status.virtual_bytes,
            swap_bytes: status.swap_bytes,
        },
        platform_ext: PlatformProcessExt::Linux(LinuxProcessExt {
            vm_swap_bytes: status.swap_bytes,
            pss_bytes: smaps_rollup.as_ref().and_then(|rollup| rollup.pss_bytes),
            swap_pss_bytes: smaps_rollup.and_then(|rollup| rollup.swap_pss_bytes),
        }),
    })
}

fn rate_per_sec(current: u64, previous: u64, elapsed: f64) -> u64 {
    ((current.saturating_sub(previous) as f64) / elapsed).round() as u64
}

const fn kib_to_bytes(value: u64) -> u64 {
    value * 1024
}

const fn sectors_to_bytes(value: u64) -> u64 {
    value * DISKSTAT_SECTOR_BYTES
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        LinuxBackend, LinuxDiskIoSample, PreviousVmStatSample, parse_diskstats_sample,
        parse_meminfo, parse_process_status, parse_smaps_rollup, parse_vmstat,
    };

    #[test]
    fn parses_meminfo_bytes() {
        let meminfo = parse_meminfo(
            "\
MemTotal:       32767032 kB
MemAvailable:   21953372 kB
SwapTotal:       8388604 kB
SwapFree:        6291456 kB
",
        )
        .expect("meminfo should parse");

        assert_eq!(meminfo.mem_total_bytes, 33_553_440_768);
        assert_eq!(meminfo.mem_available_bytes, 22_480_252_928);
        assert_eq!(meminfo.swap_total_bytes, 8_589_930_496);
        assert_eq!(meminfo.swap_free_bytes, 6_442_450_944);
    }

    #[test]
    fn parses_vmstat_swap_counters() {
        let vmstat = parse_vmstat(
            "\
nr_free_pages 12345
pswpin 678
pswpout 901
",
        )
        .expect("vmstat should parse");

        assert_eq!(vmstat.swap_in_pages, Some(678));
        assert_eq!(vmstat.swap_out_pages, Some(901));
    }

    #[test]
    fn parses_process_status_fields() {
        let process = parse_process_status(
            "\
Name:\tbash
State:\tS (sleeping)
VmSize:\t  123456 kB
VmRSS:\t    4096 kB
VmSwap:\t    512 kB
",
        )
        .expect("status should parse");

        assert_eq!(process.name, "bash");
        assert_eq!(process.resident_bytes, 4_194_304);
        assert_eq!(process.virtual_bytes, Some(126_418_944));
        assert_eq!(process.swap_bytes, Some(524_288));
    }

    #[test]
    fn parses_smaps_rollup_fields() {
        let rollup = parse_smaps_rollup(
            "\
Rss:                8192 kB
Pss:                6144 kB
SwapPss:             256 kB
",
        )
        .expect("smaps_rollup should parse");

        assert_eq!(rollup.pss_bytes, Some(6_291_456));
        assert_eq!(rollup.swap_pss_bytes, Some(262_144));
    }

    #[test]
    fn parses_diskstats_for_selected_devices() {
        let sample = parse_diskstats_sample(
            "\
259       0 nvme0n1 100 0 200 0 300 0 400 0 0 0 0 0 0 0 0 0
259       1 nvme0n1p1 10 0 20 0 30 0 40 0 0 0 0 0 0 0 0 0
  8       0 sda 50 0 75 0 60 0 90 0 0 0 0 0 0 0 0 0
",
            &["nvme0n1".to_string(), "sda".to_string()],
        )
        .expect("diskstats sample should parse");

        assert_eq!(sample.device_name, "2 disks");
        assert_eq!(sample.read_bytes, (200 + 75) * 512);
        assert_eq!(sample.write_bytes, (400 + 90) * 512);
    }

    #[test]
    fn disk_activity_uses_previous_disk_totals() {
        let now = Instant::now();
        let backend = LinuxBackend {
            previous_sample: Some(PreviousVmStatSample {
                collected_at: now - Duration::from_secs(2),
                swap_in_pages: None,
                swap_out_pages: None,
                disk_read_bytes: Some(1_000),
                disk_write_bytes: Some(2_000),
            }),
        };

        let activity = backend
            .compute_disk_activity(
                Some(&LinuxDiskIoSample {
                    device_name: "nvme0n1".to_string(),
                    read_bytes: 2_000,
                    write_bytes: 2_600,
                }),
                now,
            )
            .expect("disk activity should be available");

        assert_eq!(activity.read_bytes_per_sec, 500);
        assert_eq!(activity.write_bytes_per_sec, 300);
    }

    #[test]
    fn first_disk_sample_reports_zero_rate() {
        let backend = LinuxBackend::new();
        let activity = backend
            .compute_disk_activity(
                Some(&LinuxDiskIoSample {
                    device_name: "nvme0n1".to_string(),
                    read_bytes: 9_000,
                    write_bytes: 7_000,
                }),
                Instant::now(),
            )
            .expect("disk activity should be available");

        assert_eq!(activity.read_bytes_per_sec, 0);
        assert_eq!(activity.write_bytes_per_sec, 0);
    }
}
