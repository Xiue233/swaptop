# App Flow

SwapTop should separate external inputs, business actions, and state transitions.

## Event to action to update

Use this flow:

```text
crossterm input / timer / backend result
    -> Event
    -> map Event to Action
    -> app.update(Action)
    -> draw(app)
```

Why this matters:

- input handling stays centralized
- state transitions are testable
- hidden widget-side effects are reduced
- remappable keybindings stay feasible

## `Event`

`Event` represents low-level external inputs.

Typical cases:

- keyboard input
- mouse input
- timer ticks
- terminal resize
- metrics updated
- backend error
- quit signal

Example:

```rust
pub enum Event {
    Tick,
    Key(crossterm::event::KeyEvent),
    Mouse(crossterm::event::MouseEvent),
    Resize(u16, u16),
    MetricsUpdated,
    Error(String),
    Quit,
}
```

`Event` should collect signals from the outside world. It should not directly mutate UI state.

## `Action`

`Action` represents meaningful app operations rather than raw input.

Typical cases:

- quit
- refresh now
- move up or down
- page up or down
- change sort key
- toggle help
- move between tabs
- start or clear search
- open the selected process
- navigate back

Example:

```rust
pub enum Action {
    Quit,
    RefreshNow,
    Tick,
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    SortByMemory,
    SortBySwap,
    SortByName,
    ToggleHelp,
    NextTab,
    PrevTab,
    SearchStart,
    SearchClear,
    OpenSelectedProcess,
    Back,
}
```

This layer makes behavior easier to test and extend.

## Central app state

Prefer one central `App` state:

```rust
pub struct App {
    pub running: bool,
    pub platform: PlatformKind,
    pub current_view: View,
    pub sort_key: SortKey,
    pub descending: bool,
    pub selected_index: usize,
    pub search: SearchState,
    pub system: Option<SystemSnapshot>,
    pub processes: Vec<ProcessSnapshot>,
    pub history: HistoryState,
    pub errors: Vec<String>,
    pub capabilities: Capabilities,
}
```

Prefer:

- one main app state
- one event loop
- channels only for background metric collection when needed

Avoid spreading state across many `Arc<Mutex<...>>` values unless concurrency genuinely requires it.

## Async versus sync

Use async where it helps the event and sampling layer:

- timer-driven refreshes are natural
- background collection can avoid blocking redraws
- future export or remote metrics features remain easier to add
- `crossterm` event streams fit async patterns well

Keep rendering and state transformations synchronous and pure when possible.

A practical rule:

- async for event loop and metric collection
- sync for rendering and state updates

## Terminal lifecycle and errors

SwapTop must always restore the terminal correctly.

Rules:

- all exit paths restore terminal state
- panic hooks restore terminal state
- backend metric errors are surfaced in the UI when possible
- one failed metric read does not necessarily crash the whole app

Recommended approach:

- use `anyhow` for application-level error propagation
- use explicit backend error enums when detailed handling matters
- show recoverable backend issues in a footer or status area

`tui.rs` should own:

- raw mode enable and disable
- alternate screen enter and leave
- terminal backend creation
- draw entrypoints
- cleanup on normal exit and panic
