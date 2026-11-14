# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project aims to follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html) once releases begin.

## [Unreleased]

### Added
- Initial repository bootstrap (workspace skeleton, documentation structure, CI baseline, engineering guidelines).
- `AGENTS.md` and `DESIGN.md` baseline documents.
- ADR-001..ADR-009 records (drafts/decisions/evidence updates) and git workflow development guide.
- `rust-toolchain.toml` and GitHub pull request template.
- Phase 0 prototype spikes: `portable-pty` PTY spike and `alacritty_terminal` engine spike with recorded run evidence.
- Phase 1 core foundation in `apps/termora`: config (TOML load/validate/defaults), PTY wrapper, terminal engine adapter (scrollback/title), session coordinator, session manager, input encoding, shell quoting, CLI (`--smoke`, `--cmd`, `--interactive`, `--print-default-config`, `--version`), unit/integration tests.
- Initial GTK4 GUI frontend (`--gui`, default feature): window, terminal drawing area, PTY polling/redraw, basic keyboard input forwarding, and resize propagation (basic implementation).

### Known limitations
- GUI is an early implementation (basic text rendering, limited key/mode handling, no clipboard/DnD/tabs/split/search/selection UI yet); runtime behavior needs broader validation.
- Terminal capabilities, compatibility matrix, font shaping, graphics protocols, and IPC are incomplete or unverified.
