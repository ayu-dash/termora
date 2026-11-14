# Termora

> *Forge your workflow. Expand your terminal.*

**Status:** Early Phase 1 — **pre-alpha, functional core and initial GTK4 terminal window (basic).**

Termora is a modern, modular Linux terminal emulator written in Rust. The repository includes a working terminal core (PTY + terminal engine adapter + session coordination, scrollback, config, input/quoting helpers, session manager), Unix interactive host-terminal mode, and an initial GTK4 GUI window with basic rendering/input/resize integration. Full terminal compatibility and desktop UX are still in progress.

## Vision
Build a correct, compatible, responsive, secure, and extensible Linux terminal emulator with native desktop integration, designed to stand on its own and (later) serve as a foundation for external integrations.

## Current repository state
- `apps/termora` — core modules (`config`, `pty`, `terminal`, `session`) and a headless smoke run (`cargo run -p termora`)
- `docs/` — architecture, ADRs (001–009), development/testing docs, prototype notes
- `prototypes/` — isolated Phase 0 spikes (PTY/engine/GTK placeholders & evidence)
- `AGENTS.md`, `DESIGN.md` — engineering and design baselines

## Priorities (in order)
1. Terminal emulation correctness and interactive CLI compatibility
2. PTY and shell/process lifecycle
3. Input, output, resize, scrollback, rendering
4. Linux desktop integration (clipboard, drag and drop)
5. Graphics protocol support (incremental, tested)
6. Versioned IPC/API for external integrations (only when a concrete use case exists)

## Non-goals for early phases
- Full file manager implementation
- New shell implementation
- From-scratch VT/ANSI parser without strong justification
- Claiming Wayland/X11/GPU/protocol/app compatibility without implementation and tests

## Build & run (current)
Requires a Rust toolchain (`rustup`, stable).

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features

# Run Termora
cargo run -p termora                        # interactive session in a TTY (Unix); smoke test in non-TTY
cargo run -p termora -- --gui               # launch GTK4 terminal window (basic)
cargo run -p termora -- --interactive|-i    # force interactive host-terminal session
cargo run -p termora -- --cmd "echo hi"     # run a shell command via PTY/core session
cargo run -p termora -- -e "ls -la"         # execute command via PTY/core session
cargo run -p termora -- --smoke             # headless core smoke test
cargo run -p termora -- --print-default-config
cargo run -p termora -- --help
```

> **GUI:** built with GTK4 (feature `gui`, enabled by default). Requires GTK4 development/runtime libraries available on the system (verified with `pkg-config --modversion gtk4`). The current GUI provides a basic terminal view, keyboard input forwarding, PTY polling/resize, and drag-and-drop of files (URI list → safely quoted path insertion, no auto-exec). Rendering/compatibility/UX are still evolving and require manual validation across environments.

## Documentation
- [DESIGN.md](DESIGN.md) — design and architecture baseline
- [AGENTS.md](AGENTS.md) — development guidelines
- [docs/](docs/) — architecture, decisions (ADRs), development, testing

## License
MIT — see [LICENSE](LICENSE).
