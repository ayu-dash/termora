# Contributing to Termora

Termora is in **Phase 0 (bootstrap)**. Contributions should prioritize correctness, clear architecture boundaries, and verifiable changes.

## Prerequisites
- Linux development environment
- Rust toolchain via [rustup](https://rustup.rs/) (stable)
- Git

System GUI dependencies (GTK4, etc.) will be added when the stack is finalized (ADR-001).

## Getting started
```bash
git clone <repository-url>
cd termora
cargo check --workspace --all-features
cargo test --workspace --all-features
```

## Workflow
- Keep `main` stable (lightweight trunk-based model for early phase, see `docs/decisions/ADR-009-git-workflow-model.md`).
- Create short-lived branches from `main`: `feature/<scope>`, `fix/<scope>`, `refactor/<scope>`, `docs/<scope>`, `test/<scope>` (kebab-case).
- One logical change per commit/PR. Integrate only after required checks pass.
- Revisit via a superseding ADR if adopting simplified Gitflow (`develop`/`release/*`/`hotfix/*`) becomes necessary.

## Conventional Commits
Format: `<type>(<scope>): <description>`

Types: `feat`, `fix`, `refactor`, `docs`, `test`, `perf`, `build`, `ci`, `style`, `chore`, `revert`.

Examples:
- `feat(pty): spawn configured login shell`
- `fix(renderer): preserve wide unicode cell alignment`
- `docs(architecture): document PTY lifecycle`

## Quality checks
Run before opening/merging a PR:
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
```
Do not claim checks passed if they were not run.

## Pull requests
Include: summary/motivation, changes, architecture impact, SOLID/design review (when relevant), testing performed, documentation updates, and known limitations/breaking changes.

## Architecture & decisions
- Follow [AGENTS.md](AGENTS.md) and [DESIGN.md](DESIGN.md).
- Record significant decisions as ADRs in `docs/decisions/`.
- Do not add dependencies or change boundaries without evaluation and documentation.
