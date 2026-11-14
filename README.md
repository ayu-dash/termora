# Termora

> *Forge your workflow. Expand your terminal.*

**Status:** Phase 0 (research & architecture bootstrap) — **pre-alpha, no runnable terminal emulator yet.**

Termora is a planned modern, modular Linux terminal emulator written in Rust. This repository is currently in the bootstrap/planning stage: architecture and engineering foundations are being established before feature implementation.

## Vision
Build a correct, compatible, responsive, secure, and extensible Linux terminal emulator with native desktop integration, designed to stand on its own and (later) serve as a foundation for external integrations.

## Current repository state
- `AGENTS.md` — engineering guidelines for contributors/agents
- `DESIGN.md` — baseline architecture and product design
- Initial workspace and documentation skeleton (Phase 0)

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

## Build (bootstrap)
Requires a Rust toolchain (`rustup`, stable).

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
cargo run -p termora
```

> System dependencies (e.g. GTK4 development packages) will be documented once the GUI stack is finalized (ADR-001).

## Documentation
- [DESIGN.md](DESIGN.md) — design and architecture baseline
- [AGENTS.md](AGENTS.md) — development guidelines
- [docs/](docs/) — architecture, decisions (ADRs), development, testing

## License
MIT — see [LICENSE](LICENSE).
