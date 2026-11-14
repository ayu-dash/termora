# Prototypes (Phase 0)

Isolated spikes for ADR validation. These are **not** production code and may not be part of the default workspace until promoted.

## Planned spikes
- `pty-spike/` — PTY spawn, read/write, resize, cleanup (ADR-003/004)
- `engine-spike/` — terminal engine byte-stream/state evaluation (ADR-002)
- `gtk-spike/` — GTK4 window/input/DnD/dispatch feasibility (ADR-001/004/005)

## Notes
- Add dependencies only for the spike under evaluation; record exact versions and findings in the relevant ADR.
- Do not couple spikes to `apps/termora` internals.
- GUI spikes require appropriate Linux system dependencies (document when verified).
- Promote code into the main workspace only after design review and acceptance criteria are met.
