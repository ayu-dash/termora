# ADR-009: Git workflow model (early phase)

- Status: Accepted
- Date: 2026-11-14

## Context
Termora is in Phase 0 with a solo/small-team bootstrap context and no release process yet. The repository needs a clear, low-friction workflow that keeps `main` stable, supports incremental verified changes, and can evolve as collaboration grows. `AGENTS.md`/`DESIGN.md` allow either a simplified Gitflow or trunk-based workflow, provided one model is chosen consistently.

## Decision
Adopt a **lightweight trunk-based workflow** for the early phase:
- `main` is the stable trunk and release/tag source.
- Work happens on short-lived branches from `main`: `feature/<scope>`, `fix/<scope>`, `refactor/<scope>`, `docs/<scope>`, `test/<scope>`.
- Changes are integrated via PR (or disciplined self-review when solo) only after required checks pass (`fmt`, `clippy`, `check`, `test`, and relevant docs/tests).
- Use Conventional Commits and keep commits/PRs scoped to one logical change.
- Releases use annotated tags and SemVer once versioned releases begin.

Revisit and supersede this ADR if the project adopts **simplified Gitflow** (`main` + `develop` + `release/*` + `hotfix/*`) due to parallel integration or release-management needs.

## Alternatives considered
- **Simplified Gitflow now:** clearer release/integration staging, but adds branch overhead not yet needed in solo Phase 0.
- **Ad-hoc branching/direct commits:** lowest friction, but weak auditability and higher risk to trunk stability.

## Consequences
- **Positive:** simple process, fast iteration, clear CI-gated trunk, easy to document and follow now.
- **Negative:** less structure for parallel release trains; may require migration to Gitflow later.
- **Follow-up:** keep `CONTRIBUTING.md` aligned; create a superseding ADR if the model changes.

## References
- `AGENTS.md` (Git workflow, DoD)
- `DESIGN.md` §20, §22 (ADR-009)
- `CONTRIBUTING.md`
