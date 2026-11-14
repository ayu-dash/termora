# Termora

> *Forge your workflow. Expand your terminal.*

**Status:** Early Phase 1 foundation — **pre-alpha, headless terminal core only (no GUI yet).**

Termora is a modern, modular Linux terminal emulator written in Rust. The repository currently includes an initial headless core (PTY + terminal engine adapter + session coordination) alongside architecture/planning artifacts; GTK desktop UI and full terminal UX are not implemented yet.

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
cargo run -p termora                      # headless core smoke test
cargo run -p termora -- --cmd "echo hi"   # run a shell command via PTY/core session
```

> **Note:** this does not launch a GUI terminal window yet. GTK4/system dependencies and desktop integration will be documented and integrated as ADR-001/GUI work progresses (blocked in some environments pending verified packages).

## Documentation
- [DESIGN.md](DESIGN.md) — design and architecture baseline
- [AGENTS.md](AGENTS.md) — development guidelines
- [docs/](docs/) — architecture, decisions (ADRs), development, testing

## License
MIT — see [LICENSE](LICENSE).
