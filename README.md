<div align="center">

# SwapTop

<p><strong>A cross-platform TUI for monitoring per-app memory usage, system swap usage, and swap activity.</strong></p>

<p>
  <img src="https://img.shields.io/badge/Built%20with-Rust-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/UI-ratatui-blueviolet?style=flat-square" alt="ratatui" />
  <img src="https://img.shields.io/badge/Backend-crossterm-2E8B57?style=flat-square" alt="crossterm" />
  <img src="https://img.shields.io/badge/Status-early%20development-orange?style=flat-square" alt="status" />
  <img src="https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-1f6feb?style=flat-square" alt="Platforms" />
</p>

<p>
  Monitor memory pressure, per-app memory usage, swap usage, and paging activity from your terminal.
</p>

</div>

---

## Overview

SwapTop is a terminal-first system monitor focused on memory and swap visibility.

It is designed to help you:
- inspect per-app memory usage
- understand system-wide swap usage
- observe swap in / swap out activity
- spot memory pressure before it becomes a problem

SwapTop aims to provide a fast, keyboard-driven dashboard for developers, power users, and operators who want a clearer view of memory behavior without leaving the terminal.

## Current status

SwapTop is usable today as an early-stage terminal UI with real native backends on macOS, Linux, and Windows.

What is implemented right now:
- multi-panel TUI layout
- system memory panel
- system swap panel
- swap activity panel
- disk activity panel
- process table with selection
- selected-process detail panel
- keyboard navigation and refresh
- sorting by resident memory, process name, or swap where supported
- macOS native memory / VM activity metrics
- Linux procfs-backed memory / swap / process metrics with `smaps_rollup` enrichment and `/proc/diskstats` disk I/O
- Windows Win32-backed physical memory, commit, working set, private usage, page fault, and system I/O transfer metrics

What is not implemented yet:
- process search
- filtering
- historical sparklines
- JSON snapshot export
- user-selectable themes
- richer Windows paging activity counters

## Why SwapTop?

Most terminal system monitors are excellent at CPU and process inspection, but memory and swap behavior is often harder to understand at a glance.

SwapTop focuses on the questions that matter when a machine starts to feel slow:

- Which app is consuming the most memory?
- Is the system under swap pressure?
- Is swap usage increasing right now?
- Are pages actively moving in or out?
- Which metrics are available on this platform, and what do they actually mean?

Instead of forcing misleading cross-platform abstractions, SwapTop prefers to expose native metrics clearly and honestly.

## Features

### Implemented
- Per-process memory usage table
- System memory summary
- System swap summary
- Swap activity view
- Selected-process detail view
- Fast keyboard-driven navigation
- Sorting by memory, name, and swap where supported
- macOS native metrics panel
- Lightweight terminal UI

### Planned
- Search and filtering
- Historical sparklines
- Refresh interval controls
- JSON snapshot export
- Theme selection
- richer Linux process memory attribution
- richer Windows paging telemetry

## Platform support

Because memory models differ across operating systems, not every metric maps cleanly across macOS, Linux, and Windows.

Current backend status:
- macOS: real metrics backend
- Linux: real procfs backend
- Windows: real Win32 backend

| Feature | Linux | macOS | Windows |
|---|---|---|---|
| Runs today | Real data | Real data | Real data |
| Per-process memory usage | Yes | Yes | Yes |
| System swap usage | Yes | Yes | Commit summary |
| System swap activity | Yes | Yes | No |
| Per-process swap usage | Yes (`VmSwap`) | No | No |
| Swap-aware sort | Yes | No | No |
| Memory compression metrics | No | Yes | No |
| Working set / private usage | No | No | Yes |

### Notes by platform

#### Linux
Linux now uses a native procfs backend. SwapTop currently collects:
- `MemTotal` and `MemAvailable` from `/proc/meminfo`
- swap totals from `/proc/meminfo`
- `pswpin` / `pswpout` from `/proc/vmstat`
- aggregate physical-disk read / write totals from `/proc/diskstats`
- per-process `VmRSS`, `VmSize`, and `VmSwap` from `/proc/[pid]/status`
- per-process `Pss` and `SwapPss` from `/proc/[pid]/smaps_rollup` when available

This makes Linux the only platform today with a direct per-process swap metric in the process table.

#### macOS
macOS is the primary implemented platform today. SwapTop currently collects:
- system memory totals
- swap usage
- swap in / swap out activity
- per-process resident and virtual memory
- native VM metrics such as compressor, compressions, decompressions, pageins, and pageouts

Per-process swap attribution is still limited on macOS. In practice, resident, virtual, and compressor-related metrics are more meaningful than a direct per-process swap number.

#### Windows
Windows now uses a native Win32 backend. SwapTop currently collects:
- physical memory totals and availability
- system commit usage and commit limit
- system commit peak
- system-wide I/O read / write transfer totals and rates
- per-process working set
- per-process private usage
- per-process page fault counts

Windows does not expose a Linux-style per-process swap number here, so SwapTop intentionally shows commit-oriented terminology in the system panel and working-set/private metrics in process views. The disk panel uses system-wide transfer counters rather than per-drive SMART or per-process disk attribution.

## Non-goals

SwapTop is a monitoring tool.

It is **not** intended to:
- create, resize, or remove swap files or swap partitions
- modify VM or kernel tuning
- replace full-featured profilers
- pretend that every OS exposes identical memory semantics

The goal is to present accurate and useful memory information, not to flatten platform differences into misleading labels.

## Screenshots

Coming soon.

## Installation

### From source

```bash
git clone https://github.com/xiue233/swaptop.git
cd swaptop
cargo build --release
```

### Run

```bash
cargo run --release
```

On macOS, Linux, and Windows, this uses the real platform backend.

## Development

### Requirements

* Rust stable
* A modern terminal with ANSI / alternate screen support

### Main stack

* Rust
* ratatui
* crossterm

## Usage

Current keybindings:

| Key       | Action               |
| --------- | -------------------- |
| `q`       | Quit                 |
| `j` / `k` | Move down / up       |
| `g` / `G` | Jump to top / bottom |
| `m`       | Sort by memory       |
| `n`       | Sort by name         |
| `z`       | Sort by swap         |
| `s`       | Sort by disk pressure |
| `r`       | Refresh              |

## Architecture

SwapTop follows a cross-platform design with platform-specific metric backends behind a shared interface.

The canonical architecture documents live under [`docs/architecture/README.md`](docs/architecture/README.md).

Recommended entrypoints:

- [`docs/architecture/README.md`](docs/architecture/README.md)
- [`docs/architecture/platform-model.md`](docs/architecture/platform-model.md)
- [`docs/architecture/app-flow.md`](docs/architecture/app-flow.md)
- [`docs/architecture/ui-rendering.md`](docs/architecture/ui-rendering.md)
- [`docs/architecture/testing-and-quality.md`](docs/architecture/testing-and-quality.md)

```rust
trait MemoryBackend {
    fn system_memory(&self) -> SystemMemory;
    fn system_swap(&self) -> SystemSwap;
    fn processes(&self) -> Vec<ProcessMemory>;
}
```

This keeps the UI layer mostly platform-agnostic while allowing each operating system to use native APIs and native terminology.

## Roadmap

* [x] Basic TUI layout
* [x] Process memory table
* [x] System memory panel
* [x] System swap panel
* [x] Swap in / swap out activity
* [x] Sort by memory / name / swap where supported
* [x] Selected-process detail panel
* [x] macOS native metrics panel
* [x] Linux procfs backend
* [x] Windows Win32 backend
* [ ] Search by process name
* [ ] Historical trend charts
* [ ] Snapshot export
* [ ] Theme selection
* [ ] Windows paging activity

## Contributing

Contributions are welcome.

Especially helpful areas include:

* platform backends
* metric validation
* UI/UX improvements
* documentation
* tests
* packaging and distribution

## License

MIT
