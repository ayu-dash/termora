# ADR-003: PTY and process backend

- Status: Needs evaluation
- Date: 2026-11-14

## Context
Termora must create PTYs, spawn the configured/default user shell, exchange I/O as a byte stream, propagate terminal size changes, observe child exit/signals, and clean up resources deterministically without blocking the GUI. Correct handling of controlling TTY/process groups, environment (`TERM`, `COLORTERM`, working directory), and edge cases is critical for compatibility and reliability.

## Decision
**Needs evaluation (no final selection yet).** Compare and prototype:
1. **`portable-pty`** — leading candidate for a higher-level, cross-platform-oriented PTY abstraction with reduced unsafe boilerplate.
2. **Direct POSIX/Linux implementation** using `nix`/`libc` (`openpty`/`posix_openpt`, `fork`/`exec`, `ioctl(TIOCSWINSZ)`, signal/waitpid handling) — fallback if finer lifecycle control is required.

Evaluation must verify:
- Correct initial size and resize propagation (cols/rows, pixel size if needed).
- Shell spawn behavior (login/interactive expectations configurable later), working directory, and environment propagation.
- Non-blocking integration with the UI (via worker/thread model per ADR-004).
- Child exit status collection, signal behavior, and guaranteed cleanup (FDs, child processes, no orphans/zombies).
- Behavior under large output and rapid resize/close sequences.
- License, maintenance, and API stability for the exact version.

## Alternatives considered
- **`tokio`/async PTY/process crates:** evaluate only if they fit the chosen event-loop architecture; avoid adding an async runtime without demonstrated need (see ADR-004).
- **Ad-hoc `Command` pipes:** insufficient for full terminal semantics (no proper PTY behavior).

## Consequences
- **Positive:** a proven backend reduces low-level lifecycle bugs and speeds Phase 1.
- **Negative/risks:** abstraction leaks or missing controls; direct POSIX path increases implementation and safety burden.
- **Mitigations:** define a narrow PTY backend contract, add lifecycle/cleanup integration tests early, and keep PTY code isolated from GTK/renderer.

## References
- `DESIGN.md` §5.3, §9, §10, §17
- Linux `pty(7)`, relevant `ioctl`/termios documentation (verify for target kernels/environments)
- Backend crate documentation for exact evaluated versions (to be recorded)
