# ADR-001: GUI framework and desktop integration stack

- Status: Proposed
- Date: 2026-11-14

## Context
Termora requires a Linux desktop GUI with reliable windowing, input events, clipboard, and drag-and-drop (file/folder URIs from external file managers) on Wayland (primary) and X11 (compatibility target, if verified). The GUI must integrate cleanly with a non-blocking PTY I/O architecture and a custom terminal grid renderer. GTK4 is the leading candidate in `DESIGN.md`, but the choice affects build dependencies, rendering approach, event-loop integration, packaging, and long-term maintainability.

## Decision
**Proposed (not final):** adopt **GTK4 + GDK** as the primary application/UI and desktop-integration framework, pending Phase 0 prototype verification.

A final decision requires a prototype demonstrating:
1. Window + terminal viewport lifecycle and resize events with correct cell/grid recalculation hooks.
2. Keyboard/mouse event delivery suitable for terminal input mapping (including modifiers) and IME considerations.
3. Clipboard copy/paste behavior on supported targets.
4. Drag-and-drop receiving file lists/URIs (single/multiple, folders, special names) with correct URI parsing integration points.
5. Wayland behavior validation (and X11 if in scope) on representative environments.
6. A safe threading/dispatch model from PTY worker(s) to the GTK main loop without UI freezes.

### Prototype/build evidence (2026-11-14)
- System dependencies available: `pkg-config 2.5.1`, `gtk4 4.22.4` (verified via `pkg-config`).
- Initial GTK4 frontend integrated and **compiled successfully** (`cargo check/clippy/test` with default `gui` feature): application window, drawing area viewport, session spawn, PTY polling/redraw loop, keyboard input forwarding, and resize propagation (basic implementation in `apps/termora/src/gui/`).
- Runtime GUI launch behavior not fully validated in automated/headless tool context, but build/integration milestone is achieved. Status remains **Proposed** pending broader UX, rendering, input-method/DnD/clipboard, and Wayland/X11 behavior verification.

## Alternatives considered
- **Iced:** modern Rust GUI; requires validation of desktop integration depth (DnD/clipboard/IME/accessibility) and fit for terminal-specific rendering/perf.
- **egui (eframe/winit):** productive immediate-mode UI; potential concerns for terminal text fidelity, IME/DnD/platform integration, and long-session performance characteristics (needs evidence).
- **Qt (Rust bindings):** strong desktop capabilities but adds binding/licensing/build complexity and heavier stack trade-offs.
- **Tauri/webview or Electron-like approaches:** unsuitable for a native, high-performance terminal emulator core.
- **Custom toolkit over winit + rendering:** maximum control but high cost/risk for accessibility, input methods, and desktop integration.

## Consequences
- **Positive (if accepted):** mature Linux desktop integration APIs, strong ecosystem alignment, practical path for DnD/clipboard/windowing.
- **Negative/risks:** GTK main-loop/threading constraints, version-specific APIs, system dependency footprint, renderer architecture must be designed carefully (not a text widget).
- **Mitigations:** keep GTK confined to app/UI/integration layers; isolate PTY/engine/renderer-core logic behind boundaries; document required system packages once verified.

## References
- `DESIGN.md` §5.2, §6, §11–§13
- GTK4/GDK official documentation (verify against the exact version used)
- Wayland/X11 platform behavior notes (verify during prototype)
- Future: prototype results and benchmark/compatibility notes in `docs/testing/` and ADR updates
