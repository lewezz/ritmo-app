# ADR-001 — AppKit UI from Rust with objc2

Date: 2026-12-28 · Status: accepted

**Decision.** `objc2` 0.6.5, `objc2-foundation` and `objc2-app-kit` 0.3.2, `block2`
0.6.2 and `dispatch2` 0.3.1. Native controls with Auto Layout, no nibs, no Xcode. The
API was checked in the sources of those versions and in the official `objc2` example.

**Consequences and rules.**

- `objc2-app-kit` is used without its default features, which linked CloudKit, Core
  Data and other unused frameworks. Using a new class means adding its feature.
- A single `Controller` (the delegate) lives for the whole process, which makes it a
  valid weak target for every control.
- AppKit can call back synchronously: no `RefCell` borrow is held while calling it.
- `panic = "abort"`: a panic cannot unwind through AppKit frames. Whatever was
  confirmed to the user is already on disk.
- Worker events arrive through the main queue. That queue is not drained while one of
  its blocks runs: never call `terminate:` from a block if a save must finish first.
- Every visible text is in `strings.rs`. English only for now; other languages later.
- Target macOS 14 (`.cargo/config.toml`), arm64 only. Intel is untested.
