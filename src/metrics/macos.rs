use std::{
    error::Error,
    ffi::CStr,
    fmt,
    mem::{MaybeUninit, size_of},
    os::raw::{c_char, c_int, c_uint, c_void},
    process::Command,
    ptr,
    time::{Duration, Instant},
};

use super::{
    MetricsBackend,
    common::{
        Capabilities, MacosProcessExt, MacosSystemExt, MemorySummary, PlatformKind,
        PlatformProcessExt, PlatformSystemExt, ProcessMemorySummary, ProcessSnapshot, SwapActivity,
        SwapSummary, SystemSnapshot,
    },
};

type KernReturn = c_int;
type Host = c_uint;
type MachMsgTypeNumber = c_uint;
type VmSize = usize;

const KERN_SUCCESS: KernReturn = 0;
const HOST_VM_INFO64: c_int = 4;
const PROC_PIDTASKINFO: c_int = 4;
const RUSAGE_INFO_V0: c_int = 0;
const PROCESS_NAME_CAPACITY: usize = 64;
const DEFAULT_SYSTEM_DISK: &str = "disk0";
const DISK_HEALTH_REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const NVME_DATA_UNIT_BYTES: u64 = 512_000;

unsafe extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *mut c_void,
        newlen: usize,
    ) -> c_int;

    fn mach_host_self() -> Host;
    fn host_page_size(host: Host, out_page_size: *mut VmSize) -> KernReturn;
    fn host_statistics64(
        host_priv: Host,
        flavor: c_int,
        host_info_out: *mut c_int,
        host_info_out_cnt: *mut MachMsgTypeNumber,
    ) -> KernReturn;
}

#[link(name = "proc")]
unsafe extern "C" {
    fn proc_listallpids(buffer: *mut c_void, buffersize: c_int) -> c_int;
    fn proc_pidinfo(
        pid: c_int,
        flavor: c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;
    fn proc_name(pid: c_int, buffer: *mut c_void, buffersize: u32) -> c_int;
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct XswUsage {
    xsu_total: u64,
    xsu_avail: u64,
    xsu_used: u64,
    xsu_pagesize: u32,
    xsu_encrypted: i32,
}

#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct VmStatistics64 {
    free_count: u32,
    active_count: u32,
    inactive_count: u32,
    wire_count: u32,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: u32,
    speculative_count: u32,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: u32,
    throttled_count: u32,
    external_page_count: u32,
    internal_page_count: u32,
    total_uncompressed_pages_in_compressor: u64,
    swapped_count: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ProcTaskInfo {
    pti_virtual_size: u64,
    pti_resident_size: u64,
    pti_total_user: u64,
    pti_total_system: u64,
    pti_threads_user: u64,
    pti_threads_system: u64,
    pti_policy: i32,
    pti_faults: i32,
    pti_pageins: i32,
    pti_cow_faults: i32,
    pti_messages_sent: i32,
    pti_messages_received: i32,
    pti_syscalls_mach: i32,
    pti_syscalls_unix: i32,
    pti_csw: i32,
    pti_threadnum: i32,
    pti_numrunning: i32,
    pti_priority: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RUsageInfoV0 {
    ri_uuid: [u8; 16],
    ri_user_time: u64,
    ri_system_time: u64,
    ri_pkg_idle_wkups: u64,
    ri_interrupt_wkups: u64,
    ri_pageins: u64,
    ri_wired_size: u64,
    ri_resident_size: u64,
    ri_phys_footprint: u64,
    ri_proc_start_abstime: u64,
    ri_proc_exit_abstime: u64,
}

pub struct MacosBackend {
    previous_sample: Option<PreviousVmSample>,
    primary_disk_identifier: Option<String>,
    cached_disk_health: Option<CachedDiskHealth>,
}

impl MacosBackend {
    pub const fn new() -> Self {
        Self {
            previous_sample: None,
            primary_disk_identifier: None,
            cached_disk_health: None,
        }
    }
}

impl MetricsBackend for MacosBackend {
    fn platform(&self) -> PlatformKind {
        PlatformKind::Macos
    }

    fn capabilities(&self) -> Capabilities {
        let mut capabilities = Capabilities::for_platform(PlatformKind::Macos);
        capabilities.per_process_swap = false;
        capabilities
    }

    fn sample_system(&mut self) -> Result<SystemSnapshot, Box<dyn Error>> {
        let total_bytes = read_sysctl_value::<u64>(c"hw.memsize")?;
        let swap_usage = read_sysctl_value::<XswUsage>(c"vm.swapusage")?;
        let (page_size, vm_stats) = read_vm_statistics()?;

        let available_pages = u64::from(vm_stats.free_count)
            .saturating_add(u64::from(vm_stats.inactive_count))
            .saturating_add(u64::from(vm_stats.purgeable_count));
        let available_bytes = available_pages.saturating_mul(page_size);
        let used_bytes = total_bytes.saturating_sub(available_bytes);

        let collected_at = Instant::now();
        let disk_sample = self.read_disk_io_sample().ok();
        let disk_activity = self.compute_disk_activity(disk_sample.as_ref(), collected_at);
        let disk_health = self.disk_health(collected_at);
        let activity = self.compute_activity(vm_stats.swapins, vm_stats.swapouts, collected_at);
        self.previous_sample = Some(PreviousVmSample {
            collected_at,
            swapins: vm_stats.swapins,
            swapouts: vm_stats.swapouts,
            disk_read_bytes: disk_sample.as_ref().map(|sample| sample.read_bytes),
            disk_write_bytes: disk_sample.as_ref().map(|sample| sample.write_bytes),
        });

        Ok(SystemSnapshot {
            platform: PlatformKind::Macos,
            collected_at,
            memory: MemorySummary {
                total_bytes,
                used_bytes,
                available_bytes,
            },
            swap: Some(SwapSummary {
                total_bytes: swap_usage.xsu_total,
                used_bytes: swap_usage.xsu_used,
            }),
            activity: Some(activity),
            platform_ext: PlatformSystemExt::Macos(MacosSystemExt {
                compressor_bytes: Some(
                    u64::from(vm_stats.compressor_page_count).saturating_mul(page_size),
                ),
                compression_bytes: Some(vm_stats.compressions.saturating_mul(page_size)),
                decompression_bytes: Some(vm_stats.decompressions.saturating_mul(page_size)),
                pagein_bytes: Some(vm_stats.pageins.saturating_mul(page_size)),
                pageout_bytes: Some(vm_stats.pageouts.saturating_mul(page_size)),
                swapin_bytes: Some(vm_stats.swapins.saturating_mul(page_size)),
                swapout_bytes: Some(vm_stats.swapouts.saturating_mul(page_size)),
                disk_total_read_bytes: disk_health.total_read_bytes,
                disk_total_write_bytes: disk_health.total_write_bytes,
                disk_read_bytes_per_sec: disk_activity.map(|activity| activity.read_bytes_per_sec),
                disk_write_bytes_per_sec: disk_activity
                    .map(|activity| activity.write_bytes_per_sec),
                disk_life_used_percent: disk_health.life_used_percent,
                disk_life_remaining_percent: disk_health.life_remaining_percent,
                disk_smart_status: disk_health.smart_status,
            }),
        })
    }

    fn sample_processes(&mut self) -> Result<Vec<ProcessSnapshot>, Box<dyn Error>> {
        let pids = list_all_pids()?;
        let mut processes = Vec::with_capacity(pids.len());

        for pid in pids {
            if let Some(process) = sample_process(pid) {
                processes.push(process);
            }
        }

        Ok(processes)
    }
}

impl MacosBackend {
    fn compute_activity(&self, swapins: u64, swapouts: u64, collected_at: Instant) -> SwapActivity {
        let Some(previous_sample) = &self.previous_sample else {
            return SwapActivity {
                in_per_sec: 0,
                out_per_sec: 0,
            };
        };

        let elapsed = collected_at
            .duration_since(previous_sample.collected_at)
            .as_secs_f64();
        if elapsed <= f64::EPSILON {
            return SwapActivity {
                in_per_sec: 0,
                out_per_sec: 0,
            };
        }

        let swapins_delta = swapins.saturating_sub(previous_sample.swapins);
        let swapouts_delta = swapouts.saturating_sub(previous_sample.swapouts);

        SwapActivity {
            in_per_sec: (swapins_delta as f64 / elapsed).round() as u64,
            out_per_sec: (swapouts_delta as f64 / elapsed).round() as u64,
        }
    }

    fn compute_disk_activity(
        &self,
        current_sample: Option<&DiskIoSample>,
        collected_at: Instant,
    ) -> Option<DiskActivity> {
        let current_sample = current_sample?;
        let Some(previous_sample) = &self.previous_sample else {
            return Some(DiskActivity {
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
            });
        };

        let elapsed = collected_at
            .duration_since(previous_sample.collected_at)
            .as_secs_f64();
        if elapsed <= f64::EPSILON {
            return Some(DiskActivity {
                read_bytes_per_sec: 0,
                write_bytes_per_sec: 0,
            });
        }

        let previous_read = previous_sample
            .disk_read_bytes
            .unwrap_or(current_sample.read_bytes);
        let previous_write = previous_sample
            .disk_write_bytes
            .unwrap_or(current_sample.write_bytes);

        Some(DiskActivity {
            read_bytes_per_sec: ((current_sample.read_bytes.saturating_sub(previous_read)) as f64
                / elapsed)
                .round() as u64,
            write_bytes_per_sec: ((current_sample.write_bytes.saturating_sub(previous_write))
                as f64
                / elapsed)
                .round() as u64,
        })
    }

    fn disk_health(&mut self, collected_at: Instant) -> DiskHealth {
        if let Some(cached) = &self.cached_disk_health {
            if collected_at.duration_since(cached.collected_at) < DISK_HEALTH_REFRESH_INTERVAL {
                return cached.health.clone();
            }
        }

        let disk = self.resolve_primary_disk_identifier();
        match read_disk_health(&disk) {
            Ok(health) => {
                self.cached_disk_health = Some(CachedDiskHealth {
                    collected_at,
                    health: health.clone(),
                });
                health
            }
            Err(_) => self
                .cached_disk_health
                .as_ref()
                .map(|cached| cached.health.clone())
                .unwrap_or_default(),
        }
    }

    fn resolve_primary_disk_identifier(&mut self) -> String {
        if let Some(identifier) = &self.primary_disk_identifier {
            return identifier.clone();
        }

        let identifier = read_system_disk_identifier()
            .ok()
            .filter(|identifier| !identifier.is_empty())
            .unwrap_or_else(|| DEFAULT_SYSTEM_DISK.to_string());
        self.primary_disk_identifier = Some(identifier.clone());
        identifier
    }

    fn read_disk_io_sample(&mut self) -> Result<DiskIoSample, Box<dyn Error>> {
        let disk = self.resolve_primary_disk_identifier();
        read_disk_io_sample(&disk)
    }
}

#[derive(Debug)]
struct BackendError(String);

impl fmt::Display for BackendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for BackendError {}

#[derive(Debug, Clone, Copy)]
struct PreviousVmSample {
    collected_at: Instant,
    swapins: u64,
    swapouts: u64,
    disk_read_bytes: Option<u64>,
    disk_write_bytes: Option<u64>,
}

#[derive(Debug, Clone)]
struct DiskHealth {
    smart_status: Option<String>,
    life_used_percent: Option<u8>,
    life_remaining_percent: Option<u8>,
    total_read_bytes: Option<u64>,
    total_write_bytes: Option<u64>,
}

impl Default for DiskHealth {
    fn default() -> Self {
        Self {
            smart_status: None,
            life_used_percent: None,
            life_remaining_percent: None,
            total_read_bytes: None,
            total_write_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DiskIoSample {
    read_bytes: u64,
    write_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
struct DiskActivity {
    read_bytes_per_sec: u64,
    write_bytes_per_sec: u64,
}

#[derive(Debug, Clone)]
struct CachedDiskHealth {
    collected_at: Instant,
    health: DiskHealth,
}

fn read_sysctl_value<T: Copy>(name: &CStr) -> Result<T, Box<dyn Error>> {
    let mut value = MaybeUninit::<T>::uninit();
    let mut length = size_of::<T>();

    let status = unsafe {
        sysctlbyname(
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            &mut length,
            ptr::null_mut(),
            0,
        )
    };
    if status != 0 {
        return Err(Box::new(BackendError(format!(
            "sysctlbyname({}) failed: {}",
            name.to_string_lossy(),
            std::io::Error::last_os_error()
        ))));
    }
    if length != size_of::<T>() {
        return Err(Box::new(BackendError(format!(
            "sysctlbyname({}) returned {} bytes, expected {}",
            name.to_string_lossy(),
            length,
            size_of::<T>()
        ))));
    }

    Ok(unsafe { value.assume_init() })
}

fn read_vm_statistics() -> Result<(u64, VmStatistics64), Box<dyn Error>> {
    let host = unsafe { mach_host_self() };
    let mut page_size = 0usize;
    let page_status = unsafe { host_page_size(host, &mut page_size) };
    if page_status != KERN_SUCCESS {
        return Err(Box::new(BackendError(format!(
            "host_page_size failed with kern_return_t={page_status}"
        ))));
    }

    let mut vm_stats = MaybeUninit::<VmStatistics64>::zeroed();
    let mut count = (size_of::<VmStatistics64>() / size_of::<c_int>()) as MachMsgTypeNumber;
    let vm_status = unsafe {
        // Mach fills this as an integer buffer even though the destination is a typed struct.
        host_statistics64(
            host,
            HOST_VM_INFO64,
            vm_stats.as_mut_ptr().cast(),
            &mut count,
        )
    };
    if vm_status != KERN_SUCCESS {
        return Err(Box::new(BackendError(format!(
            "host_statistics64 failed with kern_return_t={vm_status}"
        ))));
    }

    Ok((page_size as u64, unsafe { vm_stats.assume_init() }))
}

fn list_all_pids() -> Result<Vec<c_int>, Box<dyn Error>> {
    let pid_count = unsafe { proc_listallpids(ptr::null_mut(), 0) };
    if pid_count < 0 {
        return Err(Box::new(BackendError(format!(
            "proc_listallpids failed: {}",
            std::io::Error::last_os_error()
        ))));
    }

    let mut pids = vec![0; pid_count as usize];
    let listed = unsafe {
        proc_listallpids(
            pids.as_mut_ptr().cast(),
            (pids.len() * size_of::<c_int>()) as c_int,
        )
    };
    if listed < 0 {
        return Err(Box::new(BackendError(format!(
            "proc_listallpids returned an error: {}",
            std::io::Error::last_os_error()
        ))));
    }

    pids.truncate(listed as usize);
    pids.retain(|pid| *pid > 0);
    Ok(pids)
}

fn sample_process(pid: c_int) -> Option<ProcessSnapshot> {
    let task_info = read_process_task_info(pid).ok()?;
    let name = read_process_name(pid).unwrap_or_else(|| pid.to_string());
    let rusage = read_process_rusage(pid).ok();

    Some(ProcessSnapshot {
        pid: pid as u32,
        name,
        memory: ProcessMemorySummary {
            resident_bytes: task_info.pti_resident_size,
            virtual_bytes: Some(task_info.pti_virtual_size),
            swap_bytes: None,
        },
        platform_ext: PlatformProcessExt::Macos(MacosProcessExt {
            footprint_bytes: rusage.as_ref().map(|usage| usage.ri_phys_footprint),
            pageins: rusage.as_ref().map(|usage| usage.ri_pageins),
        }),
    })
}

fn read_process_task_info(pid: c_int) -> Result<ProcTaskInfo, Box<dyn Error>> {
    let mut task_info = MaybeUninit::<ProcTaskInfo>::zeroed();
    let size = size_of::<ProcTaskInfo>() as c_int;
    let written = unsafe {
        proc_pidinfo(
            pid,
            PROC_PIDTASKINFO,
            0,
            task_info.as_mut_ptr().cast(),
            size,
        )
    };
    if written == size {
        return Ok(unsafe { task_info.assume_init() });
    }
    if written == 0 {
        return Err(Box::new(BackendError(format!(
            "proc_pidinfo({pid}) returned no task info"
        ))));
    }

    Err(Box::new(BackendError(format!(
        "proc_pidinfo({pid}) returned {written} bytes, expected {size}"
    ))))
}

fn read_process_name(pid: c_int) -> Option<String> {
    let mut buffer = [0_u8; PROCESS_NAME_CAPACITY];
    let written = unsafe { proc_name(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    if written <= 0 {
        return None;
    }

    let end = buffer
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(buffer.len());
    let name = String::from_utf8_lossy(&buffer[..end]).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

fn read_process_rusage(pid: c_int) -> Result<RUsageInfoV0, Box<dyn Error>> {
    let mut usage = MaybeUninit::<RUsageInfoV0>::zeroed();
    let status = unsafe { proc_pid_rusage(pid, RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) };
    if status != 0 {
        return Err(Box::new(BackendError(format!(
            "proc_pid_rusage({pid}) failed: {}",
            std::io::Error::last_os_error()
        ))));
    }

    Ok(unsafe { usage.assume_init() })
}

fn read_system_disk_identifier() -> Result<String, Box<dyn Error>> {
    let output = run_command("/usr/sbin/diskutil", &["info", "-plist", "/"])?;
    parse_disk_identifier_from_plist(&output).ok_or_else(|| {
        Box::new(BackendError(
            "diskutil info -plist / did not include a whole-disk identifier".to_string(),
        )) as Box<dyn Error>
    })
}

fn read_disk_health(disk_identifier: &str) -> Result<DiskHealth, Box<dyn Error>> {
    let output = run_command("/usr/sbin/diskutil", &["info", "-plist", disk_identifier])?;
    Ok(parse_disk_health_from_plist(&output))
}

fn read_disk_io_sample(disk_identifier: &str) -> Result<DiskIoSample, Box<dyn Error>> {
    let output = run_command(
        "/usr/sbin/ioreg",
        &["-rc", "IOBlockStorageDriver", "-l", "-w0"],
    )?;
    parse_disk_io_sample(&output, disk_identifier).ok_or_else(|| {
        Box::new(BackendError(format!(
            "ioreg did not include IOBlockStorageDriver statistics for {disk_identifier}"
        ))) as Box<dyn Error>
    })
}

fn run_command(program: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new(program).args(args).output()?;
    if !output.status.success() {
        return Err(Box::new(BackendError(format!(
            "{} {:?} failed: {}",
            program,
            args,
            String::from_utf8_lossy(&output.stderr).trim()
        ))));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_disk_identifier_from_plist(plist: &str) -> Option<String> {
    plist_string_value(plist, "ParentWholeDisk")
        .or_else(|| plist_string_value(plist, "DeviceIdentifier"))
}

fn parse_disk_health_from_plist(plist: &str) -> DiskHealth {
    let life_used_percent =
        plist_integer_value(plist, "PERCENTAGE_USED").and_then(|value| u8::try_from(value).ok());

    DiskHealth {
        smart_status: plist_string_value(plist, "SMARTStatus"),
        life_used_percent,
        life_remaining_percent: life_used_percent
            .map(|value| 100_u8.saturating_sub(value.min(100))),
        total_read_bytes: nvme_data_units_total_bytes(plist, "DATA_UNITS_READ"),
        total_write_bytes: nvme_data_units_total_bytes(plist, "DATA_UNITS_WRITTEN"),
    }
}

fn parse_disk_io_sample(output: &str, disk_identifier: &str) -> Option<DiskIoSample> {
    let mut pending_stats = None;

    for line in output.lines() {
        if line.contains("\"Statistics\" = {") {
            pending_stats = parse_stats_line(line);
            continue;
        }

        if !line.contains("\"BSD Name\" = ") {
            continue;
        }

        let Some(bsd_name) = quoted_value_after(line, "\"BSD Name\" = ") else {
            continue;
        };
        if bsd_name == disk_identifier {
            return pending_stats;
        }
    }

    None
}

fn parse_stats_line(line: &str) -> Option<DiskIoSample> {
    Some(DiskIoSample {
        read_bytes: keyed_integer_value(line, "\"Bytes (Read)\"=")?,
        write_bytes: keyed_integer_value(line, "\"Bytes (Write)\"=")?,
    })
}

fn plist_string_value(plist: &str, key: &str) -> Option<String> {
    let tag = format!("<key>{key}</key>");
    let (_, remainder) = plist.split_once(&tag)?;
    let start = remainder.find("<string>")? + "<string>".len();
    let end = remainder[start..].find("</string>")? + start;
    Some(remainder[start..end].to_string())
}

fn plist_integer_value(plist: &str, key: &str) -> Option<u64> {
    let tag = format!("<key>{key}</key>");
    let (_, remainder) = plist.split_once(&tag)?;
    let start = remainder.find("<integer>")? + "<integer>".len();
    let end = remainder[start..].find("</integer>")? + start;
    remainder[start..end].trim().parse().ok()
}

fn nvme_data_units_total_bytes(plist: &str, key_prefix: &str) -> Option<u64> {
    let low = plist_integer_value(plist, &format!("{key_prefix}_0"))?;
    let high = plist_integer_value(plist, &format!("{key_prefix}_1")).unwrap_or_default();
    let units = (u128::from(high) << 32) | u128::from(low);
    let bytes = units.saturating_mul(u128::from(NVME_DATA_UNIT_BYTES));
    Some(bytes.min(u128::from(u64::MAX)) as u64)
}

fn quoted_value_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let (_, remainder) = line.split_once(marker)?;
    let start = remainder.find('"')? + 1;
    let end = remainder[start..].find('"')? + start;
    Some(&remainder[start..end])
}

fn keyed_integer_value(line: &str, key: &str) -> Option<u64> {
    let (_, remainder) = line.split_once(key)?;
    remainder
        .split([',', '}'])
        .next()
        .and_then(|value| value.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        MacosBackend, parse_disk_health_from_plist, parse_disk_identifier_from_plist,
        parse_disk_io_sample, read_process_name, read_process_rusage,
    };

    #[test]
    fn first_activity_sample_is_zero() {
        let backend = MacosBackend::new();
        let activity = backend.compute_activity(100, 50, Instant::now());

        assert_eq!(activity.in_per_sec, 0);
        assert_eq!(activity.out_per_sec, 0);
    }

    #[test]
    fn activity_is_calculated_from_page_deltas() {
        let mut backend = MacosBackend::new();
        backend.previous_sample = Some(super::PreviousVmSample {
            collected_at: Instant::now() - Duration::from_secs(2),
            swapins: 100,
            swapouts: 40,
            disk_read_bytes: None,
            disk_write_bytes: None,
        });

        let activity = backend.compute_activity(120, 46, Instant::now());

        assert_eq!(activity.in_per_sec, 10);
        assert_eq!(activity.out_per_sec, 3);
    }

    #[test]
    fn disk_activity_is_calculated_from_byte_deltas() {
        let mut backend = MacosBackend::new();
        backend.previous_sample = Some(super::PreviousVmSample {
            collected_at: Instant::now() - Duration::from_secs(2),
            swapins: 100,
            swapouts: 40,
            disk_read_bytes: Some(3_000),
            disk_write_bytes: Some(5_000),
        });

        let activity = backend
            .compute_disk_activity(
                Some(&super::DiskIoSample {
                    read_bytes: 9_000,
                    write_bytes: 11_000,
                }),
                Instant::now(),
            )
            .expect("disk activity should be available");

        assert_eq!(activity.read_bytes_per_sec, 3_000);
        assert_eq!(activity.write_bytes_per_sec, 3_000);
    }

    #[test]
    fn parses_disk_identifier_from_diskutil_plist() {
        let plist = r#"
            <dict>
                <key>DeviceIdentifier</key>
                <string>disk3s2</string>
                <key>ParentWholeDisk</key>
                <string>disk0</string>
            </dict>
        "#;

        assert_eq!(
            parse_disk_identifier_from_plist(plist).as_deref(),
            Some("disk0")
        );
    }

    #[test]
    fn parses_disk_health_from_diskutil_plist() {
        let plist = r#"
            <dict>
                <key>SMARTStatus</key>
                <string>Verified</string>
                <key>SMARTDeviceSpecificKeysMayVaryNotGuaranteed</key>
                <dict>
                    <key>DATA_UNITS_READ_0</key>
                    <integer>2</integer>
                    <key>DATA_UNITS_READ_1</key>
                    <integer>1</integer>
                    <key>DATA_UNITS_WRITTEN_0</key>
                    <integer>9</integer>
                    <key>DATA_UNITS_WRITTEN_1</key>
                    <integer>0</integer>
                    <key>PERCENTAGE_USED</key>
                    <integer>1</integer>
                </dict>
            </dict>
        "#;

        let health = parse_disk_health_from_plist(plist);

        assert_eq!(health.smart_status.as_deref(), Some("Verified"));
        assert_eq!(health.life_used_percent, Some(1));
        assert_eq!(health.life_remaining_percent, Some(99));
        assert_eq!(
            health.total_read_bytes,
            Some((((1_u128 << 32) | 2) * 512_000) as u64)
        );
        assert_eq!(health.total_write_bytes, Some(9 * 512_000));
    }

    #[test]
    fn parses_disk_io_stats_for_matching_disk() {
        let output = r#"
            +-o IOBlockStorageDriver
              |   "Statistics" = {"Operations (Write)"=3047696,"Bytes (Read)"=64934842368,"Bytes (Write)"=63333027840}
              +-o APPLE SSD AP1024Z Media
                |   "BSD Name" = "disk0"
        "#;

        let sample = parse_disk_io_sample(output, "disk0").expect("disk stats should parse");

        assert_eq!(sample.read_bytes, 64_934_842_368);
        assert_eq!(sample.write_bytes, 63_333_027_840);
    }

    #[test]
    fn process_name_helper_returns_none_for_invalid_pid() {
        assert_eq!(read_process_name(-1), None);
    }

    #[test]
    fn process_rusage_fails_for_invalid_pid() {
        assert!(read_process_rusage(-1).is_err());
    }
}
