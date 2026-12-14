# Termora

> *Forge your workflow. Expand your terminal.*

**Status:** Early Phase 1 — **pre-alpha, functional core and initial GTK4 terminal window (basic).**

Termora is a modern, modular Linux terminal emulator written in Rust. The repository includes a working terminal core (PTY + terminal engine adapter + session coordination, scrollback, config, input/quoting helpers, session manager), Unix interactive host-terminal mode, and an initial GTK4 GUI window with basic rendering/input/resize integration. Full terminal compatibility and desktop UX are still in progress.

## Vision
Build a correct, compatible, responsive, secure, and extensible Linux terminal emulator with native desktop integration, designed to stand on its own and (later) serve as a foundation for external integrations.

## Current repository state
- `apps/termora` — terminal core and CLI (`config`, `pty`, `terminal`, `session`, input/shell helpers), interactive/headless modes, and an initial GTK4 GUI (`--gui`, feature `gui`)
- `docs/` — architecture overview, ADRs (001–009), development/testing docs, and feature plans/specs
- `prototypes/` — isolated Phase 0 spike sources and notes (PTY/engine/GTK evaluation artifacts)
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

## Install (Linux x86_64)

After a GitHub Release has been published, download and run its installer:

```bash
curl -fL https://github.com/ayu-dash/termora/releases/latest/download/install.sh \
  -o install-termora.sh
sh install-termora.sh
```

The installer downloads the prebuilt binary, verifies its SHA-256 checksum,
installs it to `~/.local/bin/termora`, and adds a desktop launcher under
`$XDG_DATA_HOME/applications` (or `~/.local/share/applications` when
`XDG_DATA_HOME` is unset). Rust/Cargo and GTK4 development packages are not
required. Termora still needs GTK4 runtime libraries from the Linux
distribution. Add `~/.local/bin` to `PATH` to launch it from a terminal if it
is not already there. Releases are built by GitHub Actions when a `vX.Y.Z` tag
is pushed. Update the workspace package version to match the tag before
publishing a release.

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

### GUI (GTK4, basic)
Built with GTK4 (`gui` feature, enabled by default). Requires GTK4 development/runtime libraries (e.g. verify with `pkg-config --modversion gtk4`).

Current capabilities (evolving, manual validation pending across Wayland/X11, fonts, shells, and TUI apps):
- **Terminal view:** basic text rendering with configurable 16-color ANSI palette and SGR-aware colors/attributes (bold-as-bright, dim/inverse/hidden; italic/underline/strikeout where supported), PTY polling/redraw, resize propagation.
- **Input:** keyboard forwarding including common app cursor/keypad modes, `Shift+Tab`, and `Alt+Backspace`; basic mouse reporting (wheel, left press/drag/release, motion when enabled) with `Shift` to bypass for local selection/scroll.
- **Clipboard & paste:** `Ctrl+Shift+V` text paste with bracketed paste when enabled; image paste fallback saves clipboard image to a temporary PNG and inserts its path (best-effort). `Ctrl+Shift+C` and finalized selection update primary selection (best-effort). OSC 52 store integrated with system/primary clipboard (best-effort).
- **Selection & scrollback:** local selection/auto-scroll basics, visual scroll-position indicator, buffer search `Ctrl+Shift+F` (Enter next, `Shift+Enter` previous, `Esc` close).
- **Splits & focus:** nested splits `Ctrl+Shift+D` (vertical) / `Ctrl+Shift+E` (horizontal), close `Ctrl+Shift+W`, toggle orientation `Ctrl+Shift+R`, swap `Ctrl+Shift+S`, focus navigation `Ctrl+Shift+Arrow` or `Ctrl+Shift+H/J/K/L` and click-to-focus.
- **Zoom:** per-pane runtime zoom `Ctrl`+`+`/`=` or `Ctrl`+mouse wheel, reset `Ctrl`+`0`.
- **Hyperlinks & actions:** OSC 8 underline/hover/tooltip and heuristic URL/path detection with `Ctrl+Click` to open (basic `path:line:col` parsing, best-effort cwd resolution on Linux, URI scheme hardening).
- **Attention/title:** focused pane title updates (terminal title, `[exited]`/`[failed]`, `[!]` bell attention when unfocused).
- **Drag and drop:** file/URI drop inserts safely quoted path(s) into the shell (no auto-exec).

Limitations remain in rendering fidelity/shaping/Unicode width, full keyboard/mouse protocols, hyperlink line/column jumping, clipboard consistency across compositors, search UX, and compatibility claims. See [CHANGELOG.md](CHANGELOG.md#known-limitations).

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
