//! Input encoding helpers (key/modifier to terminal byte sequences).
//!
//! This module provides basic mappings for common keys in normal cursor mode.
//! Application cursor/keypad modes and full GUI key event translation will require
//! terminal-state-aware mapping integrated with the UI (future work).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
    };
}

/// Encode a key/modifier combination into bytes for the PTY.
/// Returns an empty vector for unsupported combinations.
pub fn encode_key(key: Key, mods: Modifiers) -> Vec<u8> {
    // Alt/meta prefix (ESC) for simple cases.
    let mut prefix: &[u8] = b"";
    if mods.alt && !matches!(key, Key::Char(_)) {
        prefix = b"\x1b";
    }

    let seq: Vec<u8> = match key {
        Key::Char(c) => encode_char(c, mods),
        Key::Enter => b"\r".to_vec(),
        Key::Tab => {
            if mods.shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        Key::Backspace => {
            if mods.alt {
                b"\x1b\x7f".to_vec()
            } else {
                b"\x7f".to_vec()
            }
        }
        Key::Escape => b"\x1b".to_vec(),
        Key::Up => b"\x1b[A".to_vec(),
        Key::Down => b"\x1b[B".to_vec(),
        Key::Right => b"\x1b[C".to_vec(),
        Key::Left => b"\x1b[D".to_vec(),
        Key::Home => b"\x1b[H".to_vec(),
        Key::End => b"\x1b[F".to_vec(),
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::F(n) => encode_fkey(n).to_vec(),
    };

    if prefix.is_empty() || matches!(key, Key::Char(_)) {
        seq
    } else {
        [prefix, &seq].concat()
    }
}

fn encode_char(c: char, mods: Modifiers) -> Vec<u8> {
    if mods.ctrl {
        // Basic Ctrl handling for ASCII letters/@/[.._ and space.
        let b = match c {
            '@' | ' ' => Some(0x00),
            'a'..='z' => Some((c as u8) - b'a' + 1),
            'A'..='Z' => Some((c as u8) - b'A' + 1),
            '[' => Some(0x1b),
            '\\' => Some(0x1c),
            ']' => Some(0x1d),
            '^' => Some(0x1e),
            '_' => Some(0x1f),
            '?' => Some(0x7f),
            _ => None,
        };
        if let Some(byte) = b {
            let v = vec![byte];
            return if mods.alt {
                [b"\x1b".as_slice(), &v].concat()
            } else {
                v
            };
        }
    }

    let mut buf = [0u8; 4];
    let s = c.encode_utf8(&mut buf);
    let v = s.as_bytes().to_vec();
    if mods.alt {
        [b"\x1b".as_slice(), &v].concat()
    } else {
        v
    }
}

fn encode_fkey(n: u8) -> &'static [u8] {
    match n {
        1 => b"\x1bOP",
        2 => b"\x1bOQ",
        3 => b"\x1bOR",
        4 => b"\x1bOS",
        5 => b"\x1b[15~",
        6 => b"\x1b[17~",
        7 => b"\x1b[18~",
        8 => b"\x1b[19~",
        9 => b"\x1b[20~",
        10 => b"\x1b[21~",
        11 => b"\x1b[23~",
        12 => b"\x1b[24~",
        _ => b"",
    }
}

#[cfg(test)]
mod tests {
    use super::{encode_key, Key, Modifiers};

    #[test]
    fn encodes_basic_keys() {
        assert_eq!(encode_key(Key::Enter, Modifiers::NONE), b"\r");
        assert_eq!(encode_key(Key::Escape, Modifiers::NONE), b"\x1b");
        assert_eq!(encode_key(Key::Up, Modifiers::NONE), b"\x1b[A");
        assert_eq!(encode_key(Key::Delete, Modifiers::NONE), b"\x1b[3~");
        assert_eq!(encode_key(Key::F(1), Modifiers::NONE), b"\x1bOP");
    }

    #[test]
    fn encodes_ctrl_char() {
        assert_eq!(
            encode_key(
                Key::Char('c'),
                Modifiers {
                    ctrl: true,
                    ..Modifiers::NONE
                }
            ),
            vec![0x03]
        );
        assert_eq!(
            encode_key(
                Key::Char('C'),
                Modifiers {
                    ctrl: true,
                    ..Modifiers::NONE
                }
            ),
            vec![0x03]
        );
    }

    #[test]
    fn encodes_unicode_char() {
        assert_eq!(
            encode_key(Key::Char('你'), Modifiers::NONE),
            "你".as_bytes()
        );
    }
}
