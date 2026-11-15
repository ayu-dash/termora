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
cargo run -p termora -- [--config <path>]                  # interactive session in a TTY (Unix); smoke test in non-TTY
cargo run -p termora -- --config ~/.config/termora/config.toml --gui
cargo run -p termora -- --gui                               # launch GTK4 terminal window (basic)
cargo run -p termora -- --interactive|-i                    # force interactive host-terminal session
cargo run -p termora -- --cmd "echo hi"                     # run a shell command via PTY/core session
cargo run -p termora -- -e "ls -la"                         # execute command via PTY/core session
cargo run -p termora -- --smoke                             # headless core smoke test
cargo run -p termora -- --print-default-config
cargo run -p termora -- --help
```

Use `--config <path>` (or `--config=<path>`, supports `~`) to load a specific config file for any mode; if omitted, Termora uses `~/.config/termora/config.toml` when present, otherwise built-in defaults.

> **GUI:** built with GTK4 (feature `gui`, enabled by default). Requires GTK4 development/runtime libraries available on the system (verified with `pkg-config --modversion gtk4`). The current GUI provides a basic terminal view with configurable 16-color ANSI palette and SGR-aware rendering (colors and common text attributes such as bold/bright, dim, italic, underline/strikeout where supported), keyboard input forwarding (including common application cursor/keypad modes, `Shift+Tab`, and `Alt+Backspace`), PTY polling/resize, file drag-and-drop (URI list → safely quoted path insertion, no auto-exec), and basic shell splits including nested splits (`Ctrl+Shift+D` vertical, `Ctrl+Shift+E` horizontal) with focus navigation (`Ctrl+Shift+Arrow` or `Ctrl+Shift+H/J/K/L`, plus click-to-focus), close focused pane/collapse split (`Ctrl+Shift+W`), toggle immediate split orientation (`Ctrl+Shift+R`), and swap immediate pane positions (`Ctrl+Shift+S`). Basic mouse reporting is forwarded to apps when mouse mode is enabled (wheel and left-button press/drag/release, motion when supported); hold `Shift` to bypass reporting for local selection/scroll. Initial hyperlink/action support includes OSC 8 hyperlinks (underlined, hover cursor/tooltip) and heuristic URL/path detection with `Ctrl+Click` to open, including basic `path:line:col` parsing, best-effort relative-path resolution via session cwd on Linux, and URI scheme hardening. Bell attention is indicated in the focused pane title (`[!]`) when unfocused, and OSC 52 clipboard store events are integrated with the system clipboard (best-effort). Mouse-report wheel events use tracked pointer position when available. `Ctrl+Shift+C` and finalized selections update primary selection (best-effort across Wayland/X11), and `Ctrl+Shift+V` pastes text (with bracketed paste when enabled) or falls back to image paste by saving clipboard image data to a temporary PNG and inserting its path (raw, wrapped in bracketed paste when enabled). A simple visual scroll-position indicator is shown when history is available, and basic buffer search is available via `Ctrl+Shift+F` (Enter: next, `Shift+Enter`: previous, `Esc`: close) to find, highlight, and scroll to matches in the focused pane. Zoom is supported per pane: `Ctrl`+`+`/`=` or `Ctrl`+mouse wheel to zoom in/out, and `Ctrl`+`0` to reset (runtime only). Rendering fidelity/compatibility/UX are still evolving and require manual validation across environments.

## Configuration

Termora loads `~/.config/termora/config.toml` when present (falling back to defaults). Generate a starting point with:

```bash
cargo run -p termora -- --print-default-config
```

Example color palette override:

```toml
[colors]
foreground = "#dcdcdc"
background = "#121217"
cursor = "#dcdcdc"

color0 = "#000000"
color1 = "#cd3131"
color2 = "#0dbc79"
color3 = "#e5e510"
color4 = "#2472c8"
color5 = "#bc3fbc"
color6 = "#11a8cd"
color7 = "#e5e5e5"
color8 = "#666666"
color9 = "#f14c4c"
color10 = "#23d18b"
color11 = "#f5f543"
color12 = "#3b8eea"
color13 = "#d670d6"
color14 = "#29b8db"
color15 = "#ffffff"
```

Color values accept `#RGB`, `#RRGGBB`, or `#RRGGBBAA` (alpha ignored). Existing configs without a `[colors]` section continue to use built-in defaults.

## Documentation
- [DESIGN.md](DESIGN.md) — design and architecture baseline
- [AGENTS.md](AGENTS.md) — development guidelines
- [docs/](docs/) — architecture, decisions (ADRs), development, testing

## License
MIT — see [LICENSE](LICENSE).
