# Platform Model

SwapTop should model memory and swap data in a way that is honest about platform differences.

## Shared core plus platform extensions

Do not force every operating system into one rigid structure with identical semantics.

Use:

1. shared base types for metrics that truly mean the same thing
2. platform-specific extension payloads for native detail

This supports:

- one common rendering entrypoint
- consistent handling of core metrics
- room for native metrics without inventing fake equivalences
- clearer UX when two platforms expose similarly named but materially different values

## Recommended shared types

```rust
pub enum PlatformKind {
    Linux,
    Macos,
    Windows,
}

pub struct SystemSnapshot {
    pub platform: PlatformKind,
    pub collected_at: std::time::Instant,
    pub memory: MemorySummary,
    pub swap: Option<SwapSummary>,
    pub activity: Option<SwapActivity>,
    pub platform_ext: PlatformSystemExt,
}

pub struct ProcessSnapshot {
    pub pid: u32,
    pub name: String,
    pub memory: ProcessMemorySummary,
    pub platform_ext: PlatformProcessExt,
}

pub enum PlatformSystemExt {
    Linux(LinuxSystemExt),
    Macos(MacosSystemExt),
    Windows(WindowsSystemExt),
    None,
}

pub enum PlatformProcessExt {
    Linux(LinuxProcessExt),
    Macos(MacosProcessExt),
    Windows(WindowsProcessExt),
    None,
}
```

Shared types like `SystemSnapshot`, `ProcessSnapshot`, `MemorySummary`, `SwapSummary`, `SwapActivity`, and `MetricAvailability` should live in `metrics/common.rs`.

## Backend boundaries

Keep almost all OS-specific system code under `metrics/*`.

Examples:

- `metrics/linux.rs`: `/proc/meminfo`, `/proc/vmstat`, `/proc/[pid]/status`, `/proc/[pid]/smaps_rollup`, Linux-only derived values such as `VmSwap`
- `metrics/macos.rs`: `sysctl vm.swapusage`, `vm_stat`, task APIs, resident size, phys footprint, compression-related values
- `metrics/windows.rs`: physical memory, commit summary, process working set, private usage, and paging-related system counters where they can be collected reliably

The backend layer should:

- collect native OS metrics
- parse native outputs or API results
- produce domain snapshots
- normalize fields only when the semantics are actually compatible

The backend layer should not:

- decide final UI layout
- mutate UI state directly
- hide unavailable metrics behind fake zero values

## Recommended backend trait

Keep the common interface small and explicit:

```rust
pub trait MetricsBackend {
    fn platform(&self) -> PlatformKind;

    fn sample_system(&mut self) -> anyhow::Result<SystemSnapshot>;

    fn sample_processes(&mut self) -> anyhow::Result<Vec<ProcessSnapshot>>;
}
```

Optional capability discovery can live beside it:

```rust
pub trait MetricsCapabilities {
    fn supports_per_process_swap(&self) -> bool;
    fn supports_swap_activity(&self) -> bool;
    fn supports_memory_compression(&self) -> bool;
}
```

This keeps the sampling path predictable while still letting the UI render native detail.

## Capability model

Capability handling should be explicit because support varies by platform.

```rust
pub struct Capabilities {
    pub per_process_swap: bool,
    pub system_swap_usage: bool,
    pub swap_activity: bool,
    pub memory_compression: bool,
    pub footprint_metric: bool,
    pub working_set_metric: bool,
}
```

Use capability checks to decide:

- which columns to show
- which panels to show
- which sort modes are valid
- which labels to use

A metric state can be:

- supported
- unsupported
- unavailable right now
- temporarily failed

Those states should stay distinct in both app logic and UI.

For example, if per-process swap is unsupported on the current platform, `SortBySwap` should be disabled, fall back explicitly, or show a message. It should never silently treat every row as zero.

## Platform-specific UI implications

Different platforms should not be forced into the same exact process table or detail panel.

Design presentation as:

- common base columns
- platform extension columns
- common base panels
- platform extension panels

Examples:

### Linux

- per-process swap column
- `VmSwap`
- `Pss` and `SwapPss` from `smaps_rollup` where readable
- direct swap in and swap out counters
- procfs-derived metrics

### macOS

- footprint column
- resident column
- compression-related panels
- VM activity panel
- system swap usage without pretending per-process swap has Linux-level fidelity

### Windows

- working set column
- private usage column
- commit summary and headroom
- commit peak and page fault counts
- paging-related system counters where they are available reliably
- Windows-native terminology
