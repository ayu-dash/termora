# ADR-005: Rendering strategy

- Status: Needs evaluation
- Date: 2026-11-14

## Context
Termora must render terminal grid state (cells, colors/attributes, cursor, selection, wide/combining characters, future image placements) accurately and efficiently. The renderer must consume terminal state (not parse raw PTY bytes), integrate with GTK4 presentation, and handle font discovery/shaping/fallback correctly. GPU acceleration is a possible optimization but not a starting requirement.

## Decision
**Needs evaluation.** Start from a **correct, simple, CPU-oriented cell/grid rendering path** with partial invalidation/batching, then optimize based on profiling.

Prototype/evaluation tracks:
1. **Drawing backend:** GTK/GSK render nodes, Cairo, or custom drawing within GTK widgets — determine API fit, text/glyph control, and performance.
2. **Text/font stack:** evaluate Pango/HarfBuzz/FreeType/Fontconfig integration appropriate for GTK4 to ensure correct metrics, shaping, fallback, emoji/ligatures policy, and stable cell-width calculations.
3. **Update model:** damage tracking/dirty regions or coalesced frame redraws driven by engine state changes.
4. **GPU acceleration:** defer; consider only if profiling shows unmet performance targets and complexity is justified.

Acceptance for a chosen path (Phase 1+ evidence): correct glyph placement for ASCII/Unicode/wide chars, no UI freeze on large output, measurable redraw behavior, and clean separation from engine/PTY.

## Alternatives considered
- **Generic text widgets (e.g. GtkTextView):** unsuitable for VT grid semantics, alternate screen, and precise cell control.
- **Immediate GPU renderer (wgpu/OpenGL) first:** high complexity and platform risk before correctness/perf baselines exist.
- **Reusing an existing terminal widget wholesale:** evaluate licensing/integration/control; must not compromise architecture boundaries or correctness goals.

## Consequences
- **Positive:** correctness-first approach reduces subtle rendering bugs and keeps early implementation tractable.
- **Negative/risks:** may need later rework for extreme throughput; font/shaping integration can be complex on Linux.
- **Mitigations:** profile early (throughput, latency, resize), isolate renderer behind a clear state/snapshot interface, document font behavior and limitations.

## References
- `DESIGN.md` §6.1, §12, §18.5
- GTK4/GSK, Cairo, Pango/HarfBuzz/Fontconfig documentation (verify for exact versions)
- Profiling results to be recorded in `docs/testing/performance.md` (future)
