# Phase 0 — Prototype & Evaluation Plan

> **Purpose:** de-risk core architectural decisions before production implementation.  
> **Status:** historical plan with recorded spike artifacts; implementation has progressed beyond Phase 0, but ADRs/evaluations should still be treated as evidence-based (not all decisions are fully closed).  
> **Rule:** prototypes must be isolated, measurable, and feed ADR acceptance; do not merge spikes into production paths without review.

## Environment prerequisites (verify per machine)
- Rust stable toolchain + `rustfmt`/`clippy` (see `rust-toolchain.toml`)
- Linux development environment with display server access (Wayland and/or X11) for GUI/DnD tests
- System packages for chosen GUI stack **only after** ADR-001 direction is tested (e.g. GTK4 dev libraries) — document exact packages when verified
- Standard build tools (`pkg-config`, compiler toolchain) as required by dependencies

## Registry signals (unverified, recorded 2026-11-14 via `cargo search`)
| Crate | Observed latest (search) | Relevance |
|---|---|---|
| `alacritty_terminal` | 0.26.0 | ADR-002 candidate (terminal engine) |
| `portable-pty` | 0.9.0 | ADR-003 candidate (PTY backend) |
| `vte` | 0.15.0 | Parser component (often used with terminal emulators; evaluate role vs full engine) |

> These are **not** selected versions. Before adoption: read docs/changelog for exact version, check MSRV, license, transitive deps, and API fit.

## Prototype spikes

### P0-A: GUI & desktop integration (ADR-001)
**Goal:** prove GTK4 (+GDK) viability for Termora's UI/event model.
- Minimal window + custom drawing area/viewport placeholder
- Resize handling with (cols, rows) recalculation hooks from font/cell metrics (stub metrics acceptable)
- Keyboard and mouse event capture (modifiers, focus)
- Clipboard read/write smoke test
- Drag-and-drop: receive file URIs/lists (single/multiple/folder), inspect raw payload formats
- Wayland run + X11 run (if available) and note differences
**Evidence:** short notes in ADR-001, screenshots/logs only if useful, list of required system packages and API/version findings.

**Status (2026-11-14):** blocked in current environment (no `pkg-config`, GTK4 dev packages not detected; Wayland session present). Requires verified system dependencies before compile/run spike.

### P0-B: PTY lifecycle (ADR-003, ADR-004)
**Goal:** validate spawn, I/O, resize, and cleanup independent of GUI.
- Spawn user shell (configurable command) attached to PTY
- Non-blocking read loop (thread) → bounded channel → consumer; write path for input
- Initial size + dynamic resize (`TIOCSWINSZ` path via backend)
- Child exit observation and deterministic cleanup (FDs, worker shutdown, reap)
- Stress: large output (`yes`, `cat` large file) and rapid resize/close
**Evidence:** integration-style test script/harness notes, observed behavior, failure modes, crate API assessment.

### P0-C: Terminal engine adapter (ADR-002)
**Goal:** validate byte-stream feeding, state access, and rendering-relevant queries.
- Feed incremental chunks (simulate split escape sequences)
- Basic text, colors/SGR (as supported), cursor moves, alternate screen, scrollback behavior
- Resize interaction with engine grid
- Inspect/state snapshot API suitability for a renderer (damage/dirty info if available)
- Compare candidate(s): `alacritty_terminal` vs `libvterm` (and role of `vte` if relevant) on same scenarios
**Evidence:** compatibility notes against a small sequence corpus and manual runs (vim/tmux smoke in spike context), adapter boundary sketch.

### P0-D: Rendering path feasibility (ADR-005)
**Goal:** determine a correct initial draw strategy in GTK4 context.
- Render a fixed grid of styled cells from a mock terminal snapshot
- Font loading/metrics and cell sizing; basic wide-char placeholder handling
- Coalesced redraw (timer/frame) vs naive invalidation
- Measure rough responsiveness under simulated high update rates (profiling hooks later)
**Evidence:** chosen drawing API (GSK/Cairo/custom), text stack findings (Pango/etc.), open issues.

### P0-E: Capability/terminfo policy groundwork (ADR-006)
**Goal:** define truthful baseline.
- Inventory capabilities implied by chosen engine/features in P0-C
- Draft initial `TERM`/`COLORTERM` policy (conservative) and documentation matrix template
- Plan verification cases for shells/TUI apps

## Exit criteria for Phase 0 (architecture gate)
- ADR-001..006 updated with: decision status, evidence, chosen versions (if any), licenses, trade-offs, and consequences
- Clear module/crate extraction decision (remain single crate vs extract `termora-terminal`/`termora-pty`/etc.)
- Documented system dependencies and developer setup updates
- CI remains green; no unverified compatibility/performance claims

## Suggested execution order
1. P0-B (PTY) and P0-C (engine) in parallel conceptually (both can be CLI/test-harness driven)
2. P0-A (GTK) once system deps available; integrate dispatch model findings with P0-B
3. P0-D (rendering) informed by P0-A/P0-C
4. P0-E synthesized from outcomes
