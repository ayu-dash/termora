//! Kitty graphics protocol support.
//!
//! Kitty graphics travels over APC: `ESC _ G <control>;<payload> ESC \` (or BEL).
//! This module implements the subset needed to interoperate with real clients:
//!
//! * direct data transmission (`t=d`) in RGB (`f=24`), RGBA (`f=32`) and PNG
//!   (`f=100`) form, including multi-chunk transfers (`m=1`/`m=0`);
//! * unicode placeholder placements (`U=1`) as used by e.g. `ratatui-image`:
//!   the image is transmitted once and the application then writes the
//!   placeholder character `U+10EEEE` plus combining diacritics that encode the
//!   cell's position inside the image and its id;
//! * direct placements (`a=p`/`a=T` without `U`), stored with the cursor cell
//!   they were anchored at;
//! * deletion (`a=d`) for the common modes.
//!
//! The renderer consumes [`KittyGraphicsState::image`] and the placeholder
//! decoded from each cell ([`KittyPlaceholder::from_cell`]).

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;

/// Combining diacritics used by the unicode placeholder protocol, indexed by
/// cell coordinate. This is the table from kitty's `rowcolumn-diacritics.txt`.
pub const DIACRITICS: [char; 297] = [
    '\u{305}',
    '\u{30D}',
    '\u{30E}',
    '\u{310}',
    '\u{312}',
    '\u{33D}',
    '\u{33E}',
    '\u{33F}',
    '\u{346}',
    '\u{34A}',
    '\u{34B}',
    '\u{34C}',
    '\u{350}',
    '\u{351}',
    '\u{352}',
    '\u{357}',
    '\u{35B}',
    '\u{363}',
    '\u{364}',
    '\u{365}',
    '\u{366}',
    '\u{367}',
    '\u{368}',
    '\u{369}',
    '\u{36A}',
    '\u{36B}',
    '\u{36C}',
    '\u{36D}',
    '\u{36E}',
    '\u{36F}',
    '\u{483}',
    '\u{484}',
    '\u{485}',
    '\u{486}',
    '\u{487}',
    '\u{592}',
    '\u{593}',
    '\u{594}',
    '\u{595}',
    '\u{597}',
    '\u{598}',
    '\u{599}',
    '\u{59C}',
    '\u{59D}',
    '\u{59E}',
    '\u{59F}',
    '\u{5A0}',
    '\u{5A1}',
    '\u{5A8}',
    '\u{5A9}',
    '\u{5AB}',
    '\u{5AC}',
    '\u{5AF}',
    '\u{5C4}',
    '\u{610}',
    '\u{611}',
    '\u{612}',
    '\u{613}',
    '\u{614}',
    '\u{615}',
    '\u{616}',
    '\u{617}',
    '\u{657}',
    '\u{658}',
    '\u{659}',
    '\u{65A}',
    '\u{65B}',
    '\u{65D}',
    '\u{65E}',
    '\u{6D6}',
    '\u{6D7}',
    '\u{6D8}',
    '\u{6D9}',
    '\u{6DA}',
    '\u{6DB}',
    '\u{6DC}',
    '\u{6DF}',
    '\u{6E0}',
    '\u{6E1}',
    '\u{6E2}',
    '\u{6E4}',
    '\u{6E7}',
    '\u{6E8}',
    '\u{6EB}',
    '\u{6EC}',
    '\u{730}',
    '\u{732}',
    '\u{733}',
    '\u{735}',
    '\u{736}',
    '\u{73A}',
    '\u{73D}',
    '\u{73F}',
    '\u{740}',
    '\u{741}',
    '\u{743}',
    '\u{745}',
    '\u{747}',
    '\u{749}',
    '\u{74A}',
    '\u{7EB}',
    '\u{7EC}',
    '\u{7ED}',
    '\u{7EE}',
    '\u{7EF}',
    '\u{7F0}',
    '\u{7F1}',
    '\u{7F3}',
    '\u{816}',
    '\u{817}',
    '\u{818}',
    '\u{819}',
    '\u{81B}',
    '\u{81C}',
    '\u{81D}',
    '\u{81E}',
    '\u{81F}',
    '\u{820}',
    '\u{821}',
    '\u{822}',
    '\u{823}',
    '\u{825}',
    '\u{826}',
    '\u{827}',
    '\u{829}',
    '\u{82A}',
    '\u{82B}',
    '\u{82C}',
    '\u{82D}',
    '\u{951}',
    '\u{953}',
    '\u{954}',
    '\u{F82}',
    '\u{F83}',
    '\u{F86}',
    '\u{F87}',
    '\u{135D}',
    '\u{135E}',
    '\u{135F}',
    '\u{17DD}',
    '\u{193A}',
    '\u{1A17}',
    '\u{1A75}',
    '\u{1A76}',
    '\u{1A77}',
    '\u{1A78}',
    '\u{1A79}',
    '\u{1A7A}',
    '\u{1A7B}',
    '\u{1A7C}',
    '\u{1B6B}',
    '\u{1B6D}',
    '\u{1B6E}',
    '\u{1B6F}',
    '\u{1B70}',
    '\u{1B71}',
    '\u{1B72}',
    '\u{1B73}',
    '\u{1CD0}',
    '\u{1CD1}',
    '\u{1CD2}',
    '\u{1CDA}',
    '\u{1CDB}',
    '\u{1CE0}',
    '\u{1DC0}',
    '\u{1DC1}',
    '\u{1DC3}',
    '\u{1DC4}',
    '\u{1DC5}',
    '\u{1DC6}',
    '\u{1DC7}',
    '\u{1DC8}',
    '\u{1DC9}',
    '\u{1DCB}',
    '\u{1DCC}',
    '\u{1DD1}',
    '\u{1DD2}',
    '\u{1DD3}',
    '\u{1DD4}',
    '\u{1DD5}',
    '\u{1DD6}',
    '\u{1DD7}',
    '\u{1DD8}',
    '\u{1DD9}',
    '\u{1DDA}',
    '\u{1DDB}',
    '\u{1DDC}',
    '\u{1DDD}',
    '\u{1DDE}',
    '\u{1DDF}',
    '\u{1DE0}',
    '\u{1DE1}',
    '\u{1DE2}',
    '\u{1DE3}',
    '\u{1DE4}',
    '\u{1DE5}',
    '\u{1DE6}',
    '\u{1DFE}',
    '\u{20D0}',
    '\u{20D1}',
    '\u{20D4}',
    '\u{20D5}',
    '\u{20D6}',
    '\u{20D7}',
    '\u{20DB}',
    '\u{20DC}',
    '\u{20E1}',
    '\u{20E7}',
    '\u{20E9}',
    '\u{20F0}',
    '\u{2CEF}',
    '\u{2CF0}',
    '\u{2CF1}',
    '\u{2DE0}',
    '\u{2DE1}',
    '\u{2DE2}',
    '\u{2DE3}',
    '\u{2DE4}',
    '\u{2DE5}',
    '\u{2DE6}',
    '\u{2DE7}',
    '\u{2DE8}',
    '\u{2DE9}',
    '\u{2DEA}',
    '\u{2DEB}',
    '\u{2DEC}',
    '\u{2DED}',
    '\u{2DEE}',
    '\u{2DEF}',
    '\u{2DF0}',
    '\u{2DF1}',
    '\u{2DF2}',
    '\u{2DF3}',
    '\u{2DF4}',
    '\u{2DF5}',
    '\u{2DF6}',
    '\u{2DF7}',
    '\u{2DF8}',
    '\u{2DF9}',
    '\u{2DFA}',
    '\u{2DFB}',
    '\u{2DFC}',
    '\u{2DFD}',
    '\u{2DFE}',
    '\u{2DFF}',
    '\u{A66F}',
    '\u{A67C}',
    '\u{A67D}',
    '\u{A6F0}',
    '\u{A6F1}',
    '\u{A8E0}',
    '\u{A8E1}',
    '\u{A8E2}',
    '\u{A8E3}',
    '\u{A8E4}',
    '\u{A8E5}',
    '\u{A8E6}',
    '\u{A8E7}',
    '\u{A8E8}',
    '\u{A8E9}',
    '\u{A8EA}',
    '\u{A8EB}',
    '\u{A8EC}',
    '\u{A8ED}',
    '\u{A8EE}',
    '\u{A8EF}',
    '\u{A8F0}',
    '\u{A8F1}',
    '\u{AAB0}',
    '\u{AAB2}',
    '\u{AAB3}',
    '\u{AAB7}',
    '\u{AAB8}',
    '\u{AABE}',
    '\u{AABF}',
    '\u{AAC1}',
    '\u{FE20}',
    '\u{FE21}',
    '\u{FE22}',
    '\u{FE23}',
    '\u{FE24}',
    '\u{FE25}',
    '\u{FE26}',
    '\u{10A0F}',
    '\u{10A38}',
    '\u{1D185}',
    '\u{1D186}',
    '\u{1D187}',
    '\u{1D188}',
    '\u{1D189}',
    '\u{1D1AA}',
    '\u{1D1AB}',
    '\u{1D1AC}',
    '\u{1D1AD}',
    '\u{1D242}',
    '\u{1D243}',
    '\u{1D244}',
];

/// Upper bound on stored images; clients normally delete what they no longer
/// need, this only protects against misbehaving ones.
const MAX_IMAGES: usize = 32;

/// Placeholder cell character used with unicode placements.
pub const PLACEHOLDER_CHAR: char = '\u{10EEEE}';

/// Decoded unicode-placeholder metadata for a single terminal cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KittyPlaceholder {
    /// Row of the cell inside the image (cells, not pixels).
    pub row: u16,
    /// Column of the cell inside the image (cells, not pixels).
    pub col: u16,
    /// High byte of the image id.
    pub id_extra: u8,
}

impl KittyPlaceholder {
    /// Decode a cell: base char must be [`PLACEHOLDER_CHAR`] and the cell must
    /// carry three diacritics (row, column, id high byte).
    pub fn from_cell(c: char, zerowidth: Option<&[char]>) -> Option<Self> {
        if c != PLACEHOLDER_CHAR {
            return None;
        }
        let zw = zerowidth?;
        if zw.len() < 3 {
            return None;
        }
        Some(Self {
            row: diacritic_index(zw[0])?,
            col: diacritic_index(zw[1])?,
            id_extra: diacritic_index(zw[2])?.min(u8::MAX as u16) as u8,
        })
    }

    /// Placeholder that inherits from the previous placeholder on the row.
    ///
    /// Clients (e.g. `ratatui-image`) only spell out the first cell of a row;
    /// the remaining cells repeat the bare placeholder character and rely on
    /// inheritance: same row and id, column incremented by one.
    pub fn inherited_from(previous: Self) -> Self {
        Self {
            row: previous.row,
            col: previous.col.saturating_add(1),
            id_extra: previous.id_extra,
        }
    }

    /// Decode a placeholder cell, falling back to inheritance from the previous
    /// placeholder when the cell carries no (or partial) diacritics.
    pub fn decode_in_row(
        c: char,
        zerowidth: Option<&[char]>,
        previous: Option<Self>,
    ) -> Option<Self> {
        if c != PLACEHOLDER_CHAR {
            return None;
        }
        let phoned = Self::from_cell(c, zerowidth);
        match (phoned, previous) {
            (Some(p), _) => Some(p),
            (None, Some(prev)) => Some(Self::inherited_from(prev)),
            (None, None) => None,
        }
    }

    /// Full image id: high byte from the placeholder, low three bytes from the
    /// cell foreground color (that is how clients smuggle the id in).
    pub fn image_id(self, fg: (u8, u8, u8)) -> u32 {
        ((self.id_extra as u32) << 24) | ((fg.0 as u32) << 16) | ((fg.1 as u32) << 8) | fg.2 as u32
    }
}

/// Map a combining diacritic back to its coordinate index.
///
/// The table is sorted by codepoint, so a binary search is exact and cheap even
/// when called for every cell on every frame.
pub fn diacritic_index(ch: char) -> Option<u16> {
    DIACRITICS.binary_search(&ch).ok().map(|i| i as u16)
}

/// A decoded image ready to be drawn.
#[derive(Debug)]
pub struct KittyImage {
    pub width: u32,
    pub height: u32,
    /// Straight (non-premultiplied) RGBA8 pixels.
    pub rgba: Vec<u8>,
    /// Bumped every time the image data is replaced.
    pub generation: u64,
}

/// Direct placement: the image is anchored to a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KittyPlacement {
    pub image_id: u32,
    pub placement_id: u32,
    /// Column of the top-left cell (relative to the viewport).
    pub col: i32,
    /// Row of the top-left cell (relative to the viewport).
    pub row: i32,
    /// Size in cells; 0 means "derive from image size".
    pub cols: u32,
    pub rows: u32,
}

#[derive(Debug, Default)]
struct Pending {
    action: char,
    format: u32,
    id: u32,
    placement_id: u32,
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
    unicode: bool,
    cursor: (u16, u16),
    data: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct KittyGraphicsState {
    images: HashMap<u32, Arc<KittyImage>>,
    placements: Vec<KittyPlacement>,
    pending: Option<Pending>,
    generation: u64,
    next_id: u32,
}

impl KittyGraphicsState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn image(&self, id: u32) -> Option<Arc<KittyImage>> {
        self.images.get(&id).cloned()
    }

    pub fn placements(&self) -> &[KittyPlacement] {
        &self.placements
    }

    /// Handle one complete APC payload (content between `ESC _ G` and `ST`/BEL).
    ///
    /// `cursor` is the terminal cursor position at the time the sequence was
    /// parsed, used as the anchor for direct placements.
    /// Returns true when the payload was a kitty graphics command.
    pub fn handle_apc_g_payload(&mut self, payload: &str, cursor: (u16, u16)) -> bool {
        let (control, data_part) = match payload.split_once(';') {
            Some((c, d)) => (c, d),
            None => (payload, ""),
        };

        // Chunk continuations carry only `m=...` (no action key).
        if self.pending.is_some() && !control.contains("a=") {
            return self.continue_chunk(control, data_part);
        }

        let ctl = match Control::parse(control) {
            Some(c) => c,
            None => return false,
        };

        match ctl.action {
            't' | 'T' => self.transmit(ctl, data_part, cursor),
            'p' => {
                if let Some(id) = ctl.id {
                    self.place_direct(ctl, id, cursor);
                }
                true
            }
            'd' => {
                self.delete(ctl);
                true
            }
            'q' => true,
            _ => false,
        }
    }

    fn continue_chunk(&mut self, control: &str, data_part: &str) -> bool {
        let more = control.split(',').any(|p| {
            let p = p.trim();
            p == "m=1" || p == "m=0"
        });
        let more = control
            .split(',')
            .find_map(|p| p.trim().strip_prefix("m="))
            .map(|v| v == "1")
            .unwrap_or(more);

        let Some(mut pending) = self.pending.take() else {
            return false;
        };
        if let Some(bytes) = decode_base64(data_part) {
            pending.data.extend_from_slice(&bytes);
        }
        if more {
            self.pending = Some(pending);
        } else {
            self.finish_transmit(pending);
        }
        true
    }

    fn transmit(&mut self, ctl: Control, data_part: &str, cursor: (u16, u16)) -> bool {
        let id = ctl.id.unwrap_or_else(|| {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            self.next_id
        });
        let mut pending = Pending {
            action: ctl.action,
            format: ctl.format,
            id,
            placement_id: ctl.placement_id,
            width: ctl.width,
            height: ctl.height,
            cols: ctl.cols,
            rows: ctl.rows,
            unicode: ctl.unicode,
            cursor,
            data: Vec::new(),
        };
        if let Some(bytes) = decode_base64(data_part) {
            pending.data.extend_from_slice(&bytes);
        }
        if ctl.more {
            self.pending = Some(pending);
        } else {
            self.finish_transmit(pending);
        }
        true
    }

    fn finish_transmit(&mut self, pending: Pending) {
        let Some((width, height, rgba)) =
            decode_pixels(pending.format, pending.width, pending.height, &pending.data)
        else {
            return;
        };
        self.generation = self.generation.wrapping_add(1);
        // Safety net against unbounded growth: keep the most recent images.
        while self.images.len() >= MAX_IMAGES {
            let Some(oldest) = self
                .images
                .iter()
                .min_by_key(|(_, img)| img.generation)
                .map(|(id, _)| *id)
            else {
                break;
            };
            self.images.remove(&oldest);
            self.placements.retain(|p| p.image_id != oldest);
        }
        self.images.insert(
            pending.id,
            Arc::new(KittyImage {
                width,
                height,
                rgba,
                generation: self.generation,
            }),
        );

        let place = pending.action == 'T' && !pending.unicode;
        if place {
            let (col, row) = (pending.cursor.0 as i32, pending.cursor.1 as i32);
            self.upsert_placement(KittyPlacement {
                image_id: pending.id,
                placement_id: pending.placement_id,
                col,
                row,
                cols: pending.cols,
                rows: pending.rows,
            });
        }
    }

    fn place_direct(&mut self, ctl: Control, id: u32, cursor: (u16, u16)) {
        if !self.images.contains_key(&id) {
            return;
        }
        let col = cursor.0 as i32 + ctl.x.unwrap_or(0);
        let row = cursor.1 as i32 + ctl.y.unwrap_or(0);
        self.upsert_placement(KittyPlacement {
            image_id: id,
            placement_id: ctl.placement_id,
            col,
            row,
            cols: ctl.cols,
            rows: ctl.rows,
        });
    }

    fn upsert_placement(&mut self, placement: KittyPlacement) {
        if let Some(existing) = self
            .placements
            .iter_mut()
            .find(|p| p.image_id == placement.image_id && p.placement_id == placement.placement_id)
        {
            *existing = placement;
        } else {
            self.placements.push(placement);
        }
    }

    fn delete(&mut self, ctl: Control) {
        let mode = ctl.delete.unwrap_or('a');
        let target_id = ctl.id;
        let target_placement = ctl.placement_id;
        match mode {
            'a' | 'A' => {
                // Delete all placements (and data for lowercase 'a').
                self.placements.clear();
                if mode == 'a' {
                    self.images.clear();
                }
            }
            'i' | 'I' => {
                if let Some(id) = target_id {
                    self.placements.retain(|p| p.image_id != id);
                    if mode == 'i' {
                        self.images.remove(&id);
                    }
                }
            }
            'p' | 'P' => {
                self.placements.retain(|p| {
                    !(Some(p.image_id) == target_id
                        && (target_placement == 0 || p.placement_id == target_placement))
                });
            }
            _ => {}
        }
    }
}

/// Parsed control data of a kitty graphics command.
#[derive(Debug, Default)]
struct Control {
    action: char,
    format: u32,
    id: Option<u32>,
    placement_id: u32,
    cols: u32,
    rows: u32,
    width: u32,
    height: u32,
    more: bool,
    unicode: bool,
    delete: Option<char>,
    x: Option<i32>,
    y: Option<i32>,
}

impl Control {
    fn parse(control: &str) -> Option<Self> {
        let mut ctl = Control {
            action: 't',
            format: 32,
            ..Control::default()
        };
        for part in control.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let Some((k, v)) = part.split_once('=') else {
                continue;
            };
            match k {
                "a" => ctl.action = v.chars().next().unwrap_or('t'),
                "f" => ctl.format = v.parse().unwrap_or(32),
                "i" => ctl.id = v.parse().ok(),
                "p" => ctl.placement_id = v.parse().unwrap_or(0),
                "c" => ctl.cols = v.parse().unwrap_or(0),
                "r" => ctl.rows = v.parse().unwrap_or(0),
                "s" => ctl.width = v.parse().unwrap_or(0),
                "v" => ctl.height = v.parse().unwrap_or(0),
                "m" => ctl.more = v == "1",
                "U" => ctl.unicode = v == "1",
                "d" => ctl.delete = v.chars().next(),
                "x" => ctl.x = v.parse().ok(),
                "y" => ctl.y = v.parse().ok(),
                // Unsupported keys (`t`, `q`, `z`, `C`, `w`, `h`, `X`, `Y`, ...) are ignored.
                _ => {}
            }
        }
        Some(ctl)
    }
}

fn decode_base64(data: &str) -> Option<Vec<u8>> {
    let engine = base64::engine::general_purpose::STANDARD;
    engine
        .decode(data)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(data))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(data))
        .ok()
}

/// Turn the raw transmitted payload into straight RGBA8 pixels.
fn decode_pixels(format: u32, width: u32, height: u32, data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    match format {
        // RGB8
        24 => {
            let (w, h) = (width, height);
            if w == 0 || h == 0 || data.len() < (w as usize) * (h as usize) * 3 {
                return None;
            }
            let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
            for px in data.chunks_exact(3).take((w as usize) * (h as usize)) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 0xFF]);
            }
            Some((w, h, rgba))
        }
        // RGBA8
        32 => {
            let (w, h) = (width, height);
            if w == 0 || h == 0 || data.len() < (w as usize) * (h as usize) * 4 {
                return None;
            }
            Some((w, h, data[..(w as usize) * (h as usize) * 4].to_vec()))
        }
        // PNG
        100 => {
            let img = image::load_from_memory(data).ok()?;
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            Some((w, h, rgba.into_raw()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 30, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("encode png");
        out.into_inner()
    }

    fn b64(data: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(data)
    }

    #[test]
    fn parses_single_chunk_png_transmit() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(4, 3);
        let payload = format!("a=t,f=100,i=7;{}", b64(&png));
        assert!(state.handle_apc_g_payload(&payload, (0, 0)));
        let img = state.image(7).expect("image stored");
        assert_eq!((img.width, img.height), (4, 3));
        assert_eq!(img.rgba.len(), 4 * 3 * 4);
    }

    #[test]
    fn accumulates_multiple_chunks() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(8, 8);
        let encoded = b64(&png);
        let (a, b) = encoded.split_at(encoded.len() / 2);
        assert!(state.handle_apc_g_payload(&format!("a=t,f=100,i=9,m=1;{a}"), (0, 0)));
        assert!(state.handle_apc_g_payload(&format!("m=0;{b}"), (0, 0)));
        let img = state.image(9).expect("image stored");
        assert_eq!((img.width, img.height), (8, 8));
    }

    #[test]
    fn raw_rgb_transmit_converts_to_rgba() {
        let mut state = KittyGraphicsState::new();
        let payload = format!("a=t,f=24,i=3,s=2,v=1;{}", b64(&[255, 0, 0, 0, 255, 0]));
        assert!(state.handle_apc_g_payload(&payload, (0, 0)));
        let img = state.image(3).expect("image stored");
        assert_eq!(img.rgba, vec![255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn unicode_transmit_does_not_create_direct_placement() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(2, 2);
        let payload = format!("a=T,U=1,f=100,i=5;{}", b64(&png));
        state.handle_apc_g_payload(&payload, (3, 4));
        assert!(state.image(5).is_some());
        assert!(state.placements().is_empty());
    }

    #[test]
    fn direct_placement_uses_cursor() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(2, 2);
        state.handle_apc_g_payload(&format!("a=t,f=100,i=11;{}", b64(&png)), (0, 0));
        // a=p places an already transmitted image at the cursor.
        state.handle_apc_g_payload("a=p,i=11,p=2,c=4,r=3", (6, 9));
        let placements = state.placements();
        assert_eq!(placements.len(), 1);
        assert_eq!(placements[0].col, 6);
        assert_eq!(placements[0].row, 9);
        assert_eq!((placements[0].cols, placements[0].rows), (4, 3));
    }

    #[test]
    fn delete_image_removes_placements_and_data() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(2, 2);
        state.handle_apc_g_payload(&format!("a=t,f=100,i=21;{}", b64(&png)), (0, 0));
        state.handle_apc_g_payload("a=p,i=21", (1, 1));
        assert_eq!(state.placements().len(), 1);
        state.handle_apc_g_payload("a=d,d=i,i=21", (0, 0));
        assert!(state.image(21).is_none());
        assert!(state.placements().is_empty());
    }

    #[test]
    fn delete_all_placements_keeps_data() {
        let mut state = KittyGraphicsState::new();
        let png = rgb_png(2, 2);
        state.handle_apc_g_payload(&format!("a=t,f=100,i=31;{}", b64(&png)), (0, 0));
        state.handle_apc_g_payload("a=p,i=31", (0, 0));
        state.handle_apc_g_payload("a=d,d=A", (0, 0));
        assert!(state.placements().is_empty());
        assert!(state.image(31).is_some());
    }

    #[test]
    fn placeholder_cell_decodes_to_image_id() {
        let cell = (
            PLACEHOLDER_CHAR,
            [DIACRITICS[2], DIACRITICS[5], DIACRITICS[1]],
        );
        let ph = KittyPlaceholder::from_cell(cell.0, Some(&cell.1)).expect("placeholder");
        assert_eq!(ph.row, 2);
        assert_eq!(ph.col, 5);
        assert_eq!(ph.id_extra, 1);
        // id color bytes are r, g, b in the high three bytes after id_extra.
        assert_eq!(ph.image_id((0x12, 0x34, 0x56)), 0x0112_3456);
    }

    #[test]
    fn placeholder_without_diacritics_inherits_previous_column() {
        let first = KittyPlaceholder::from_cell(
            PLACEHOLDER_CHAR,
            Some(&[DIACRITICS[4], DIACRITICS[7], DIACRITICS[2]]),
        )
        .expect("explicit placeholder");
        let second = KittyPlaceholder::decode_in_row(PLACEHOLDER_CHAR, None, Some(first))
            .expect("inherited");
        assert_eq!(second.row, 4);
        assert_eq!(second.col, 8);
        assert_eq!(second.id_extra, 2);
        let third = KittyPlaceholder::decode_in_row(PLACEHOLDER_CHAR, None, Some(second))
            .expect("inherited");
        assert_eq!(third.col, 9);
        assert!(KittyPlaceholder::decode_in_row(PLACEHOLDER_CHAR, None, None).is_none());
    }

    #[test]
    fn placeholder_requires_three_diacritics() {
        assert!(KittyPlaceholder::from_cell(PLACEHOLDER_CHAR, Some(&[DIACRITICS[0]])).is_none());
        assert!(KittyPlaceholder::from_cell(
            'A',
            Some(&[DIACRITICS[0], DIACRITICS[1], DIACRITICS[2]])
        )
        .is_none());
    }
}
