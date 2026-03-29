# Testing And Quality

SwapTop should test state and metric correctness more heavily than full-screen rendering details.

## Testing priorities

High-value Rust TUI projects usually do not depend primarily on brittle full-screen snapshot tests. SwapTop should follow the same pattern.

### 1. Unit tests for pure state logic

Prioritize tests for:

- sorting
- filtering
- search matching
- selection movement
- pagination
- history trimming
- delta and rate calculations
- column visibility logic
- capability-based panel selection

### 2. Parser and backend fixture tests

Use fixture files to validate parsing and mapping.

Linux fixture candidates:

- `/proc/meminfo`
- `/proc/vmstat`
- `/proc/[pid]/status`
- `/proc/[pid]/smaps_rollup`

macOS fixture candidates:

- `vm_stat` output
- `sysctl vm.swapusage` output
- sampled task info payloads where practical

Windows fixture candidates:

- captured structured values from Win32 memory APIs
- mock process counter values
- paging or commit counter snapshots

### 3. Integration tests

Cover end-to-end flows such as:

- app starts
- initial data load succeeds
- one tick updates state
- app quits cleanly
- capability flags affect visible state correctly

### 4. Light rendering tests

Only test high-value rendering behavior, for example:

- correct headers appear
- Linux-only swap columns appear only when supported
- macOS footprint panels appear only when supported
- footer shows error status

Avoid huge pixel-perfect golden tests for every screen.

## What must be tested especially well

Because SwapTop has platform-specific data and UI differences, these areas matter most:

- capability detection
- platform-specific column selection
- platform-specific panel selection
- safe fallback when a metric is unavailable
- stable sorting when some rows do not have a value
- rate calculations across refresh intervals
- partial backend failure handling
- stable view state after refresh
- native labels that do not mislead across platforms

## Code style conventions

General conventions:

- keep functions short and focused
- prefer explicit names over clever names
- avoid mixing rendering, state mutation, and metric collection
- prefer plain structs and enums over deep trait hierarchies unless justified

Backend parsing should return well-defined domain structs, not generic string maps.

Prefer:

```rust
fn parse_vm_stat(text: &str) -> anyhow::Result<MacosVmStat>
```

Avoid:

```rust
fn parse_vm_stat(text: &str) -> HashMap<String, String>
```

## Repository hygiene

The repository should include a solid baseline early:

- `.github/workflows/ci.yml`
- `.rustfmt.toml`
- `CHANGELOG.md`
- `ROADMAP.md`
- `CONTRIBUTING.md`
- `LICENSE`
- `justfile` or `Makefile`

Recommended release profile:

```toml
[profile.release]
strip = true
codegen-units = 1
lto = "fat"
```

## CI baseline

Minimum useful checks:

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --all-targets --all-features`

Recommended matrix when backends mature:

- `ubuntu-latest`
- `macos-latest`
- `windows-latest`
