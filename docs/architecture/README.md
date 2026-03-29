# SwapTop Architecture

This directory is the canonical architecture reference for SwapTop.

## Design stance

SwapTop is not a purely uniform cross-platform dashboard.

Different operating systems expose different memory and swap semantics, so:

- data collection is platform-specific
- derived metrics are platform-specific
- some table columns and panels are platform-specific
- UI layout may vary by platform when needed
- metric names should follow native terminology when a forced abstraction would be misleading

The most important implication is that SwapTop should not force every platform into the same exact data model or the same exact screen layout.

Instead, the project should provide:

1. a shared core model for common metrics
2. platform extensions for OS-specific metrics
3. a UI that can render shared and platform-specific views honestly

## What to read next

- Read [`platform-model.md`](platform-model.md) for backend boundaries, shared models, native extensions, and capability handling.
- Read [`app-flow.md`](app-flow.md) for `Event -> Action -> App::update`, state ownership, async boundaries, and terminal-safe error handling.
- Read [`ui-rendering.md`](ui-rendering.md) for rendering layers, widget responsibilities, and platform-aware presentation.
- Read [`testing-and-quality.md`](testing-and-quality.md) for test priorities, CI, and repository hygiene.
- Read [`implementation-plan.md`](implementation-plan.md) for the recommended first milestone and later expansion.

## Recommended project structure

```text
src/
  main.rs
  app.rs
  action.rs
  event.rs
  tui.rs
  cli.rs
  config.rs
  theme.rs

  metrics/
    mod.rs
    common.rs
    linux.rs
    macos.rs
    windows.rs

  state/
    mod.rs
    process.rs
    system.rs
    history.rs
    sort.rs
    search.rs
    selection.rs

  ui/
    mod.rs
    dashboard.rs
    header.rs
    footer.rs
    process_table.rs
    detail.rs
    panels/
      mod.rs
      common.rs
      linux.rs
      macos.rs
      windows.rs

tests/
  integration.rs
  smoke.sh
  fixtures/
    linux/
    macos/
    windows/
```

## Module map

### `main.rs`

Keep the entrypoint thin. It should:

- parse CLI args
- load config
- select the platform backend
- initialize the terminal
- start the main loop
- restore the terminal on exit or panic

It should not own rendering, metric parsing, sorting, filtering, or platform logic beyond backend selection.

### `app.rs`

This is the center of state transitions. It should hold:

- global app state
- current view or mode
- selected process
- sort and search state
- current system snapshot
- current process list
- recent history
- recoverable error state

### `action.rs`

This defines high-level business actions such as quit, refresh, move selection, change sort key, toggle panels, switch tabs, or open details. These are not raw terminal events.

### `event.rs`

This defines low-level external inputs such as keyboard input, mouse input, timer ticks, terminal resize events, backend results, and quit signals.

### `tui.rs`

This owns terminal lifecycle management: raw mode, alternate screen, drawing entrypoints, panic-safe restoration, and cleanup on every exit path.

### `metrics/*`

This layer owns native OS collection and parsing. It should produce domain snapshots, not raw maps or ad hoc strings.

### `state/*`

This layer owns pure or mostly pure transformations such as sorting, filtering, selection, history updates, and rate calculations. It should not call OS APIs.

### `ui/*`

This layer renders immutable state. It should not query OS APIs, parse system outputs, or perform heavy business logic.

## High-level engineering conventions

Patterns worth copying from strong `ratatui + crossterm` projects:

- `main.rs` stays thin
- terminal setup and restore are isolated
- input events are centralized
- business actions are separated from raw key events
- rendering is separated from data collection
- state transitions are easy to test
- tests focus more on state and parsing than pixel-perfect screenshots

SwapTop adds one extra rule on top of those patterns:

> Platform differences are first-class design constraints, not edge cases.
