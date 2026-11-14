# ADR-004: I/O and concurrency model

- Status: Needs evaluation
- Date: 2026-11-14

## Context
PTY reads can block and produce high-throughput output; GTK UI work must run on the main thread per toolkit rules. Termora needs a design that keeps the UI responsive, batches updates (no per-byte redraw), applies backpressure/bounds to buffers, and shuts down deterministically. `DESIGN.md` allows either worker threads/channels or an async runtime integrated with the GTK loop.

## Decision
**Needs evaluation (leading candidate: worker threads + channels; initial prototype evidence added).** Prototype and compare:
1. **Worker thread(s) + bounded channels + main-thread dispatch** (e.g. `std::thread`, `std::sync::mpsc` or `crossbeam-channel`, GLib/GTK-safe dispatch mechanism) — preferred starting point for simplicity and fit with GTK.
2. **Async runtime (e.g. Tokio) bridged to GTK** — only if it provides clear benefits for actual requirements without undue complexity.

Requirements to validate:
- Non-blocking UI under sustained output and during resizes.
- Batching/coalescing of PTY output before engine feed/UI invalidation.
- Bounded buffering/backpressure strategy and memory behavior under load.
- Clean shutdown: stop reads/writes, drain or cancel pending work safely, join workers, no leaks/hangs.
- Clear ownership and thread-safety boundaries (no GTK access off main thread).

### Prototype evidence (2026-11-14, Linux)
- Spike: `prototypes/pty-spike` demonstrated a **reader thread + `mpsc` channel + main consumer loop** with timed polling/drain around child exit and writer access from main flow.
- Verified in run: responsive collection of PTY output and clean join/wait path for the tested short-lived command.
- Not yet verified: bounded channel/backpressure under sustained high throughput, coalesced UI invalidation strategy, GTK main-loop dispatch, cancellation semantics, and stress behavior (large output, rapid resize/close). Status remains **Needs evaluation**.

## Alternatives considered
- **Unbounded queues / per-event redraws:** rejected (memory and performance hazards).
- **Polling loops:** rejected unless justified; prefer blocking reads with wakeups/dispatch.
- **Full async-first architecture:** deferred unless multiple async I/O domains require it (e.g. future IPC/network features).

## Consequences
- **Positive (threads+channels):** explicit model, minimal dependencies, straightforward reasoning for PTY I/O.
- **Negative/risks:** manual backpressure/shutdown design; potential need for careful channel selection.
- **Mitigations:** prototype throughput/latency, document the concurrency contract, add stress tests for output bursts and close/resize races.

## References
- `DESIGN.md` §5.3, §10.3, §12.4
- GTK/GLib main-context/threading documentation (verify for chosen versions)
- Channel/dispatch crate docs as applicable (to be recorded)
