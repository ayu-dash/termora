# Git Workflow

This document reflects the current workflow decision in `docs/decisions/ADR-009-git-workflow-model.md`.

## Model (current)
- **Lightweight trunk-based** (early/solo phase)
- `main`: stable trunk, source for tags/releases
- Short-lived branches from `main`: `feature/<scope>`, `fix/<scope>`, `refactor/<scope>`, `docs/<scope>`, `test/<scope>`

## Branching
```bash
git switch main
git pull --ff-only origin main
git switch -c feature/<scope>
```
Keep branches focused on one logical change. Delete branches after merge.

## Commits
- Conventional Commits: `<type>(<scope>): <description>`
- Types: `feat`, `fix`, `refactor`, `docs`, `test`, `perf`, `build`, `ci`, `style`, `chore`, `revert`
- One logical change per commit; include tests/docs when relevant.

## Required checks before merge
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo check --workspace --all-features
cargo test --workspace --all-features
```
Adjust for actual workspace/features; do not claim unrun checks as passing.

## Pull requests / integration
- PRs should include: summary, motivation, changes, architecture/SOLID impact (if relevant), testing performed, docs updates, breaking changes/limitations.
- Merge only with green CI and completed review (self-review acceptable while solo).
- Use a consistent merge strategy (document when chosen); do not rewrite `main` history.

## Releases (when applicable)
- Semantic Versioning (`MAJOR.MINOR.PATCH`)
- Annotated tags (`vX.Y.Z`), changelog/release notes, build/test status, known limitations.

## Evolution
If parallel integration/release needs grow, supersede ADR-009 with simplified Gitflow (`main`, `develop`, `release/*`, `hotfix/*`) and update this document.
