//! Terminal engine adapter (alacritty_terminal-backed).

use crate::config::ColorConfig;
use crate::graphics::kitty::{KittyGraphicsState, KittyImage, KittyPlaceholder, KittyPlacement};
use crate::term_colors::{self, Rgb};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::Config as TermConfig;
use alacritty_terminal::term::{ClipboardType, Term};
use alacritty_terminal::vte::ansi;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum TerminalClipboardEvent {
    Store {
        clipboard: ClipboardType,
        text: String,
    },
    Load {
        clipboard: ClipboardType,
    },
}

#[derive(Debug, Default, Clone)]
pub struct TerminalEvents {
    pub title: Option<String>,
    pub bell: bool,
    pub clipboard: Vec<TerminalClipboardEvent>,
}

#[derive(Clone, Default)]
pub struct TermEventListener {
    state: Arc<Mutex<TerminalEvents>>,
}

impl TermEventListener {
    pub fn shared_state(&self) -> Arc<Mutex<TerminalEvents>> {
        Arc::clone(&self.state)
    }
}

impl EventListener for TermEventListener {
    fn send_event(&self, event: Event) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        match event {
            Event::Title(title) => {
                state.title = Some(title);
            }
            Event::Bell => {
                state.bell = true;
            }
            Event::ClipboardStore(clipboard, text) => {
                state
                    .clipboard
                    .push(TerminalClipboardEvent::Store { clipboard, text });
            }
            Event::ClipboardLoad(clipboard, _formatter) => {
                // OSC 52 load: report request; full response path can be wired later.
                state
                    .clipboard
                    .push(TerminalClipboardEvent::Load { clipboard });
            }
            _ => {
                // Other events (color requests, cursor, wakeup hints, etc.) not handled yet.
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TermSize {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

/// Render-relevant style flags for a terminal cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CellStyle {
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub inverse: bool,
    pub hidden: bool,
    pub strikeout: bool,
    pub underline: bool,
    pub double_underline: bool,
    pub undercurl: bool,
    pub dotted_underline: bool,
    pub dashed_underline: bool,
    pub wide_char: bool,
    pub wide_char_spacer: bool,
    pub leading_wide_char_spacer: bool,
}

impl CellStyle {
    fn from_flags(flags: Flags) -> Self {
        Self {
            bold: flags.intersects(Flags::BOLD),
            dim: flags.intersects(Flags::DIM),
            italic: flags.intersects(Flags::ITALIC),
            inverse: flags.intersects(Flags::INVERSE),
            hidden: flags.intersects(Flags::HIDDEN),
            strikeout: flags.intersects(Flags::STRIKEOUT),
            underline: flags.intersects(Flags::UNDERLINE),
            double_underline: flags.intersects(Flags::DOUBLE_UNDERLINE),
            undercurl: flags.intersects(Flags::UNDERCURL),
            dotted_underline: flags.intersects(Flags::DOTTED_UNDERLINE),
            dashed_underline: flags.intersects(Flags::DASHED_UNDERLINE),
            wide_char: flags.intersects(Flags::WIDE_CHAR),
            wide_char_spacer: flags.intersects(Flags::WIDE_CHAR_SPACER),
            leading_wide_char_spacer: flags.intersects(Flags::LEADING_WIDE_CHAR_SPACER),
        }
    }

    pub fn has_any_underline(&self) -> bool {
        self.underline
            || self.double_underline
            || self.undercurl
            || self.dotted_underline
            || self.dashed_underline
    }
}

/// Resolved cell ready for rendering.
#[derive(Debug, Clone)]
pub struct RenderCell {
    pub c: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub underline_color: Option<Rgb>,
    pub style: CellStyle,
    pub hyperlink: Option<String>,
    /// Decoded kitty unicode-placeholder metadata when the cell is an image
    /// placeholder (`U+10EEEE` plus row/column/id diacritics).
    pub placeholder: Option<KittyPlaceholder>,
}

pub struct TerminalEngine {
    term: Term<TermEventListener>,
    parser: ansi::Processor,
    size: TermSize,
    events: Arc<Mutex<TerminalEvents>>,
    kitty: KittyGraphicsState,
    kitty_buf: Vec<u8>,
}

impl TerminalEngine {
    pub fn new(cols: u16, rows: u16) -> Self {
        Self::with_scrollback(cols, rows, 10_000)
    }

    pub fn with_scrollback(cols: u16, rows: u16, scrollback_lines: usize) -> Self {
        let size = TermSize {
            cols: cols as usize,
            rows: rows as usize,
        };
        let config = TermConfig {
            scrolling_history: scrollback_lines,
            ..TermConfig::default()
        };
        let listener = TermEventListener::default();
        let events = listener.shared_state();
        let term = Term::new(config, &size, listener);
        let parser = ansi::Processor::new();
        Self {
            term,
            parser,
            size,
            events,
            kitty: KittyGraphicsState::new(),
            kitty_buf: Vec::new(),
        }
    }

    pub fn process_bytes(&mut self, bytes: &[u8]) {
        // Simpler safe approach: only intercept complete Kitty APC sequences ESC _ G ... ST/BEL
        // found fully inside the current buffer; otherwise pass through to avoid breaking normal VT.
        let data: Vec<u8> = if self.kitty_buf.is_empty() {
            bytes.to_vec()
        } else {
            let mut buffered = std::mem::take(&mut self.kitty_buf);
            buffered.extend_from_slice(bytes);
            buffered
        };

        // Scan for kitty graphics APC sequences (`ESC _ G ... ST|BEL`) and feed
        // everything else to the VT parser untouched. A sequence that is split
        // across reads (including a bare `ESC` or `ESC _` at the end) is kept in
        // `kitty_buf` and resumed on the next call.
        let mut pos = 0usize;
        let mut passthrough_start = 0usize;
        while pos < data.len() {
            let Some(offset) = data[pos..].iter().position(|&b| b == 0x1b) else {
                break;
            };
            let at = pos + offset;
            let remaining = data.len() - at;

            // Not enough bytes yet to know whether this is `ESC _ G`.
            if remaining == 1 || (remaining == 2 && data[at + 1] == b'_') {
                if at > passthrough_start {
                    self.parser
                        .advance(&mut self.term, &data[passthrough_start..at]);
                }
                self.kitty_buf = data[at..].to_vec();
                return;
            }

            if remaining < 3 || data[at + 1] != b'_' || data[at + 2] != b'G' {
                // Some other escape sequence: let the VT parser handle it.
                pos = at + 1;
                continue;
            }

            let header_end = at + 3;
            let mut terminator: Option<(usize, usize)> = None;
            let mut scan = header_end;
            while scan < data.len() {
                if data[scan] == 0x07 {
                    terminator = Some((scan, 1));
                    break;
                }
                if data[scan] == 0x1b && scan + 1 < data.len() && data[scan + 1] == b'\\' {
                    terminator = Some((scan, 2));
                    break;
                }
                scan += 1;
            }

            let Some((term_pos, term_len)) = terminator else {
                // Incomplete payload: emit what came before and wait for more.
                if at > passthrough_start {
                    self.parser
                        .advance(&mut self.term, &data[passthrough_start..at]);
                }
                self.kitty_buf = data[at..].to_vec();
                return;
            };

            if at > passthrough_start {
                self.parser
                    .advance(&mut self.term, &data[passthrough_start..at]);
            }
            let cursor = {
                let point = self.term.grid().cursor.point;
                (point.column.0 as u16, point.line.0.max(0) as u16)
            };
            if let Ok(payload) = std::str::from_utf8(&data[header_end..term_pos]) {
                let _ = self.kitty.handle_apc_g_payload(payload, cursor);
            }
            pos = term_pos + term_len;
            passthrough_start = pos;
        }
        if passthrough_start < data.len() {
            self.parser
                .advance(&mut self.term, &data[passthrough_start..]);
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.size = TermSize {
            cols: cols as usize,
            rows: rows as usize,
        };
        self.term.resize(self.size);
    }

    pub fn size(&self) -> (u16, u16) {
        (self.size.cols as u16, self.size.rows as u16)
    }

    /// An image previously transmitted by a client, if still stored.
    pub fn kitty_image(&self, id: u32) -> Option<Arc<KittyImage>> {
        self.kitty.image(id)
    }

    /// Direct (cursor anchored) kitty placements. Rows are grid lines, so add
    /// the current display offset to get viewport rows.
    pub fn kitty_placements(&self) -> &[KittyPlacement] {
        self.kitty.placements()
    }

    pub fn cursor(&self) -> (i32, usize) {
        let point = self.term.grid().cursor.point;
        (point.line.0, point.column.0)
    }

    /// Returns the visible line as a String (trimmed of trailing spaces for convenience).
    pub fn line_text(&self, line: usize) -> Option<String> {
        if line >= self.size.rows {
            return None;
        }
        self.viewport_line_text(line)
    }

    /// Text of a viewport row (0 = top of current viewport) accounting for display offset (scrollback view).
    pub fn viewport_line_text(&self, viewport_row: usize) -> Option<String> {
        if viewport_row >= self.size.rows {
            return None;
        }
        let line = self.viewport_to_grid_line(viewport_row)?;
        let mut s = String::with_capacity(self.size.cols);
        for col in 0..self.size.cols {
            let c = self.term.grid()[line][Column(col)].c;
            s.push(if c == '\0' { ' ' } else { c });
        }
        Some(s.trim_end().to_string())
    }

    /// Maps a viewport row (0 = top of current view) to a grid line.
    pub fn viewport_to_grid_line(&self, viewport_row: usize) -> Option<Line> {
        if viewport_row >= self.size.rows {
            return None;
        }
        let display_offset = self.term.grid().display_offset() as i32;
        Some(Line(viewport_row as i32 - display_offset))
    }

    /// Character at a viewport cell (0-based viewport row/col), accounting for scrollback offset.
    pub fn cell_char(&self, line: usize, col: usize) -> Option<char> {
        let grid_line = self.viewport_to_grid_line(line)?;
        self.grid_cell_char(grid_line.0, col)
    }

    /// Character at an absolute grid line/column (grid line as in alacritty, can be negative in history).
    pub fn grid_cell_char(&self, grid_line: i32, col: usize) -> Option<char> {
        if col >= self.size.cols {
            return None;
        }
        let point_line = Line(grid_line);
        // Basic bounds: line must be within scrollback/history and screen.
        let history = self.term.grid().history_size() as i32;
        let bottom = self.size.rows as i32 - 1;
        if grid_line < -history || grid_line > bottom {
            return None;
        }
        let c = self.term.grid()[point_line][Column(col)].c;
        Some(if c == '\0' { ' ' } else { c })
    }

    /// Full text of an absolute grid line (including history). Returns None if out of bounds.
    pub fn grid_line_text(&self, grid_line: i32) -> Option<String> {
        let history = self.term.grid().history_size() as i32;
        let bottom = self.size.rows as i32 - 1;
        if grid_line < -history || grid_line > bottom {
            return None;
        }
        let line = Line(grid_line);
        let mut s = String::with_capacity(self.size.cols);
        for col in 0..self.size.cols {
            let c = self.term.grid()[line][Column(col)].c;
            s.push(if c == '\0' { ' ' } else { c });
        }
        Some(s)
    }

    /// Find next/previous occurrence of `needle` in terminal buffer (including scrollback).
    /// Returns (grid_line, byte/char column index in trimmed-right line context not guaranteed; returns char col).
    /// Search is case-insensitive for ASCII in a simple way by lowercasing both.
    pub fn search(
        &self,
        needle: &str,
        start_grid_line: i32,
        forward: bool,
    ) -> Option<(i32, usize)> {
        let needle = needle.trim_end();
        if needle.is_empty() {
            return None;
        }
        let needle_l = needle.to_lowercase();
        let history = self.term.grid().history_size() as i32;
        let bottom = self.size.rows as i32 - 1;
        let top = -history;
        let mut line = start_grid_line.clamp(top, bottom);
        // avoid infinite loop
        for _ in 0..=(history as usize + self.size.rows + 1) {
            if let Some(text) = self.grid_line_text(line) {
                let hay = text.to_lowercase();
                if let Some(col_byte) = hay.find(&needle_l) {
                    // convert byte index to char index
                    let col = hay[..col_byte].chars().count();
                    return Some((line, col));
                }
            }
            if forward {
                line += 1;
                if line > bottom {
                    line = top;
                }
            } else {
                line -= 1;
                if line < top {
                    line = bottom;
                }
            }
            if line == start_grid_line {
                break;
            }
        }
        None
    }

    /// OSC 8 hyperlink URI at a viewport cell, if any.
    pub fn hyperlink_at_viewport(&self, viewport_row: usize, col: usize) -> Option<String> {
        if viewport_row >= self.size.rows || col >= self.size.cols {
            return None;
        }
        let line = self.viewport_to_grid_line(viewport_row)?;
        self.term.grid()[line][Column(col)]
            .hyperlink()
            .map(|h| h.uri().to_string())
    }

    /// Visible screen contents as lines (top to bottom) for the current viewport.
    pub fn visible_text(&self) -> Vec<String> {
        (0..self.size.rows)
            .map(|i| self.viewport_line_text(i).unwrap_or_default())
            .collect()
    }

    /// Returns resolved render cells for the current viewport (row 0 = top).
    pub fn render_viewport(&self, palette: &ColorConfig) -> Vec<Vec<RenderCell>> {
        let term_colors = self.term.colors();
        let display_offset = self.term.grid().display_offset() as i32;
        let default_fg = Rgb::from(palette.foreground);
        let default_bg = Rgb::from(palette.background);

        let mut rows = Vec::with_capacity(self.size.rows);
        for viewport_row in 0..self.size.rows {
            let line = Line(viewport_row as i32 - display_offset);
            let mut row = Vec::with_capacity(self.size.cols);
            let mut previous_placeholder: Option<KittyPlaceholder> = None;
            for col in 0..self.size.cols {
                let cell = &self.term.grid()[line][Column(col)];
                let style = CellStyle::from_flags(cell.flags);

                // Determine effective fg/bg colors with SGR semantics.
                let mut fg_color = cell.fg;
                let bg_color = cell.bg;
                if style.bold {
                    fg_color = term_colors::bold_bright_color(fg_color, true);
                }
                let mut fg = term_colors::resolve_color(fg_color, palette, term_colors);
                let mut bg = term_colors::resolve_color(bg_color, palette, term_colors);
                if style.dim {
                    fg = fg.scale(2.0 / 3.0);
                }
                if style.inverse {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if style.hidden {
                    fg = bg;
                }

                let underline_color = cell
                    .underline_color()
                    .map(|c| term_colors::resolve_color(c, palette, term_colors));

                let ch = if cell.c == '\0' { ' ' } else { cell.c };
                let placeholder =
                    KittyPlaceholder::decode_in_row(ch, cell.zerowidth(), previous_placeholder);
                if let Some(p) = placeholder {
                    previous_placeholder = Some(p);
                }
                let hyperlink = cell.hyperlink().map(|h| h.uri().to_string());

                // Fallback safety: ensure colors are always set.
                let _ = (default_fg, default_bg);
                row.push(RenderCell {
                    c: ch,
                    fg,
                    bg,
                    underline_color,
                    style,
                    hyperlink,
                    placeholder,
                });
            }
            rows.push(row);
        }
        rows
    }

    pub fn history_size(&self) -> usize {
        self.term.grid().history_size()
    }

    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    pub fn scroll_display_up(&mut self, lines: usize) {
        self.term.scroll_display(Scroll::Delta(lines as i32));
    }

    pub fn scroll_display_down(&mut self, lines: usize) {
        self.term.scroll_display(Scroll::Delta(-(lines as i32)));
    }

    pub fn scroll_display_top(&mut self) {
        self.term.scroll_display(Scroll::Top);
    }

    pub fn scroll_display_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn title(&self) -> Option<String> {
        self.events.lock().ok().and_then(|e| e.title.clone())
    }

    pub fn take_bell(&self) -> bool {
        let Ok(mut events) = self.events.lock() else {
            return false;
        };
        let bell = events.bell;
        events.bell = false;
        bell
    }

    pub fn take_clipboard_events(&self) -> Vec<TerminalClipboardEvent> {
        let Ok(mut events) = self.events.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut events.clipboard)
    }

    pub fn bracketed_paste_enabled(&self) -> bool {
        self.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::BRACKETED_PASTE)
    }

    pub fn mouse_reporting_enabled(&self) -> bool {
        self.term
            .mode()
            .intersects(alacritty_terminal::term::TermMode::MOUSE_MODE)
    }

    pub fn sgr_mouse_enabled(&self) -> bool {
        self.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::SGR_MOUSE)
    }

    pub fn utf8_mouse_enabled(&self) -> bool {
        self.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::UTF8_MOUSE)
    }

    pub fn mouse_motion_enabled(&self) -> bool {
        self.term.mode().intersects(
            alacritty_terminal::term::TermMode::MOUSE_MOTION
                | alacritty_terminal::term::TermMode::MOUSE_DRAG,
        )
    }

    pub fn application_cursor(&self) -> bool {
        self.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::APP_CURSOR)
    }

    pub fn application_keypad(&self) -> bool {
        self.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::APP_KEYPAD)
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalEngine;
    use crate::config::ColorConfig;

    #[test]
    fn processes_basic_text_and_cursor() {
        let mut engine = TerminalEngine::new(80, 24);
        engine.process_bytes(b"Hello\r\nWorld");
        assert_eq!(engine.cell_char(0, 0), Some('H'));
        assert_eq!(engine.cell_char(0, 4), Some('o'));
        assert_eq!(engine.cell_char(1, 0), Some('W'));
        let (line, col) = engine.cursor();
        assert_eq!(line, 1);
        assert_eq!(col, 5);
    }

    #[test]
    fn resize_updates_dimensions() {
        let mut engine = TerminalEngine::new(80, 24);
        engine.resize(100, 30);
        assert_eq!(engine.size(), (100, 30));
        assert!(engine.line_text(29).is_some());
        assert!(engine.line_text(30).is_none());
    }

    #[test]
    fn scrollback_viewport_can_scroll() {
        let mut engine = TerminalEngine::with_scrollback(20, 3, 100);
        // Generate enough lines to push into history.
        for i in 0..10 {
            engine.process_bytes(format!("line{i}\r\n").as_bytes());
        }
        let bottom = engine.visible_text();
        // Scroll up and ensure viewport content differs (history visible).
        engine.scroll_display_up(3);
        assert!(engine.display_offset() > 0);
        let scrolled = engine.visible_text();
        assert_ne!(bottom, scrolled);
        engine.scroll_display_bottom();
        assert_eq!(engine.display_offset(), 0);
    }

    #[test]
    fn reassembles_kitty_transmit_split_across_reads() {
        use base64::Engine as _;

        // 3x2 RGB image transmitted as a single kitty APC.
        let rgb: Vec<u8> = (0..18u8).collect();
        let encoded = base64::engine::general_purpose::STANDARD.encode(&rgb);
        let mut stream = Vec::new();
        stream.extend_from_slice(b"hello");
        stream.extend_from_slice(b"\x1b_Ga=T,f=24,i=42,s=3,v=2,c=3,r=1;");
        stream.extend_from_slice(encoded.as_bytes());
        stream.extend_from_slice(b"\x1b\\");
        stream.extend_from_slice(b"world");

        // Feed the stream with every possible split size: the APC (and the
        // text around it) must survive being cut at any byte boundary.
        for split in 1..=stream.len() {
            let mut engine = TerminalEngine::new(20, 5);
            for part in stream.chunks(split) {
                engine.process_bytes(part);
            }
            let img = engine
                .kitty_image(42)
                .unwrap_or_else(|| panic!("image lost for split {split}"));
            assert_eq!((img.width, img.height), (3, 2));
            assert_eq!(img.rgba.len(), 3 * 2 * 4);
            assert_eq!(engine.line_text(0).as_deref(), Some("helloworld"));
            assert_eq!(engine.kitty_placements().len(), 1);
        }
    }

    #[test]
    fn kitty_transmit_is_consumed_not_printed() {
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::STANDARD.encode([0u8; 4 * 3]);
        let payload = format!("\x1b_Ga=T,f=100,i=1,m=0;{encoded}\x1b\\");
        let mut engine = TerminalEngine::new(20, 5);
        engine.process_bytes(payload.as_bytes());
        assert_eq!(engine.line_text(0).as_deref(), Some(""));
    }

    #[test]
    fn render_viewport_includes_sgr_color() {
        let mut engine = TerminalEngine::new(20, 5);
        // Red foreground: ESC[31m
        engine.process_bytes(b"\x1b[31mR");
        let palette = ColorConfig::default();
        let rows = engine.render_viewport(&palette);
        assert_eq!(rows[0][0].c, 'R');
        assert_eq!(rows[0][0].fg, crate::term_colors::Rgb::from(palette.color1));
    }
}
