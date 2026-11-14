# Plan: Configurable ANSI Colors and SGR Rendering (Approach B)

Design: `docs/superpowers/specs/2026-11-15-configurable-ansi-colors-design.md` (approved to proceed)

## Goal
Add a user-configurable 16-color ANSI palette in Termora TOML (`~/.config/termora/config.toml`) and render terminal output with correct colors and SGR attributes (bold/dim/italic/underline variants/inverse/hidden/strikeout, with coherent cursor/selection/wide-char handling).

## Constraints / notes
- Keep renderer consuming terminal state (no PTY parsing in GUI).
- Backward-compatible config: `[colors]` optional, defaults when omitted.
- `alacritty_terminal 0.26.0` / `vte 0.15`: `Cell { c, fg, bg, flags, extra }`, `Flags` include BOLD/DIM/ITALIC/UNDERLINE/DOUBLE_UNDERLINE/UNDERCURL/DOTTED_UNDERLINE/DASHED_UNDERLINE/INVERSE/HIDDEN/STRIKEOUT/WIDE_CHAR/WIDE_CHAR_SPACER/WRAPLINE etc., `Color::{Named,Indexed(u8),Spec(Rgb)}`. `Term::colors()` returns runtime color overrides (`term::color::Colors`); initial palette not directly mutable via public API — resolve configured base palette + term overrides at render time in adapter/renderer utility.
- Truthful capability behavior (`TERM`/`COLORTERM`) per `ADR-006`.

## Task 1 — Color config schema and parsing (`apps/termora/src/config.rs`)
**Files:** `apps/termora/src/config.rs`
1. Add color types:
   - `Rgb8 { r: u8, g: u8, b: u8 }` (or reuse a simple struct) with parsing from `#RRGGBB` / `#RGB` (and optionally `#RRGGBBAA` treating as RGB, or reject alpha) via `FromStr`/helper; serde deserialize from string.
   - `ColorConfig` (serde default): `foreground`, `background`, `cursor` (Option or concrete with defaults), and `color0..color15` (Option per key for per-key fallback, or all with defaults). Prefer per-key fallback to defaults for partial configs.
   - `AppConfig { terminal, font, window, colors: ColorConfig }` with `#[serde(default)]`.
2. Provide `ColorConfig::default()` with a sensible 16-color dark palette + defaults (documented). Add helpers: `ansi(index: u8) -> Rgb8`, `resolve_indexed(idx)->Rgb8` for 0-15 base (and allow 16-255 via standard xterm mapping utility), `foreground()/background()/cursor()` resolved values.
3. Extend `validate()` to reject invalid/malformed colors (parse-time errors via serde or explicit validation). Keep existing validations.
4. Extend `SessionConfig` if needed (not strictly necessary for rendering, but keep available) — at minimum ensure GUI can access resolved `AppConfig.colors`.
5. Tests: default config valid and has palette; parse TOML with `[colors]` overrides; partial palette falls back; invalid hex rejected; existing minimal config without `[colors]` still parses.

## Task 2 — Palette resolution utilities (new module, e.g. `apps/termora/src/colors.rs` or inside `terminal`)
**Files:** `apps/termora/src/colors.rs` (add to `lib.rs`), or `apps/termora/src/terminal/color.rs` (keep engine-adjacent)
1. Implement RGB type convertible to Cairo/Pango values and from `vte::ansi::Rgb` (`Rgb8`).
2. Implement standard indexed color resolution:
   - 0..16 (or 0..8/8..16 as Named/Indexed mapping used by alacritty): map to configured `color0..color15`.
   - 16..232: 6x6x6 color cube.
   - 232..256: grayscale ramp.
3. Implement resolution of `vte::ansi::Color` against `(config_palette, term_color_overrides: &alacritty_terminal::term::color::Colors)`:
   - `Spec(rgb)` => rgb.
   - `Indexed(i)` => if term override for index set use it, else base/indexed mapping (0-15 from config, 16-255 standard; NamedColor indices as needed).
   - `Named(name)` => map NamedColor::Foreground/Background/Cursor and Black..BrightWhite to configured defaults/base (respect term overrides for named indices where applicable). Confirm exact NamedColor -> index mapping in 0.26/vte.
4. Implement attribute transforms for rendering:
   - Bold-as-bright: if BOLD and fg is base ANSI color 0-7 (Named/Indexed), resolve as 8-15 (configurable/conventional; document choice).
   - Dim: scale RGB (vte Rgb has Mul<f32> in std; or manual) when DIM flag set (consider DIM+BOLD behavior).
   - Inverse: swap effective fg/bg.
   - Hidden: suppress text drawing (optionally draw bg only).
5. Unit tests for indexed cube/grayscale, named/default mapping, bold-bright, dim, inverse basics.

## Task 3 — Terminal adapter: expose renderable cell data (`apps/termora/src/terminal.rs`)
**Files:** `apps/termora/src/terminal.rs` (and possibly small types module)
1. Define adapter-owned render types (no alacritty types leaked), e.g.:
   - `CellStyleFlags`/bitflags or struct mirroring needed flags: bold, dim, italic, underline(single/double/undercurl/dotted/dashed), inverse, hidden, strikeout, wide_char, wide_char_spacer, leading_wide_char_spacer.
   - `RenderColor` (resolved RGB or enough info) and `RenderableCell { ch: char, fg: Rgb8, bg: Rgb8, flags, underline_color: Option<Rgb8>, zerowidth: smallvec/vec as needed }` or similar.
   - `RenderableRow { cells: Vec<RenderableCell> }` or iterator API.
2. Use `term.renderable_content()` / `term.grid()` viewport iteration to read visible cells in correct viewport order accounting for `display_offset` (same semantics as current `viewport_line_text`). For each cell:
   - resolve fg/bg via palette utils using `cell.fg/bg`, `content.colors`/`term.colors()`, and configured palette.
   - apply attribute effects to effective colors/flags (bold-bright, dim, inverse swap) for rendering.
   - copy char, flags, underline color, zerowidth if needed for B fidelity.
3. Expose methods:
   - `render_viewport_rows(&self, palette: &ColorPalette) -> Vec<Vec<RenderableCell>>` or iterator; or keep borrow-friendly API.
   - keep `viewport_line_text`/`cell_char`/cursor/size/scroll/title APIs working for existing uses (selection, copy, text extraction, tests) — can be reimplemented over new cell access or retained.
4. Ensure cursor position/shape info remains available; `RenderableContent` provides cursor — consider exposing if useful, else keep existing `cursor()` (grid point).
5. Update/add tests in `terminal.rs` as needed (basic text still works; optional: color/SGR produces expected resolved cells if feasible).

## Task 4 — Renderer rewrite for colored + attributed text (`apps/termora/src/gui/window.rs`)
**Files:** `apps/termora/src/gui/window.rs` (primary), possibly helper functions
1. Thread palette/config into GUI: load `AppConfig` (already loaded) and keep/pass `ColorConfig`/resolved palette to rendering (store in Rc/RefCell or capture in draw closure alongside session; session/engine may hold palette or GUI resolves — choose simple ownership).
2. Replace `draw_terminal` line rendering:
   - Background: fill overall area with resolved terminal default background (from palette/config), consistent with frame/top inset theming.
   - For each viewport row, fetch styled cells from adapter. Draw per-cell (or coalesced runs of same fg/bg/underline/strikeout/italic/bold flags) to reduce Pango calls:
     - draw cell background rect when bg differs from default or as needed.
     - draw glyphs with correct foreground (Pango layout per run/cell; set font description, weight for bold, style for italic; apply dim via color already resolved).
     - draw underline variants (at least single underline via Pango underline attribute or manual line; best-effort for double/curly/dotted/dashed), strikeout, and handle hidden.
   - Handle wide chars/spacers: skip drawing spacer cells as separate glyphs; ensure advance/width consistent with grid.
3. Selection and cursor:
   - selection highlight composited with cell bg/fg (e.g. blend selection color or invert appropriately) so selected colored text remains readable.
   - cursor drawn with palette cursor/default contrast-aware color; when over text consider inverse/block behavior later — at minimum visible and consistent.
4. Font: consider using `AppConfig.font.family/size` instead of hardcoded `"Monospace 11"` (improves coherence; if done, update metrics calculation accordingly). If deferred, document — but easy to include.
5. Keep existing input, resize, DnD, selection/copy behavior working. Selection text extraction can continue using cell chars; ensure wide-char/spacer handling doesn’t break copy.

## Task 5 — Wiring, docs, and verification
**Files:** `apps/termora/src/config.rs`, `apps/termora/src/terminal.rs`, `apps/termora/src/gui/window.rs`, `README.md`, `docs/decisions/` (optional ADR), `CHANGELOG.md`
1. Ensure `SessionConfig`/engine/GUI receive palette; apply palette to Term if a safe 0.26 mechanism is found, otherwise rely on adapter-side resolution with term override awareness.
2. Update `README.md` with `[colors]` config example and `--print-default-config` reflecting palette. Update `CHANGELOG.md` (Unreleased).
3. Run: `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo check --workspace --all-features`, `cargo test --workspace --all-features`.
4. Manual verification (document results): run GUI and test `printf`/`ls --color`/ANSI color chart samples for 0-15, bold/bright, dim, italic, underline, inverse, strikeout, cursor/selection over colored text. Confirm existing configs without `[colors]` still work.

## Risks / open implementation checks
- Exact method to apply initial palette to `alacritty_terminal 0.26` `Term` (no obvious public mutable colors setter found) — may require render-time resolution using config palette + `Term::colors()` overrides; confirm behavior matches expectations including OSC color changes.
- Performance of per-cell Pango rendering; mitigate with run coalescing and simple batching.
- Wide-char/combining/underline-variant fidelity varies by Pango/Cairo/font; prioritize correctness for common cases and document limitations.

## Suggested commit breakdown
1. `feat(config): add configurable terminal color palette schema`
2. `feat(terminal): expose styled cell data and color resolution`
3. `feat(gui): render terminal colors and SGR attributes`
4. `docs: document color configuration and update changelog` (and tests/fixes as needed, keeping commits focused)
