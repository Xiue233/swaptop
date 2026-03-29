use std::{
    error::Error,
    ffi::c_void,
    io,
    mem::{MaybeUninit, size_of},
    path::Path,
    time::Instant,
};

use super::{
    MetricsBackend,
    common::{
        Capabilities, MemorySummary, PlatformKind, PlatformProcessExt, PlatformSystemExt,
        ProcessMemorySummary, ProcessSnapshot, SwapSummary, SystemSnapshot, WindowsProcessExt,
        WindowsSystemExt,
    },
};

type Bool = i32;
type Dword = u32;
type Ntstatus = i32;
type SizeT = usize;
type Handle = *mut c_void;
type Wchar = u16;

const FALSE: Bool = 0;
const STATUS_INFO_LENGTH_MISMATCH: Ntstatus = -1_073_741_820;
const PROCESS_QUERY_LIMITED_INFORMATION: Dword = 0x1000;
const PROCESS_VM_READ: Dword = 0x0010;
const PROCESS_RIGHTS: Dword = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
const PROCESS_NAME_CAPACITY: usize = 1024;
const SYSTEM_PERFORMANCE_INFORMATION_CLASS: Dword = 2;
const SYSTEM_PERFORMANCE_IO_BUFFER_SIZE: usize = 512;
const IO_READ_TRANSFER_OFFSET: usize = 8;
const IO_WRITE_TRANSFER_OFFSET: usize = 16;
const IO_TRANSFER_FIELD_SIZE: usize = size_of::<u64>();

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CloseHandle(handle: Handle) -> Bool;
    fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> Bool;
    fn OpenProcess(desired_access: Dword, inherit_handle: Bool, process_id: Dword) -> Handle;
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: Dword,
        exe_name: *mut Wchar,
        size: *mut Dword,
    ) -> Bool;
}

#[link(name = "psapi")]
unsafe extern "system" {
    fn K32EnumProcesses(process_ids: *mut Dword, bytes: Dword, needed: *mut Dword) -> Bool;
    fn K32GetPerformanceInfo(buffer: *mut PerformanceInformation, size: Dword) -> Bool;
    fn K32GetProcessMemoryInfo(
        process: Handle,
        counters: *mut ProcessMemoryCountersEx,
        size: Dword,
    ) -> Bool;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(
        system_information_class: Dword,
        system_information: *mut c_void,
        system_information_length: Dword,
        return_length: *mut Dword,
    ) -> Ntstatus;
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: Dword,
    dw_memory_load: Dword,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[repr(C)]
struct PerformanceInformation {
    cb: Dword,
    commit_total: SizeT,
    commit_limit: SizeT,
    commit_peak: SizeT,
    physical_total: SizeT,
    physical_available: SizeT,
    system_cache: SizeT,
    kernel_total: SizeT,
    kernel_paged: SizeT,
    kernel_nonpaged: SizeT,
    page_size: SizeT,
    handle_count: Dword,
    process_count: Dword,
    thread_count: Dword,
}

#[repr(C)]
struct ProcessMemoryCountersEx {
    cb: Dword,
    page_fault_count: Dword,
    peak_working_set_size: SizeT,
    working_set_size: SizeT,
    quota_peak_paged_pool_usage: SizeT,
    quota_paged_pool_usage: SizeT,
    quota_peak_non_paged_pool_usage: SizeT,
    quota_non_paged_pool_usage: SizeT,
    pagefile_usage: SizeT,
    peak_pagefile_usage: SizeT,
    private_usage: SizeT,
}

pub struct WindowsBackend {
    previous_sample: Option<PreviousSystemIoSample>,
}

impl WindowsBackend {
    pub const fn new() -> Self {
        Self {
            previous_sample: None,
        }
    }
}

impl MetricsBackend for WindowsBackend {
    fn platform(&self) -> PlatformKind {
        PlatformKind::Windows
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            per_process_swap: false,
            system_swap_usage: true,
            swap_activity: false,
            memory_compression: false,
            footprint_metric: false,
            working_set_metric: true,
        }
    }

    fn sample_system(&mut self) -> Result<SystemSnapshot, Box<dyn Error>> {
        let memory = query_memory_status()?;
        let performance = query_performance_info()?;
        let commit_limit_bytes = pages_to_bytes(performance.commit_limit, performance.page_size);
        let commit_total_bytes = pages_to_bytes(performance.commit_total, performance.page_size);
        let commit_available_bytes = commit_limit_bytes.saturating_sub(commit_total_bytes);
        let commit_peak_bytes = pages_to_bytes(performance.commit_peak, performance.page_size);
        let total_bytes = memory.ull_total_phys;
        let available_bytes = memory.ull_avail_phys;
        let collected_at = Instant::now();
        let disk_sample = query_system_io_totals().ok();
        let disk_activity = self.compute_disk_activity(disk_sample.as_ref(), collected_at);

        self.previous_sample = Some(PreviousSystemIoSample {
            collected_at,
            disk_read_bytes: disk_sample.as_ref().map(|sample| sample.read_bytes),
            disk_write_bytes: disk_sample.as_ref().map(|sample| sample.write_bytes),
        });

        Ok(SystemSnapshot {
            platform: PlatformKind::Windows,
            collected_at,
            memory: MemorySummary {
                total_bytes,
                used_bytes: total_bytes.saturating_sub(available_bytes),
                available_bytes,
            },
            swap: Some(SwapSummary {
                total_bytes: commit_limit_bytes,
                used_bytes: commit_total_bytes,
            }),
            activity: None,
            platform_ext: PlatformSystemExt::Windows(WindowsSystemExt {
                commit_limit_bytes: Some(commit_limit_bytes),
                commit_total_bytes: Some(commit_total_bytes),
                commit_available_bytes: Some(commit_available_bytes),
                commit_peak_bytes: Some(commit_peak_bytes),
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

        for pid in enumerate_processes()? {
            let Some(process) = sample_process(pid) else {
                continue;
            };
            processes.push(process);
        }

        Ok(processes)
    }
}

impl WindowsBackend {
    fn compute_disk_activity(
        &self,
        current_sample: Option<&SystemIoSample>,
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
struct PreviousSystemIoSample {
    collected_at: Instant,
    disk_read_bytes: Option<u64>,
    disk_write_bytes: Option<u64>,
}

struct SystemIoSample {
    read_bytes: u64,
    write_bytes: u64,
}

#[derive(Clone, Copy)]
struct DiskActivity {
    read_bytes_per_sec: u64,
    write_bytes_per_sec: u64,
}

fn query_memory_status() -> Result<MemoryStatusEx, io::Error> {
    let mut memory = MaybeUninit::<MemoryStatusEx>::zeroed();
    unsafe {
        (*memory.as_mut_ptr()).dw_length = size_of::<MemoryStatusEx>() as Dword;
        if GlobalMemoryStatusEx(memory.as_mut_ptr()) == FALSE {
            return Err(io::Error::last_os_error());
        }
        Ok(memory.assume_init())
    }
}

fn query_performance_info() -> Result<PerformanceInformation, io::Error> {
    let mut performance = MaybeUninit::<PerformanceInformation>::zeroed();
    unsafe {
        (*performance.as_mut_ptr()).cb = size_of::<PerformanceInformation>() as Dword;
        if K32GetPerformanceInfo(
            performance.as_mut_ptr(),
            size_of::<PerformanceInformation>() as Dword,
        ) == FALSE
        {
            return Err(io::Error::last_os_error());
        }
        Ok(performance.assume_init())
    }
}

fn query_system_io_totals() -> Result<SystemIoSample, io::Error> {
    let mut buffer_len = SYSTEM_PERFORMANCE_IO_BUFFER_SIZE;

    loop {
        let mut buffer = vec![0u8; buffer_len];
        let mut returned_length = 0u32;
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PERFORMANCE_INFORMATION_CLASS,
                buffer.as_mut_ptr().cast(),
                buffer.len() as Dword,
                &mut returned_length,
            )
        };

        if status >= 0 {
            return parse_system_io_sample(&buffer);
        }

        if status == STATUS_INFO_LENGTH_MISMATCH {
            buffer_len = returned_length
                .max((buffer_len * 2) as u32)
                .try_into()
                .unwrap_or(buffer_len * 2);
            continue;
        }

        return Err(io::Error::other(format!(
            "NtQuerySystemInformation(SystemPerformanceInformation) failed: {status:#x}"
        )));
    }
}

fn parse_system_io_sample(buffer: &[u8]) -> Result<SystemIoSample, io::Error> {
    let required_len = IO_WRITE_TRANSFER_OFFSET + IO_TRANSFER_FIELD_SIZE;
    if buffer.len() < required_len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "SystemPerformanceInformation buffer too small",
        ));
    }

    Ok(SystemIoSample {
        read_bytes: read_u64_le(buffer, IO_READ_TRANSFER_OFFSET)?,
        write_bytes: read_u64_le(buffer, IO_WRITE_TRANSFER_OFFSET)?,
    })
}

fn enumerate_processes() -> Result<Vec<u32>, io::Error> {
    let mut capacity = 1024usize;

    loop {
        let mut buffer = vec![0u32; capacity];
        let mut needed = 0u32;
        unsafe {
            if K32EnumProcesses(
                buffer.as_mut_ptr(),
                (buffer.len() * size_of::<u32>()) as Dword,
                &mut needed,
            ) == FALSE
            {
                return Err(io::Error::last_os_error());
            }
        }

        let count = needed as usize / size_of::<u32>();
        if count < buffer.len() {
            buffer.truncate(count);
            buffer.retain(|pid| *pid != 0);
            return Ok(buffer);
        }

        capacity *= 2;
    }
}

fn sample_process(pid: u32) -> Option<ProcessSnapshot> {
    let process = ProcessHandle::open(pid).ok()?;
    let counters = query_process_memory(process.raw()).ok()?;
    let name = query_process_name(process.raw()).unwrap_or_else(|| pid.to_string());
    let working_set_bytes = counters.working_set_size as u64;
    let private_usage_bytes = counters.private_usage as u64;
    let page_fault_count = counters.page_fault_count;

    Some(ProcessSnapshot {
        pid,
        name,
        memory: ProcessMemorySummary {
            resident_bytes: working_set_bytes,
            virtual_bytes: None,
            swap_bytes: None,
        },
        platform_ext: PlatformProcessExt::Windows(WindowsProcessExt {
            working_set_bytes: Some(working_set_bytes),
            private_usage_bytes: Some(private_usage_bytes),
            page_fault_count: Some(page_fault_count),
        }),
    })
}

fn read_u64_le(buffer: &[u8], offset: usize) -> Result<u64, io::Error> {
    let bytes = buffer
        .get(offset..offset + IO_TRANSFER_FIELD_SIZE)
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "missing u64 field"))?;
    let array: [u8; IO_TRANSFER_FIELD_SIZE] = bytes
        .try_into()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid u64 slice"))?;
    Ok(u64::from_le_bytes(array))
}

fn query_process_memory(process: Handle) -> Result<ProcessMemoryCountersEx, io::Error> {
    let mut counters = MaybeUninit::<ProcessMemoryCountersEx>::zeroed();
    unsafe {
        (*counters.as_mut_ptr()).cb = size_of::<ProcessMemoryCountersEx>() as Dword;
        if K32GetProcessMemoryInfo(
            process,
            counters.as_mut_ptr(),
            size_of::<ProcessMemoryCountersEx>() as Dword,
        ) == FALSE
        {
            return Err(io::Error::last_os_error());
        }
        Ok(counters.assume_init())
    }
}

fn query_process_name(process: Handle) -> Option<String> {
    let mut buffer = vec![0u16; PROCESS_NAME_CAPACITY];
    let mut length = buffer.len() as Dword;
    unsafe {
        if QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) == FALSE {
            return None;
        }
    }

    let full_path = String::from_utf16_lossy(&buffer[..length as usize]);
    let path = Path::new(&full_path);
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .or(Some(full_path))
}

const fn pages_to_bytes(pages: usize, page_size: usize) -> u64 {
    (pages as u64).saturating_mul(page_size as u64)
}

fn rate_per_sec(current: u64, previous: u64, elapsed: f64) -> u64 {
    ((current.saturating_sub(previous) as f64) / elapsed).round() as u64
}

struct ProcessHandle(Handle);

impl ProcessHandle {
    fn open(pid: u32) -> Result<Self, io::Error> {
        let handle = unsafe { OpenProcess(PROCESS_RIGHTS, FALSE, pid) };
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }

    const fn raw(&self) -> Handle {
        self.0
    }
}

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
