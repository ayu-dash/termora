# Testing Strategy (Baseline)

> Phase 0 bootstrap: no feature tests yet beyond workspace sanity checks.

## Planned layers
- **Unit tests:** config parsing/validation, URI parsing, shell path quoting/escaping, input mapping, session state transitions, buffer bounds.
- **Integration tests (PTY):** spawn shell, I/O round-trip, resize, child exit/signals, cleanup, working directory, environment.
- **Compatibility tests:** interactive shells and TUI apps (Bash, Zsh, Fish, Neovim/Vim, Tmux, htop/btop, SSH, Python/Node REPL) against documented capabilities.
- **Desktop integration tests:** clipboard and drag-and-drop (single/multiple/folder, special filenames, Wayland/X11 targets).
- **Performance measurements:** startup, idle memory, throughput, large output/scrollback, resize responsiveness (evidence-based, no fabricated numbers).
- **Security regression:** quoting/injection, malformed URIs/sequences/payloads, resource limits.

## Quality gates
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
```
Record actual results in PRs/reports; do not claim unrun tests as passing.
