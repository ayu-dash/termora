# Architecture Decision Records (ADRs)

This directory records significant, hard-to-reverse technical decisions for Termora.

## Status
- ADR-001: GUI framework (GTK4?) — **Proposed** (`ADR-001-gui-framework.md`)
- ADR-002: Terminal engine — **Needs evaluation** (`ADR-002-terminal-engine.md`)
- ADR-003: PTY backend — **Needs evaluation** (`ADR-003-pty-backend.md`)
- ADR-004: I/O and concurrency model — **Needs evaluation** (`ADR-004-io-concurrency.md`)
- ADR-005: Rendering strategy — **Needs evaluation** (`ADR-005-rendering-strategy.md`)
- ADR-006: Terminfo/capability (`TERM`, `COLORTERM`) strategy — **Needs evaluation** (`ADR-006-terminfo-capability-policy.md`)
- ADR-007: First graphics protocol — **Deferred** (`ADR-007-graphics-protocol.md`)
- ADR-008: IPC requirements and permission model — **Deferred** (`ADR-008-ipc-integration.md`)
- ADR-009: Git workflow model (trunk-based vs simplified Gitflow) — **Accepted** (`ADR-009-git-workflow-model.md`)

## Template
Create new records as `ADR-NNN-short-title.md` using:

```markdown
# ADR-NNN: Decision title

- Status: Proposed | Accepted | Superseded | Deprecated
- Date: YYYY-MM-DD

## Context

## Decision

## Alternatives considered

## Consequences

## References
```

Do not silently change accepted decisions; create a superseding ADR.
