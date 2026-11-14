# Termora

> *Forge your workflow. Expand your terminal.*

**Status:** Early Phase 1 foundation — **pre-alpha, functional headless/interactive terminal core (GUI window pending system dependencies).**

Termora is a modern, modular Linux terminal emulator written in Rust. The repository currently includes a working headless core (PTY + terminal engine adapter + session coordination, scrollback, config, input/quoting helpers, session manager) and a Unix interactive host-terminal mode; GTK desktop UI and full graphical terminal UX are not implemented yet.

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
cargo run -p termora -- --interactive|-i    # force interactive host-terminal session
cargo run -p termora -- --cmd "echo hi"     # run a shell command via PTY/core session
cargo run -p termora -- -e "ls -la"         # execute command via PTY/core session
cargo run -p termora -- --smoke             # headless core smoke test
cargo run -p termora -- --print-default-config
cargo run -p termora -- --help
```

> **Note:** a native GTK terminal window is not launched yet. GUI work (ADR-001/005) is currently blocked in environments missing verified GTK4 development packages/`pkg-config`; the headless and interactive modes exercise the real PTY+engine+session core.

## Documentation
- [DESIGN.md](DESIGN.md) — design and architecture baseline
- [AGENTS.md](AGENTS.md) — development guidelines
- [docs/](docs/) — architecture, decisions (ADRs), development, testing

## License
MIT — see [LICENSE](LICENSE).
