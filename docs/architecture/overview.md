# Architecture Overview (Bootstrap)

> Status: placeholder aligned with Phase 0. See [`../../DESIGN.md`](../../DESIGN.md) for the current baseline.

This document will be updated as implementation begins to reflect the actual module boundaries, dependency directions, and data flows.

## Planned boundaries
- **Application/GUI (GTK)** — composition root, windows, event loop integration
- **Terminal session** — session lifecycle coordination
- **Terminal engine adapter** — VT/state processing boundary (engine to be selected via ADR-002)
- **PTY backend & I/O bridge** — process/PTY lifecycle and byte-stream transport (ADR-003/004)
- **Renderer** — draws terminal state snapshots (no VT parsing)
- **Desktop integration** — clipboard, drag and drop (safe, no auto-exec)
- **Configuration** — defaults, parsing, validation, migration

No production terminal features are implemented yet.
