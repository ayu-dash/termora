# Architecture Overview

> Status: living summary (early implementation). See [`../../DESIGN.md`](../../DESIGN.md) for the design baseline and [`../decisions/`](../decisions/) for ADRs.

This document summarizes the current high-level boundaries in the repository. It is not a complete or final architecture description.

## Current boundaries (implemented/in progress)
- **CLI & application entry (`apps/termora/src/main.rs`, `interactive`)** — argument parsing, config loading/dispatch, interactive host-terminal and headless modes.
- **GUI (`apps/termora/src/gui/`)** — GTK4 window/composition and terminal drawing/input/selection/split behavior (basic, evolving).
- **Configuration (`config`)** — TOML config parsing/validation/defaults and session config resolution.
- **Terminal session (`session`, `session_manager`)** — session lifecycle coordination between PTY I/O and terminal engine state/events.
- **Terminal engine adapter (`terminal`)** — VT/terminal state processing boundary over `alacritty_terminal` (incremental byte stream, modes, viewport/render data).
- **PTY backend (`pty`)** — PTY/process spawn, I/O, resize, and cleanup via `portable-pty`.
- **Input/shell helpers (`input`, `shell`)** — key/mouse encoding helpers and safe shell quoting for inserted paths.
- **Color/render helpers (`term_colors`)** — palette/indexed/spec color resolution for rendering.

## Notes
- Prototypes in `prototypes/` are isolated Phase 0 evaluation artifacts, not production paths.
- Many compatibility, rendering, desktop-integration, and protocol behaviors are partial and require validation; avoid treating this overview as proof of full support.
