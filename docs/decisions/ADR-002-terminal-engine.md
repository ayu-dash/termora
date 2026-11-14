# ADR-002: Terminal emulation engine

- Status: Needs evaluation
- Date: 2026-11-14

## Context
Termora must correctly process incremental PTY byte streams (VT/ANSI/xterm-compatible behavior as claimed), maintain screen/grid/cursor/attributes/scrollback/alternate screen/modes, support Unicode/cell-width semantics, and expose state suitable for rendering and input-mode decisions. Writing and maintaining a full VT parser/emulator from scratch is high-risk and out of early scope; an established engine should be used behind a stable internal adapter.

## Decision
**Needs evaluation (no final selection yet).** Evaluate and prototype at least:
1. **`alacritty_terminal`** (Rust, used by Alacritty ecosystem) — leading candidate for Rust integration and practical maturity.
2. **`libvterm`** (C library, via Rust bindings/FFI) — alternative for dedicated emulation behavior, with FFI/build/safety trade-offs.

Selection criteria (must be evidenced):
- Emulation coverage for required modes/sequences (basic text/CSI/OSC handling as needed), scrollback, alternate screen, mouse reporting modes, resize semantics.
- API quality for feeding bytes, querying grid/state/damage, and supporting deterministic tests.
- Fit with chosen renderer and UI architecture (no leakage of engine types across the app).
- Unicode/wide-char behavior and compatibility observations.
- License, maintenance activity, versioning stability, and dependency footprint.
- Effort to implement a **Terminal Engine Adapter** boundary.

## Alternatives considered
- **`libvterm`** as primary (if adapter/behavior/licensing proves superior).
- **Other Rust VTE/emulation crates** (evaluate case-by-case; verify completeness and maintenance).
- **From-scratch parser/emulator:** rejected for early phases due to correctness risk and opportunity cost (reconsider only with strong justification).

## Consequences
- **Positive (with a mature engine):** faster path to correctness, focus on PTY/UI/integration quality.
- **Negative/risks:** upstream API churn, behavior quirks, capability gaps; mitigated by adapter isolation, contract tests, and documented `TERM`/capability policy (ADR-006).
- **Hard rule:** renderer must not parse raw PTY bytes; engine types must not become Termora public API unless explicitly decided.

## References
- `DESIGN.md` §5.1, §6.1, §8.4, §12
- Engine/library documentation and source for the exact evaluated versions (to be recorded)
- Prototype compatibility notes: `docs/testing/compatibility-matrix.md` (future)
