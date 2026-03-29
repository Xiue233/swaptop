---
name: swaptop-architecture
description: Architecture guidance for SwapTop, a cross-platform Rust TUI for memory and swap visibility. Use when designing or changing metrics backends, shared data models, event flow, state updates, UI rendering, platform-specific behavior, testing strategy, or engineering conventions.
---

# SwapTop Architecture Skill

Use this skill when working on SwapTop architecture, backend boundaries, TUI rendering, or tests.

## Core rules

- Treat platform-specific metrics as first-class design constraints.
- Keep OS-specific collection code under `metrics/*` and out of rendering code.
- Prefer a shared core model plus platform extensions over fake cross-platform equivalence.
- Drive behavior through `Event -> Action -> App::update`.
- Test state transitions, capability decisions, and parser logic more heavily than full-screen rendering.

## Read the right document for the task

- For the overall architecture, module map, and recommended project layout, read `docs/architecture/README.md`.
- For shared models, capabilities, native metrics, and backend traits, read `docs/architecture/platform-model.md`.
- For event handling, update flow, async boundaries, and error handling, read `docs/architecture/app-flow.md`.
- For rendering boundaries, shared vs platform-specific widgets, and UI code style, read `docs/architecture/ui-rendering.md`.
- For testing priorities, CI, release hygiene, and repository standards, read `docs/architecture/testing-and-quality.md`.
- For sequencing work into a maintainable first version, read `docs/architecture/implementation-plan.md`.

## Working defaults

- Keep `main.rs` thin.
- Keep one central app state unless concurrency truly demands more.
- Use explicit capability checks for unsupported, unavailable, and temporarily failed metrics.
- Prefer native terminology when a forced abstraction would mislead the user.
