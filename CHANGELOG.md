# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project aims to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) once releases begin.

## [Unreleased]

### Added
- CLI support for loading an explicit config file via `--config <path>` / `--config=<path>` (with `~` expansion) for all modes, falling back to the default config path or built-in defaults when omitted.
- GUI zoom controls: `Ctrl`+`+`/`=` or `Ctrl`+mouse wheel to zoom in/out and `Ctrl`+`0` to reset font size (runtime, per pane).
- Initial repository bootstrap (workspace skeleton, documentation structure, CI baseline, engineering guidelines).
- `AGENTS.md` and `DESIGN.md` baseline documents.
- ADR-001..ADR-009 records (drafts/decisions/evidence updates) and git workflow development guide.
- `rust-toolchain.toml` and GitHub pull request template.
- Phase 0 prototype spikes: `portable-pty` PTY spike and `alacritty_terminal` engine spike with recorded run evidence.
- Phase 1 core foundation in `apps/termora`: config (TOML load/validate/defaults), PTY wrapper, terminal engine adapter (scrollback/title), session coordinator, session manager, input encoding, shell quoting, CLI (`--smoke`, `--cmd`, `--interactive`, `--print-default-config`, `--version`), unit/integration tests.
- Initial GTK4 GUI frontend (`--gui`, default feature): window, terminal drawing area, PTY polling/redraw, basic keyboard input forwarding, resize propagation, and file drag-and-drop insertion (URI list → safely quoted paths, no auto-exec).
- Configurable 16-color ANSI palette in TOML (`[colors]`: `foreground`, `background`, `cursor`, `color0`-`color15`) with hex parsing/validation and per-key defaults for backward compatibility.
- SGR-aware GUI rendering using configured palette and terminal color/attribute resolution (ANSI/indexed/spec colors, bold-as-bright, dim/inverse/hidden handling, and basic italic/underline/strikeout styling where supported).
- Basic GUI shell split support, including nested splits: `Ctrl+Shift+D` (vertical/side-by-side) and `Ctrl+Shift+E` (horizontal/top-bottom), each pane running its own session, with focus navigation via `Ctrl+Shift+Arrow` or `Ctrl+Shift+H/J/K/L` (and click-to-focus, within the immediate split), close/collapse via `Ctrl+Shift+W`, toggle immediate split orientation via `Ctrl+Shift+R`, and swap immediate pane positions via `Ctrl+Shift+S`.
- Top bar shows a dynamic title for the focused pane (terminal title when available, fallback "Termora").
- Clipboard paste support in GUI (`Ctrl+Shift+V`) with bracketed-paste wrapping when the terminal enables bracketed paste mode.
- Pane/session lifecycle improvements: stop pane polling and terminate child process when a split pane is closed, and show `[exited]`/`[failed]` status in the focused pane title when the session ends.
- Basic mouse reporting in GUI (wheel and left-button press/drag/release forwarded when terminal mouse mode is enabled, with SGR/non-SGR encoding and motion reporting when supported). Hold `Shift` to bypass app mouse reporting for local selection/scroll behavior.
- Improved keyboard input handling in GUI for common terminal modes: application cursor keys (DECCKM), application keypad variants (including keypad enter/arrows/home/end where applicable), `Shift+Tab` (backtab), and `Alt+Backspace`.
- Initial hyperlink & text actions: track OSC 8 hyperlinks from terminal cells, render them with underline indication, show pointer cursor/tooltip on hover, and open targets via `Ctrl+Click`. Detection/opening improved with basic `path:line:col` parsing, relative-path resolution via session cwd on Linux (`/proc/<pid>/cwd`, best-effort), and URI scheme hardening (`http(s)`, `file`, `mailto`).
- Selection/copy-paste UX: copy (`Ctrl+Shift+C`) and finalized mouse selection now update primary selection (best-effort, behavior varies by Wayland/X11/compositor); OSC 52 store continues to target system/primary clipboard by type.
- Scrollback UX: added a simple visual scroll-position indicator when history is available and a basic buffer search UI (`Ctrl+Shift+F`, Enter/`Shift+Enter` next/prev, `Esc` close) that finds, highlights the current match, and scrolls to it in the focused pane (including history), with themed search styling.
- Mouse reporting improvement: track pointer position in GUI to map wheel mouse-report events to the hovered cell more accurately (fallback to cursor when unavailable).
- Initial notification/attention and clipboard integration: bell events mark pane attention (`[!]` in title when the pane is not focused), and OSC 52 clipboard store requests are applied to system/primary clipboard (best-effort). `Ctrl+Shift+V` now falls back to image paste by saving clipboard image data to a temporary PNG and inserting its path (raw, bracketed-paste wrapped when enabled) when no text is available.

### Known limitations
- GUI rendering is still basic (text-run rendering with limited shaping/underline-variant fidelity, wide/combining edge cases, and no damage-tracked/high-performance renderer yet); behavior needs manual validation across fonts, apps, and Wayland/X11.
- Mouse reporting is basic (wheel and left-button press/drag/release in app mouse mode) and currently uses a cursor-position fallback for pointer-to-cell mapping in some reporting paths; hold `Shift` for local selection/scroll. Manual GUI verification across Wayland/X11 and mouse-enabled TUI apps is pending.
- Keyboard/mode handling is improved but not complete (no full modifyOtherKeys/Kitty keyboard protocol, limited modifier combinations/reporting, and other advanced input modes remain unimplemented/unverified).
- Hyperlink/path actions are improved but still initial: hover feedback and `Ctrl+Click` opening are best-effort (OSC 8/heuristics), cwd resolution depends on `/proc` (Linux) and process state, `path:line:col` targets open the file without jumping to line/column, and URI opening depends on the desktop environment.
- Notification support is initial (bell attention indicator in title when unfocused); desktop notifications/urgency hints and richer shell-integration-based "command finished" signals are not yet implemented. OSC 52 clipboard load/response handling is not wired.
- Clipboard/selection behavior is improved but not fully consistent across all Wayland/X11 cases (primary selection semantics/compositor support vary); image paste is best-effort (saves clipboard texture to a temporary PNG under `/tmp/opencode` and inserts its path). Apps that expect direct image attachment/clipboard image protocols may not accept a pasted file path.
- Scrollback UX is partial: visual position indicator and basic search (current-match highlight and navigation) are available, but there is no interactive scrollbar, multi-match highlighting, or incremental search UX yet.
- Font fallback, complex text shaping, and Unicode width/combining-emoji fidelity are still limited; rendering is grid-oriented and requires further work and manual validation across fonts/scripts/apps.
- Terminal capabilities, compatibility matrix, selection UX, graphics protocols, and IPC are incomplete or unverified.
