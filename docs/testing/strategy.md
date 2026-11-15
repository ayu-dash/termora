# Testing Strategy

> Living baseline. Automated coverage is growing, but many compatibility, GUI, desktop-integration, and performance behaviors still require manual validation.

## Current automated coverage (representative)
- **Unit tests:** config parsing/validation/defaults, input/mouse encoding helpers, shell quoting, color/SGR resolution, terminal/engine behavior, etc.
- **Integration tests (PTY/session):** basic spawn/command execution, resize, lifecycle/cleanup paths (see `apps/termora/tests/`).

## Planned / ongoing layers
- **Expanded unit tests:** URI parsing/actions, buffer/search edge cases, selection behavior, additional mode/state transitions.
- **Integration tests (PTY):** richer I/O, signals/exit semantics, working directory/environment, stress/large output.
- **Compatibility tests:** interactive shells and TUI apps (Bash, Zsh, Fish, Neovim/Vim, Tmux, htop/btop, SSH, Python/Node REPL) against documented capabilities.
- **Desktop integration tests:** clipboard/primary selection and drag-and-drop (single/multiple/folder, special filenames, Wayland/X11 targets).
- **Performance measurements:** startup, idle memory, throughput, large output/scrollback, resize responsiveness (evidence-based).
- **Security regression:** quoting/injection, malformed URIs/sequences/payloads, resource limits.

## Quality gates
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
```
Record actual results in PRs/reports; do not claim unrun tests as passing. Manual GUI verification should be noted separately when not automated.
