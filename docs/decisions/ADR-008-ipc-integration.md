# ADR-008: IPC and external integration boundary

- Status: Deferred
- Date: 2026-11-14

## Context
Termora may later expose a versioned integration surface (e.g. for a future TUI file manager or controlled drop-event delivery) over a local IPC mechanism such as Unix Domain Sockets. IPC expands the security and compatibility surface and must not compromise terminal safety.

## Decision
**Deferred until a concrete consumer and validated use case exist.** When implemented, IPC must:
1. Be **versioned**, schema-validated, and size/time-bounded.
2. Enforce **least privilege** (per-user/per-instance access controls as appropriate) with explicit capability boundaries.
3. **Never** provide arbitrary shell/command execution or direct access to internal mutable state.
4. Define session identity, lifecycle, error/cancellation semantics, and compatibility policy.
5. Keep public contracts separate from internal Rust types.

## Alternatives considered
- Build generic plugin/IPC framework early — rejected (YAGNI, security risk).
- Environment-variable or ad-hoc stdio hacks for integrations — likely brittle/insecure; evaluate per use case.

## Consequences
- **Positive:** avoids premature complexity and attack surface.
- **Negative:** no external integration API until designed; future file-manager integration must wait for a stable contract.
- **Follow-up:** superseding ADR with protocol spec, threat model, and conformance tests when a consumer is committed.

## References
- `DESIGN.md` §16, §22 (ADR-008)
- `AGENTS.md` (security, IPC constraints)
