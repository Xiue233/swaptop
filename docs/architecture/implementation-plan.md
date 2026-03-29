# Implementation Plan

This document turns the architecture rules into a practical build order.

## First milestone

Start with a maintainable cross-platform base instead of chasing feature parity too early.

### Common features

- header
- footer
- process table
- system memory summary
- refresh loop
- sorting by name and memory

### Linux

- system swap usage
- swap in and swap out
- per-process swap where available

### macOS

- system swap usage
- resident memory
- footprint
- VM activity summary

### Windows

- process memory basics
- working set
- private or commit-style metrics
- system paging summary where available

This gives SwapTop a useful first version without forcing fake equivalence across platforms.

## Rules that should stay stable during implementation

- platform-specific metrics are first-class
- platform-specific UI is valid and expected
- shared core model plus platform extensions is preferred
- native collection code stays under `metrics/*`
- app behavior flows through `Event -> Action -> App::update`
- state and parser tests matter more than exhaustive full-screen rendering tests

## Future evolution

Once the base architecture is in place, the project can grow into:

- multiple tabs
- process detail view
- historical charts
- search and filter modes
- JSON export
- theme support
- configurable visible columns per platform
- optional remote or embedded data sources

The point of the architecture is to let these features land without collapsing platform distinctions or tangling UI code with backend collection.
