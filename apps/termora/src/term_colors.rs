//! Color palette resolution and terminal SGR color/attribute helpers.

use crate::config::{ColorConfig, Rgb8};

/// Resolved RGB color for rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_rgb8(c: Rgb8) -> Self {
        Self {
            r: c.r,
            g: c.g,
            b: c.b,
        }
    }

    pub fn scale(self, factor: f32) -> Self {
        let f = |c: u8| ((f32::from(c) * factor).clamp(0.0, 255.0)) as u8;
        Self {
            r: f(self.r),
            g: f(self.g),
            b: f(self.b),
        }
    }
}

impl From<Rgb8> for Rgb {
    fn from(c: Rgb8) -> Self {
        Self::from_rgb8(c)
    }
}

impl From<alacritty_terminal::vte::ansi::Rgb> for Rgb {
    fn from(c: alacritty_terminal::vte::ansi::Rgb) -> Self {
        Self {
            r: c.r,
            g: c.g,
            b: c.b,
        }
    }
}

/// Standard xterm 256-color palette value for index 16..256.
pub fn indexed_color(index: u8, palette: &ColorConfig) -> Rgb {
    match index {
        0..=15 => Rgb::from(palette.ansi(index)),
        16..=231 => {
            // 6x6x6 color cube.
            let i = index - 16;
            let r = i / 36;
            let g = (i / 6) % 6;
            let b = i % 6;
            let to = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
            Rgb::new(to(r), to(g), to(b))
        }
        232..=255 => {
            // Grayscale ramp.
            let v = 8 + 10 * (index - 232);
            Rgb::new(v, v, v)
        }
    }
}

/// Resolve a vte NamedColor to RGB using configured palette.
/// Dim named colors are derived; term overrides for named color slots are handled by caller if needed.
pub fn resolve_named(
    name: alacritty_terminal::vte::ansi::NamedColor,
    palette: &ColorConfig,
) -> Rgb {
    use alacritty_terminal::vte::ansi::NamedColor as NC;
    match name {
        NC::Black => Rgb::from(palette.color0),
        NC::Red => Rgb::from(palette.color1),
        NC::Green => Rgb::from(palette.color2),
        NC::Yellow => Rgb::from(palette.color3),
        NC::Blue => Rgb::from(palette.color4),
        NC::Magenta => Rgb::from(palette.color5),
        NC::Cyan => Rgb::from(palette.color6),
        NC::White => Rgb::from(palette.color7),
        NC::BrightBlack => Rgb::from(palette.color8),
        NC::BrightRed => Rgb::from(palette.color9),
        NC::BrightGreen => Rgb::from(palette.color10),
        NC::BrightYellow => Rgb::from(palette.color11),
        NC::BrightBlue => Rgb::from(palette.color12),
        NC::BrightMagenta => Rgb::from(palette.color13),
        NC::BrightCyan => Rgb::from(palette.color14),
        NC::BrightWhite => Rgb::from(palette.color15),
        NC::Foreground | NC::BrightForeground => Rgb::from(palette.foreground),
        NC::Background => Rgb::from(palette.background),
        NC::Cursor => Rgb::from(palette.cursor),
        NC::DimBlack => Rgb::from(palette.color0).scale(2.0 / 3.0),
        NC::DimRed => Rgb::from(palette.color1).scale(2.0 / 3.0),
        NC::DimGreen => Rgb::from(palette.color2).scale(2.0 / 3.0),
        NC::DimYellow => Rgb::from(palette.color3).scale(2.0 / 3.0),
        NC::DimBlue => Rgb::from(palette.color4).scale(2.0 / 3.0),
        NC::DimMagenta => Rgb::from(palette.color5).scale(2.0 / 3.0),
        NC::DimCyan => Rgb::from(palette.color6).scale(2.0 / 3.0),
        NC::DimWhite => Rgb::from(palette.color7).scale(2.0 / 3.0),
        NC::DimForeground => Rgb::from(palette.foreground).scale(2.0 / 3.0),
    }
}

/// Resolve a terminal color to RGB, considering term runtime color overrides and config palette.
pub fn resolve_color(
    color: alacritty_terminal::vte::ansi::Color,
    palette: &ColorConfig,
    term_colors: &alacritty_terminal::term::color::Colors,
) -> Rgb {
    use alacritty_terminal::vte::ansi::{Color, NamedColor};
    match color {
        Color::Spec(rgb) => Rgb::from(rgb),
        Color::Indexed(i) => {
            if let Some(override_rgb) = term_colors[i as usize] {
                Rgb::from(override_rgb)
            } else {
                indexed_color(i, palette)
            }
        }
        Color::Named(name) => {
            let idx = name as usize;
            // term_colors array is indexed by NamedColor discriminants in alacritty_terminal.
            if idx < 269 {
                if let Some(override_rgb) = term_colors[idx] {
                    return Rgb::from(override_rgb);
                }
            }
            // No override: use configured palette/default mapping.
            // Foreground/Background are primary defaults.
            match name {
                NamedColor::Foreground | NamedColor::BrightForeground => {
                    Rgb::from(palette.foreground)
                }
                NamedColor::Background => Rgb::from(palette.background),
                NamedColor::Cursor => Rgb::from(palette.cursor),
                _ => resolve_named(name, palette),
            }
        }
    }
}

/// Apply bold-as-bright for ANSI base colors 0-7 when appropriate.
pub fn bold_bright_color(
    color: alacritty_terminal::vte::ansi::Color,
    bold: bool,
) -> alacritty_terminal::vte::ansi::Color {
    use alacritty_terminal::vte::ansi::{Color, NamedColor};
    if !bold {
        return color;
    }
    match color {
        Color::Named(NamedColor::Black) => Color::Named(NamedColor::BrightBlack),
        Color::Named(NamedColor::Red) => Color::Named(NamedColor::BrightRed),
        Color::Named(NamedColor::Green) => Color::Named(NamedColor::BrightGreen),
        Color::Named(NamedColor::Yellow) => Color::Named(NamedColor::BrightYellow),
        Color::Named(NamedColor::Blue) => Color::Named(NamedColor::BrightBlue),
        Color::Named(NamedColor::Magenta) => Color::Named(NamedColor::BrightMagenta),
        Color::Named(NamedColor::Cyan) => Color::Named(NamedColor::BrightCyan),
        Color::Named(NamedColor::White) => Color::Named(NamedColor::BrightWhite),
        Color::Indexed(i @ 0..=7) => Color::Indexed(i + 8),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ColorConfig;
    use alacritty_terminal::term::color::Colors;
    use alacritty_terminal::vte::ansi::Color;

    #[test]
    fn indexed_cube_and_grayscale() {
        let p = ColorConfig::default();
        assert_eq!(indexed_color(16, &p), Rgb::new(0, 0, 0));
        assert_eq!(indexed_color(231, &p), Rgb::new(255, 255, 255));
        assert_eq!(indexed_color(232, &p), Rgb::new(8, 8, 8));
        assert_eq!(indexed_color(255, &p), Rgb::new(238, 238, 238));
    }

    #[test]
    fn spec_color_resolves_directly() {
        let p = ColorConfig::default();
        let tc = Colors::default();
        let c = Color::Spec(alacritty_terminal::vte::ansi::Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(resolve_color(c, &p, &tc), Rgb::new(1, 2, 3));
    }

    #[test]
    fn bold_bright_maps_base_ansi() {
        use alacritty_terminal::vte::ansi::NamedColor;
        assert_eq!(
            bold_bright_color(Color::Named(NamedColor::Red), true),
            Color::Named(NamedColor::BrightRed)
        );
        assert_eq!(
            bold_bright_color(Color::Indexed(2), true),
            Color::Indexed(10)
        );
        assert_eq!(
            bold_bright_color(Color::Indexed(10), true),
            Color::Indexed(10)
        );
    }
}
