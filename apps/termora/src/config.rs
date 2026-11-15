use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// 8-bit RGB color used for terminal palette/config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl fmt::Display for Rgb8 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl FromStr for Rgb8 {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let s = s.trim();
        let hex = s.strip_prefix('#').unwrap_or(s);
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).context("invalid red component")?;
                let g = u8::from_str_radix(&hex[2..4], 16).context("invalid green component")?;
                let b = u8::from_str_radix(&hex[4..6], 16).context("invalid blue component")?;
                Ok(Self { r, g, b })
            }
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).context("invalid red component")?;
                let g = u8::from_str_radix(&hex[1..2], 16).context("invalid green component")?;
                let b = u8::from_str_radix(&hex[2..3], 16).context("invalid blue component")?;
                Ok(Self {
                    r: (r << 4) | r,
                    g: (g << 4) | g,
                    b: (b << 4) | b,
                })
            }
            8 => {
                // Accept #RRGGBBAA, ignore alpha for terminal color config.
                let r = u8::from_str_radix(&hex[0..2], 16).context("invalid red component")?;
                let g = u8::from_str_radix(&hex[2..4], 16).context("invalid green component")?;
                let b = u8::from_str_radix(&hex[4..6], 16).context("invalid blue component")?;
                let _a = u8::from_str_radix(&hex[6..8], 16).context("invalid alpha component")?;
                Ok(Self { r, g, b })
            }
            _ => bail!("invalid color '{s}': expected #RGB, #RRGGBB, or #RRGGBBAA"),
        }
    }
}

impl Serialize for Rgb8 {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb8 {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Rgb8::from_str(&s).map_err(serde::de::Error::custom)
    }
}

/// Terminal color palette configuration ([colors]).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorConfig {
    pub foreground: Rgb8,
    pub background: Rgb8,
    pub cursor: Rgb8,

    pub color0: Rgb8,
    pub color1: Rgb8,
    pub color2: Rgb8,
    pub color3: Rgb8,
    pub color4: Rgb8,
    pub color5: Rgb8,
    pub color6: Rgb8,
    pub color7: Rgb8,
    pub color8: Rgb8,
    pub color9: Rgb8,
    pub color10: Rgb8,
    pub color11: Rgb8,
    pub color12: Rgb8,
    pub color13: Rgb8,
    pub color14: Rgb8,
    pub color15: Rgb8,
}

impl Default for ColorConfig {
    fn default() -> Self {
        // Default dark palette (sensible baseline; user-overridable via [colors]).
        Self {
            foreground: Rgb8::new(0xdc, 0xdc, 0xdc),
            background: Rgb8::new(0x12, 0x12, 0x17),
            cursor: Rgb8::new(0xdc, 0xdc, 0xdc),
            color0: Rgb8::new(0x00, 0x00, 0x00),  // black
            color1: Rgb8::new(0xcd, 0x31, 0x31),  // red
            color2: Rgb8::new(0x0d, 0xbc, 0x79),  // green
            color3: Rgb8::new(0xe5, 0xe5, 0x10),  // yellow
            color4: Rgb8::new(0x24, 0x72, 0xc8),  // blue
            color5: Rgb8::new(0xbc, 0x3f, 0xbc),  // magenta
            color6: Rgb8::new(0x11, 0xa8, 0xcd),  // cyan
            color7: Rgb8::new(0xe5, 0xe5, 0xe5),  // white
            color8: Rgb8::new(0x66, 0x66, 0x66),  // bright black
            color9: Rgb8::new(0xf1, 0x4c, 0x4c),  // bright red
            color10: Rgb8::new(0x23, 0xd1, 0x8b), // bright green
            color11: Rgb8::new(0xf5, 0xf5, 0x43), // bright yellow
            color12: Rgb8::new(0x3b, 0x8e, 0xea), // bright blue
            color13: Rgb8::new(0xd6, 0x70, 0xd6), // bright magenta
            color14: Rgb8::new(0x29, 0xb8, 0xdb), // bright cyan
            color15: Rgb8::new(0xff, 0xff, 0xff), // bright white
        }
    }
}

impl ColorConfig {
    /// Base ANSI color 0..16. Out-of-range falls back to foreground.
    pub fn ansi(&self, index: u8) -> Rgb8 {
        match index {
            0 => self.color0,
            1 => self.color1,
            2 => self.color2,
            3 => self.color3,
            4 => self.color4,
            5 => self.color5,
            6 => self.color6,
            7 => self.color7,
            8 => self.color8,
            9 => self.color9,
            10 => self.color10,
            11 => self.color11,
            12 => self.color12,
            13 => self.color13,
            14 => self.color14,
            15 => self.color15,
            _ => self.foreground,
        }
    }
}

/// Top-level application configuration (TOML).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub terminal: TerminalConfig,
    pub font: FontConfig,
    pub window: WindowConfig,
    pub colors: ColorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    /// Preferred shell program. If unset, $SHELL or /bin/sh is used.
    pub shell: Option<String>,
    /// Optional shell arguments.
    pub args: Vec<String>,
    /// Scrollback history lines.
    pub scrollback_lines: usize,
    /// TERM environment variable for the child process.
    pub term: String,
    /// COLORTERM environment variable for the child process.
    pub colorterm: Option<String>,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            shell: None,
            args: Vec::new(),
            scrollback_lines: 10_000,
            term: "xterm-256color".to_string(),
            colorterm: Some("truecolor".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "monospace".to_string(),
            size: 12.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub columns: u16,
    pub rows: u16,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            columns: 80,
            rows: 24,
        }
    }
}

impl AppConfig {
    pub fn load_from_path(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("failed to read config file: {}", path.display()))?;
        let cfg: AppConfig = toml::from_str(&content)
            .with_context(|| format!("failed to parse config TOML: {}", path.display()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Load config from an explicit path. `~`/`~/...` is expanded to the home directory.
    pub fn load_from_path_str(path: &str) -> Result<Self> {
        let path = Self::expand_tilde(path);
        Self::load_from_path(&path)
    }

    pub fn load_default_path() -> Result<Self> {
        let path = Self::default_config_path();
        if let Some(path) = path {
            if path.exists() {
                return Self::load_from_path(&path);
            }
        }
        let cfg = Self::default();
        cfg.validate()?;
        Ok(cfg)
    }

    /// Load config from explicit path if provided, otherwise default path/fallback behavior.
    pub fn load(explicit_path: Option<&str>) -> Result<Self> {
        if let Some(path) = explicit_path {
            return Self::load_from_path_str(path);
        }
        Self::load_default_path()
    }

    pub fn default_config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("termora").join("config.toml"))
    }

    pub fn expand_tilde(path: &str) -> PathBuf {
        if path == "~" {
            if let Some(home) = dirs::home_dir() {
                return home;
            }
        } else if let Some(rest) = path.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                return home.join(rest);
            }
        }
        PathBuf::from(path)
    }

    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(self.window.columns > 0, "window.columns must be > 0");
        anyhow::ensure!(self.window.rows > 0, "window.rows must be > 0");
        anyhow::ensure!(self.font.size > 0.0, "font.size must be > 0");
        anyhow::ensure!(
            self.terminal.scrollback_lines > 0,
            "terminal.scrollback_lines must be > 0"
        );
        Ok(())
    }

    pub fn to_toml_string(&self) -> Result<String> {
        toml::to_string_pretty(self).context("failed to serialize config to TOML")
    }
}

/// Runtime configuration for a terminal session/process spawn.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    pub shell: String,
    pub args: Vec<String>,
    pub cols: u16,
    pub rows: u16,
    pub term: String,
    pub colorterm: Option<String>,
    pub scrollback_lines: usize,
}

impl Default for SessionConfig {
    fn default() -> Self {
        let app = AppConfig::default();
        Self::from_app_config(&app)
    }
}

impl SessionConfig {
    pub fn from_app_config(app: &AppConfig) -> Self {
        let shell = app
            .terminal
            .shell
            .clone()
            .or_else(|| std::env::var("SHELL").ok())
            .unwrap_or_else(|| "/bin/sh".to_string());
        Self {
            shell,
            args: app.terminal.args.clone(),
            cols: app.window.columns.max(1),
            rows: app.window.rows.max(1),
            term: app.terminal.term.clone(),
            colorterm: app.terminal.colorterm.clone(),
            scrollback_lines: app.terminal.scrollback_lines.max(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_app_config_is_valid() {
        let cfg = AppConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.colors.foreground, Rgb8::new(0xdc, 0xdc, 0xdc));
        assert_eq!(cfg.colors.color1, Rgb8::new(0xcd, 0x31, 0x31));
    }

    #[test]
    fn parses_minimal_toml() {
        let toml = r#"
            [window]
            columns = 120
            rows = 40
        "#;
        let cfg: AppConfig = toml::from_str(toml).unwrap();
        assert_eq!(cfg.window.columns, 120);
        assert_eq!(cfg.window.rows, 40);
        assert_eq!(cfg.terminal.term, "xterm-256color");
        // colors fall back to defaults
        assert_eq!(cfg.colors.background, Rgb8::new(0x12, 0x12, 0x17));
    }

    #[test]
    fn parses_color_overrides() {
        let toml = r##"
            [colors]
            foreground = "#eeeeee"
            background = "#101010"
            color1 = "#ff0000"
        "##;
        let cfg: AppConfig = toml::from_str(toml).unwrap();
        assert_eq!(cfg.colors.foreground, Rgb8::new(0xee, 0xee, 0xee));
        assert_eq!(cfg.colors.background, Rgb8::new(0x10, 0x10, 0x10));
        assert_eq!(cfg.colors.color1, Rgb8::new(0xff, 0x00, 0x00));
        // unspecified keys keep defaults
        assert_eq!(cfg.colors.color2, Rgb8::new(0x0d, 0xbc, 0x79));
    }

    #[test]
    fn rejects_invalid_color() {
        let toml = r##"
            [colors]
            foreground = "nope"
        "##;
        assert!(toml::from_str::<AppConfig>(toml).is_err());
    }

    #[test]
    fn session_config_from_defaults_has_shell_and_size() {
        let cfg = SessionConfig::default();
        assert!(cfg.cols >= 1);
        assert!(cfg.rows >= 1);
        assert!(!cfg.shell.is_empty());
    }

    #[test]
    fn expands_tilde_path() {
        if let Some(home) = dirs::home_dir() {
            assert_eq!(AppConfig::expand_tilde("~"), home);
            assert_eq!(
                AppConfig::expand_tilde("~/config.toml"),
                home.join("config.toml")
            );
        }
        assert_eq!(
            AppConfig::expand_tilde("/tmp/x.toml"),
            std::path::PathBuf::from("/tmp/x.toml")
        );
    }

    #[test]
    fn loads_explicit_config_path() {
        let dir = std::env::temp_dir().join("termora-test-config-load");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("config.toml");
        std::fs::write(&path, "[window]\ncolumns = 111\nrows = 22\n").unwrap();
        let cfg = AppConfig::load(Some(path.to_string_lossy().as_ref())).unwrap();
        assert_eq!(cfg.window.columns, 111);
        assert_eq!(cfg.window.rows, 22);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}
