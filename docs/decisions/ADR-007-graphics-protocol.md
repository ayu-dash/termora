# ADR-007: First graphics protocol support

- Status: Deferred
- Date: 2026-11-14

## Context
Termora may support inline terminal graphics after core terminal correctness and rendering stability are established. Candidate protocols (e.g. Kitty Graphics Protocol, Sixel, iTerm2 Inline Images) differ in capability, complexity, ecosystem usage, and testability. Graphics payloads introduce parsing, memory, and security considerations.

## Decision
**Deferred.** No protocol will be implemented or advertised until:
1. Core terminal/session/rendering/input pipelines are stable (post-Phase 2/3 baseline as applicable).
2. A concrete target protocol is selected based on user need, specification clarity, testability, and integration cost.
3. Resource limits (size/dimensions/memory/cache), malformed-payload handling, and lifecycle are designed and tested.

## Alternatives considered
- Implement Kitty/Sixel/iTerm2 immediately — rejected (premature; increases risk to core correctness).
- Never support graphics — possible if out of product scope, but architecture should not preclude careful addition.

## Consequences
- **Positive:** preserves focus on terminal emulator fundamentals and security.
- **Negative:** no inline image protocol support in early phases; must be communicated as a limitation.
- **Follow-up:** create a new/superseding ADR when prioritized, with conformance and security test plans.

## References
- `DESIGN.md` §14, §22 (ADR-007)
- Official specifications for the selected protocol (only when evaluated/implemented)
