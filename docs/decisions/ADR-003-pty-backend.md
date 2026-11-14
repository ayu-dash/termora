# ADR-003: PTY and process backend

- Status: Needs evaluation
- Date: 2026-11-14

## Context
Termora must create PTYs, spawn the configured/default user shell, exchange I/O as a byte stream, propagate terminal size changes, observe child exit/signals, and clean up resources deterministically without blocking the GUI. Correct handling of controlling TTY/process groups, environment (`TERM`, `COLORTERM`, working directory), and edge cases is critical for compatibility and reliability.

## Decision
**Needs evaluation (no final selection yet; prototype evidence added).** Compare and prototype:
1. **`portable-pty`** — leading candidate for a higher-level PTY abstraction with reduced unsafe boilerplate.
2. **Direct POSIX/Linux implementation** using `nix`/`libc` (`openpty`/`posix_openpt`, `fork`/`exec`, `ioctl(TIOCSWINSZ)`, signal/waitpid handling) — fallback if finer lifecycle control is required.

Evaluation must verify:
- Correct initial size and resize propagation (cols/rows, pixel size if needed).
- Shell spawn behavior (login/interactive expectations configurable later), working directory, and environment propagation.
- Non-blocking integration with the UI (via worker/thread model per ADR-004).
- Child exit status collection, signal behavior, and guaranteed cleanup (FDs, child processes, no orphans/zombies).
- Behavior under large output and rapid resize/close sequences.
- License, maintenance, and API stability for the exact version.

### Prototype evidence (2026-11-14, Linux)
- Spike: `prototypes/pty-spike` using `portable-pty = "0.9.0"` (resolved with `anyhow = "1.0.102"` at spike time).
- Verified in run: `openpty` (24x80), spawn `sh -lc` command with `TERM=xterm-256color`, reader thread + writer, `resize` to 30x100, output capture, child exit status collection (`code: 0`), and expected output markers (`READY`, `SPIKE_OK`).
- Not yet verified: signal semantics/process-group edge cases, long-running stress/large-output bounds, login-shell behavior across shells, Wayland/X11 GUI integration, license/dependency audit for selected app version, and `try_wait`/drain shutdown races under load. Status remains **Needs evaluation** pending broader verification.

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
