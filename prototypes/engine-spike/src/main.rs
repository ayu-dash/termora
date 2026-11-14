use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use alacritty_terminal::term::Term;
use alacritty_terminal::vte::ansi;

#[derive(Clone)]
struct NoopListener;

impl EventListener for NoopListener {
    fn send_event(&self, _event: Event) {}
}

#[derive(Clone, Copy)]
struct Size {
    cols: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

fn main() -> anyhow::Result<()> {
    let size = Size { cols: 80, lines: 24 };
    let config = Config::default();
    let mut term: Term<NoopListener> = Term::new(config, &size, NoopListener);
    let mut parser: ansi::Processor = ansi::Processor::new();

    // Basic text + cursor movement + SGR sequence (incremental-style feeding).
    for chunk in [b"Hello".as_slice(), b", world!\r\n".as_slice(), b"\x1b[31mRED\x1b[0m".as_slice()] {
        parser.advance(&mut term, chunk);
    }

    let cursor = term.grid().cursor.point;
    let c0 = term.grid()[Line(0)][Column(0)].c;
    let c1 = term.grid()[Line(0)][Column(1)].c;
    let red_cell = term.grid()[Line(1)][Column(0)].c;

    println!("cursor=({},{})", cursor.line.0, cursor.column.0);
    println!("line0_start={}{}", c0, c1);
    println!("line1_start={}", red_cell);
    println!("contains_RED={}", red_cell == 'R');

    if red_cell != 'R' {
        anyhow::bail!("expected 'R' at (line 1, col 0)");
    }

    // Resize smoke test.
    term.resize(Size { cols: 100, lines: 30 });
    let resized_cursor = term.grid().cursor.point;
    println!("resized_cursor=({},{})", resized_cursor.line.0, resized_cursor.column.0);
    println!("engine_spike_ok=true");
    Ok(())
}
