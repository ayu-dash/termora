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
- Early Phase 1 headless core in `apps/termora`: session config, PTY wrapper, terminal engine adapter, session coordinator, smoke run, and initial unit tests.
