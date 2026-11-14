# Configurable ANSI Colors and SGR Rendering (Design)

- Status: Draft (awaiting approval)
- Date: 2026-11-15
- Scope: Project (terminal config + engine adapter + GUI renderer)

## Intent and Why

Termora currently renders terminal output as monochrome text (one foreground/background color for the whole line) and has no user-configurable color palette in `~/.config/termora/config.toml`. Users want terminal programs (prompts, `ls --color`, syntax-highlighted CLI tools, etc.) to display their ANSI colors, and they want to define the 16 base ANSI colors (and related defaults) in Termora's TOML config, similar in spirit to Kitty's configurable palette.

The chosen outcome is **Approach B**: configurable 16-color palette in Termora TOML **and** correct rendering of colors together with SGR text attributes in one implementation effort, so colored output and common text effects (bold, inverse, underline, dim/italic, strikeout, etc.) are shown faithfully rather than flattened.

## Current State (relevant)

- **Config:** `apps/termora/src/config.rs` — `AppConfig` (serde TOML, `#[serde(default)]`) with `[terminal]` (`shell`, `args`, `scrollback_lines`, `term = "xterm-256color"`, `colorterm = Some("truecolor")`), `[font]` (`family`, `size`), `[window]` (`columns`, `rows`). Loaded via `AppConfig::load_default_path()` (`~/.config/termora/config.toml`) with `validate()`; `SessionConfig` derives PTY/env/size settings. No color/palette fields.
- **Engine adapter:** `apps/termora/src/terminal.rs` — wraps `alacritty_terminal 0.26.0` `Term` + `vte::ansi::Processor`, `TermConfig` customized only with `scrolling_history`. Exposes `process_bytes`, `resize`, cursor, `viewport_line_text/line_text/cell_char/visible_text`, scrollback, title. Reads only `grid()[line][col].c` (and trims line text). Does **not** expose per-cell fg/bg, flags/attributes, underline/extra colors, wide-char/zerowidth metadata, or damage.
- **Renderer:** `apps/termora/src/gui/window.rs` — GTK4 `DrawingArea` + Cairo/Pango. `draw_terminal` builds one Pango layout per visible row from `viewport_line_text` and draws it with a single foreground color; selection/cursor are simple overlays. Background is a solid fill. Default colors currently derived from GTK theme (`theme_colors_for`); font is hardcoded `"Monospace 11"` in draw path (config font not applied). No per-cell/run color or SGR rendering.
- **Dependencies/policy:** `alacritty_terminal 0.26.0` (`vte 0.15` types) provides grid cells with `c`, `fg/bg: vte::ansi::Color` (`Named`/`Indexed`/`Spec(Rgb)`), `flags` (BOLD, DIM, ITALIC, UNDERLINE variants incl. double/undercurl/dotted/dashed, INVERSE, HIDDEN, STRIKEOUT, WRAPLINE, WIDE_CHAR/SPACER, etc.), `extra` (underline color, hyperlink, zerowidth). `docs/decisions/ADR-006-terminfo-capability-policy.md` requires truthful `TERM`/`COLORTERM`/capability behavior; do not advertise unsupported behavior.

## Goals

- Allow users to configure the 16 base ANSI colors (0–15) and key default colors in Termora's TOML config (`~/.config/termora/config.toml`).
- Render terminal output with correct foreground/background colors (including indexed ANSI 0–15, default fg/bg, and support for indexed 16–255 / truecolor where the engine provides `Spec`/indexed values) consistent with the configured palette and engine state.
- Render SGR text attributes with correct visual behavior together with colors (Approach B), at minimum: bold (including conventional bold-as-bright for ANSI base colors where applicable/configured by behavior choice), dim/faint, italic, underline styles exposed by the cell, inverse/reverse video, hidden, and strikeout; handle wide chars/spacers and cursor/selection interaction reasonably with colored cells.
- Keep config parsing/validation/defaults explicit and backward-compatible for existing configs (new fields optional with sensible defaults).
- Preserve separation of concerns: engine adapter exposes render-relevant cell state; renderer consumes state/snapshot and does not parse PTY bytes.

## Non-goals

- Implementing a Kitty-compatible config file format/parser (`kitty.conf`); this design uses Termora TOML only (user decision).
- Live config reload / hot-reloading while running (unless added incidentally; not required).
- Full GUI theme editor, per-app profiles, or advanced color-scheme management UI.
- Perfect terminal-compatibility parity for every edge case in all applications in one pass; correctness targets behavior verifiable against common cases and the chosen engine semantics.
- Rendering images/graphics protocols (separate concern).

## Anti-goals (would make this a failure even if "it works")

- Advertising or implying color/attribute support that is not actually implemented and tested (violates capability-truth policy).
- Making the renderer parse escape sequences or PTY byte streams.
- Unbounded per-frame allocations or pathological rendering cost without regard to correctness (but premature micro-optimization is not the goal).
- Silently breaking existing `config.toml` files that omit new `[colors]` settings.
- Coupling GTK widget code to PTY/process management or leaking alacritty-specific types throughout the app without an adapter boundary.

## Constraints

- Rust, GTK4 GUI, `alacritty_terminal 0.26.0` / `vte 0.15` as current engine stack; Linux focus.
- Current renderer is line-based and monochrome; moving to per-cell/run, color- and attribute-aware drawing is a significant architectural change in `gui/window.rs` and data flow from `terminal.rs`.
- `alacritty_terminal` cell colors include `Named` (Foreground/Background/Cursor and named ANSI colors), `Indexed(u8)`, and `Spec(Rgb)`; resolution must respect configured palette and engine semantics (including any palette overrides/colors state held by `Term`). Exact 0.26 API for initializing/applying palette and for resolving a cell's effective RGB must be confirmed against the crate during implementation.
- Truthful capabilities (`TERM`/`COLORTERM`), per `ADR-006`.
- Selection, cursor, font metrics, wide/combining characters, and scrollback viewport must remain coherent with colored/attributed rendering.

## Approaches Considered

| Approach | Summary | Tradeoffs | Outcome |
|---|---|---|---|
| **A. Palette + per-cell fg/bg colors** | TOML `[colors]` and render resolved fg/bg per cell/run; minimal SGR attribute fidelity. | Delivers core colored output sooner/lower risk, but bold/inverse/underline/dim not fully correct. | Not chosen. |
| **B. Palette + full SGR-aware color/attribute rendering** | TOML `[colors]` plus correct fg/bg and SGR attributes (bold/bright behavior, dim, italic, underline variants, inverse, hidden, strikeout) with appropriate run/cell rendering. | Highest fidelity and matches user request; larger, more complex change across config/adapter/renderer with more edge cases to verify. | **Chosen.** |
| **C. Phased (palette plumbing, then renderer)** | Add/configure palette first, upgrade renderer later. | Lower per-step risk, but no visible colored output until renderer phase completes. | Not chosen. |

**Why B:** The user explicitly chose full color + text-effect correctness at once. Given Termora is early and the renderer must be reworked anyway to stop drawing monochrome lines, implementing attribute-aware rendering as part of that rework avoids a throwaway intermediate and aligns with the stated goal.

## Design (How)

### 1. Configuration (TOML, `AppConfig` / `config.rs`)

Add an optional `[colors]` section (serde `default`, backward-compatible when absent). Proposed schema (hex `#RRGGBB` or `#RRGGBBAA` strings; exact accepted forms defined by parser/validator):

```toml
[colors]
foreground = "#dcdcdc"
background = "#121217"
cursor = "#dcdcdc"

# ANSI 0-15 (normal + bright)
color0  = "#000000" # black
color1  = "#cd3131" # red
color2  = "#0dbc79" # green
color3  = "#e5e510" # yellow
color4  = "#2472c8" # blue
color5  = "#bc3fbc" # magenta
color6  = "#11a8cd" # cyan
color7  = "#e5e5e5" # white
color8  = "#666666" # bright black
color9  = "#f14c4c" # bright red
color10 = "#23d18b" # bright green
color11 = "#f5f543" # bright yellow
color12 = "#3b8eea" # bright blue
color13 = "#d670d6" # bright magenta
color14 = "#29b8db" # bright cyan
color15 = "#ffffff" # bright white
```

- **Defaults:** provide a sensible built-in default palette (e.g. a common dark 16-color scheme) so behavior is deterministic when `[colors]` is omitted and to preserve a usable look independent of GTK theme for terminal content (terminal defaults should be driven by configured/default palette; GTK theme remains relevant to window chrome unless deliberately aligned).
- **Validation:** reject malformed color values; keep existing validation rules. Decide and document behavior for partially specified palettes (recommended: unspecified keys fall back to defaults; alternatively require all-or-nothing — builder to settle per simplicity/UX, defaulting to per-key fallback if easy).
- **Plumbing:** extend `SessionConfig` or introduce a render/terminal color config object as needed to pass resolved palette/defaults to engine initialization and/or renderer without ad-hoc globals. Font config application to rendering may be addressed alongside if convenient, but is not required by this request except where it affects correctness.

### 2. Color model and resolution

- **Palette:** 16 base ANSI colors (indices 0–15). Indexed colors 16–255 resolve via the standard xterm 6x6x6 color cube (16–231) and grayscale ramp (232–255) unless overridden by engine behavior; `Spec(Rgb)` uses the explicit RGB value.
- **Defaults:** `NamedColor::Foreground/Background` (and cursor-related defaults as applicable) resolve to configured `foreground/background/cursor`.
- **Bold-as-bright:** adopt a conventional, documented behavior for SGR bold with ANSI base colors 0–7 mapping to 8–15 when rendering (consistent with common terminal expectations), unless engine/config semantics dictate otherwise; make the rule explicit in implementation/tests. (This is a concrete behavior choice for B.)
- **Dim/italic/underline/strikeout/hidden/inverse:** render according to cell flags and available underline-color/extra data. Inverse swaps effective fg/bg for the cell (including interaction with selection/cursor as defined). Underline variants (single/double/undercurl/dotted/dashed) should be represented as distinctly as practical in the initial B implementation (at minimum single underline correct; enhanced variants as supported by Cairo/Pango/layout approach or a documented fallback). Hidden suppresses glyph rendering.

Implementation must confirm how `alacritty_terminal 0.26` resolves colors (e.g. via `Term`/`Colors` state and/or render-time resolution helpers such as `RenderableCell`/color APIs in that version) and whether the palette must be installed into `Term` to affect resolution/events; adapt the adapter accordingly behind a stable internal interface.

### 3. Engine adapter (`terminal.rs`)

- Introduce a render-facing representation of visible cells/rows (or an iterator/snapshot) that includes, per cell: character(s) (base + zerowidth as needed), effective/resolvable fg/bg colors, flags/attributes, underline color (if any), and width/wide-char/spacer markers required for correct layout. Keep alacritty types internal where feasible.
- Provide APIs to iterate viewport rows/cells in render order and to query dimensions/cursor/scroll state as today. This replaces/augments `viewport_line_text` for rendering (text-only helpers may remain for selection/copy/text extraction if useful).
- Apply configured palette/default colors to the terminal engine if required by 0.26 APIs so engine-side resolution and any color queries are consistent.
- Preserve incremental byte processing, resize, and scrollback semantics.

### 4. Renderer (`gui/window.rs`)

- Replace monochrome line rendering with style-aware rendering:
  - For each visible row, obtain styled cell data from the adapter and draw backgrounds and glyphs with correct fg/bg per cell or per contiguous run of identical style (run coalescing recommended for correctness/performance balance).
  - Use Cairo/Pango (or an equivalent approach consistent with current stack) to draw text with per-run foreground and to draw cell backgrounds/underlines/strikeout/cursor/selection correctly. Account for font metrics, cell grid alignment, and wide/combining characters.
  - Apply default fg/bg from resolved palette/config (not hardcoded dark/light values), with GTK theme used only where intentionally appropriate (e.g. window chrome) — terminal content should reflect terminal palette/config.
- **Cursor/selection:** render coherently over colored cells (e.g. cursor visibility/contrast, selection highlight interaction with cell colors/inverse) with clear, consistent rules.
- Keep redraw/invalidation simple/correct initially (existing full-redraw timer model acceptable unless trivial to improve); correctness of color/attribute output takes precedence.

### 5. Capability and behavior consistency

- Ensure `TERM`/`COLORTERM` and any future terminfo/capability reporting remain truthful relative to implemented/tested behavior (colors/truecolor/SGR attributes as actually supported). Update config defaults/docs only in line with verified support.

## What's Left to the Builder (implementation-time decisions/details)

- **Exact `alacritty_terminal 0.26` integration points:** how to set/apply the 16-color palette and defaults on `Term`/`Colors`, and the correct/resolved color computation for a `Cell` (including Named/Indexed/Spec, dim/bold-bright interactions, and any helper APIs available in 0.26) — must be verified against the crate API and behavior.
- **Config details:** final key names/types for `[colors]` (e.g. `color0`..`color15` vs array), accepted color literal formats, partial-spec fallback rules, and whether to expose cursor/selection-specific colors now or derive them.
- **Attribute fidelity details:** precise underline rendering for all variants, italic synthesis vs font style if italic face unavailable, hidden/inverse edge cases, and exact bold-as-bright rule scope.
- **Rendering mechanics:** per-cell vs run-based shaping, Pango attribute/layout strategy, handling of wide chars/spacers/zerowidth combining and ligatures relative to grid cells, and selection/text-extraction behavior over styled content.
- **Performance/structure:** any internal snapshot types, caching, or damage utilization (adapter already has damage state) — optional, but keep changes maintainable.
- **Tests and verification:** unit tests for config parsing/validation/color resolution; targeted rendering/behavior checks or golden/manual verification against reference cases (ANSI color chart, bold/inverse/underline samples) as feasible in this environment.
- **Documentation:** update README/config docs, and add an ADR if the palette/config/rendering contract is considered an architectural decision worth recording.

## Acceptance Criteria (for approval of this design scope)

- A user can define 16 ANSI colors and default fg/bg (and cursor, as specified) in `~/.config/termora/config.toml` under `[colors]`, and Termora applies them.
- Common ANSI-colored output renders with the expected palette colors (not monochrome).
- Core SGR attributes covered by Approach B (bold/bright behavior as defined, dim, italic, underline, inverse, hidden, strikeout, with reasonable handling of underline variants/wide chars) are rendered visibly and consistently with engine cell state.
- Existing configs without `[colors]` continue to load with sensible defaults; validation errors are clear for invalid color values.
- Capability claims remain truthful; no PTY parsing in the renderer.
