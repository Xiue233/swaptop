# UI Rendering

SwapTop's UI should be layered, capability-aware, and explicit about platform-specific presentation differences.

## Rendering boundaries

The UI layer should:

- receive immutable state
- lay out widgets
- render tables, headers, footers, and panels
- choose which columns or panels to show based on capabilities and current view state

The UI layer should not:

- query OS APIs
- parse procfs, `sysctl`, or Win32 output
- perform heavy business logic
- mutate the data model directly

## Layered rendering structure

Use a rendering shape like this:

```text
draw(frame, app)
  -> render_header(...)
  -> render_dashboard(...)
     -> render_system_panel(...)
     -> render_process_table(...)
     -> render_detail_panel(...)
  -> render_footer(...)
```

This keeps layout logic readable and makes platform-specific sections easier to isolate.

## Shared and platform-specific UI

SwapTop should support two levels of presentation.

### Shared UI

Widgets that make sense everywhere:

- process list
- system summary
- refresh status
- search indicators
- sort indicators
- generic memory columns where supported

### Platform-specific UI

Widgets or columns that should appear only when a platform can support them honestly.

- Linux: per-process swap, `VmSwap`, `Pss`/`SwapPss`, direct swap activity counters
- macOS: footprint, resident, compressed or compressor-related panels, VM activity
- Windows: working set, private usage, commit summary, commit peak, and paging-related counters where available

The goal is clarity, not symmetry. Different operating systems may have different tables, side panels, or detail views.

## Recommended module split

- `ui/dashboard.rs`: overall layout
- `ui/header.rs`: app title, status, refresh indicators
- `ui/footer.rs`: key hints, errors, transient status
- `ui/process_table.rs`: shared process table rendering
- `ui/detail.rs`: selected-process detail view
- `ui/panels/common.rs`: shared system panels
- `ui/panels/linux.rs`: Linux-only panels
- `ui/panels/macos.rs`: macOS-only panels
- `ui/panels/windows.rs`: Windows-only panels

## Capability-driven rendering rules

Use explicit capability and availability checks to decide visibility.

That means:

- unsupported fields are hidden or labeled unavailable
- temporarily failed fields are not rewritten as zeros
- sort controls should reflect whether a sort mode is valid
- labels should follow native platform terminology where needed

The UI should never imply a false equivalence between metrics that differ across platforms.

## UI code style

Keep rendering functions focused and data-driven.

Prefer:

```rust
fn render_process_table(frame: &mut Frame, area: Rect, state: &ProcessTableView)
```

Avoid functions that reach into global state or system APIs during render.

Do not mix:

- rendering
- state mutation
- metric collection

If view models are needed, build them before render and pass them in explicitly.
