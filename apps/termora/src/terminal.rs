//! Terminal engine adapter (alacritty_terminal-backed, minimal).

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config as TermConfig;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi;

#[derive(Clone, Default)]
pub struct TermEventListener;

impl EventListener for TermEventListener {
    fn send_event(&self, _event: Event) {
        // TODO: forward events (title, bell, clipboard, etc.) to application/session.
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

pub struct TerminalEngine {
    term: Term<TermEventListener>,
    parser: ansi::Processor,
    size: TermSize,
}

impl TerminalEngine {
    pub fn new(cols: u16, rows: u16) -> Self {
        let size = TermSize {
            cols: cols as usize,
            rows: rows as usize,
        };
        let term = Term::new(TermConfig::default(), &size, TermEventListener);
        let parser = ansi::Processor::new();
        Self { term, parser, size }
    }

    pub fn process_bytes(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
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

    pub fn cursor(&self) -> (i32, usize) {
        let point = self.term.grid().cursor.point;
        (point.line.0, point.column.0)
    }

    /// Returns the visible line as a String (trimmed of trailing spaces for convenience).
    pub fn line_text(&self, line: usize) -> Option<String> {
        if line >= self.size.rows {
            return None;
        }
        let mut s = String::with_capacity(self.size.cols);
        for col in 0..self.size.cols {
            let c = self.term.grid()[Line(line as i32)][Column(col)].c;
            s.push(if c == '\0' { ' ' } else { c });
        }
        Some(s.trim_end().to_string())
    }

    pub fn cell_char(&self, line: usize, col: usize) -> Option<char> {
        if line >= self.size.rows || col >= self.size.cols {
            return None;
        }
        let c = self.term.grid()[Line(line as i32)][Column(col)].c;
        Some(if c == '\0' { ' ' } else { c })
    }

    /// Visible screen contents as lines (top to bottom).
    pub fn visible_text(&self) -> Vec<String> {
        (0..self.size.rows)
            .map(|i| self.line_text(i).unwrap_or_default())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalEngine;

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
}
