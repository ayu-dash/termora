//! Configuration model (minimal, evolving).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub terminal: TerminalConfig,
    pub font: FontConfig,
    pub window: WindowConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalConfig {
    pub shell: Option<String>,
    pub args: Vec<String>,
    pub scrollback_lines: usize,
    pub term: String,
    pub colorterm: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub columns: u16,
    pub rows: u16,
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

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "monospace".to_string(),
            size: 12.0,
        }
    }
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
            .with_context(|| format!("failed to parse TOML config: {}", path.display()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load_default_path() -> Result<Self> {
        if let Some(path) = Self::default_config_path() {
            if path.exists() {
                return Self::load_from_path(&path);
            }
        }
        let cfg = Self::default();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("termora").join("config.toml"))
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

/// Runtime session configuration used to spawn a PTY/session.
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
        Self::from_app_config(&AppConfig::default())
    }
}

impl SessionConfig {
    pub fn from_app_config(cfg: &AppConfig) -> Self {
        let shell = cfg
            .terminal
            .shell
            .clone()
            .or_else(|| std::env::var("SHELL").ok())
            .unwrap_or_else(|| "/bin/sh".to_string());
        Self {
            shell,
            args: cfg.terminal.args.clone(),
            cols: cfg.window.columns,
            rows: cfg.window.rows,
            term: cfg.terminal.term.clone(),
            colorterm: cfg.terminal.colorterm.clone(),
            scrollback_lines: cfg.terminal.scrollback_lines,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AppConfig, SessionConfig};

    #[test]
    fn default_app_config_is_valid() {
        let cfg = AppConfig::default();
        cfg.validate().expect("default config should be valid");
        assert!(cfg.window.columns > 0);
        assert!(cfg.window.rows > 0);
    }

    #[test]
    fn parses_minimal_toml() {
        let toml = r#"
            [window]
            columns = 120
            rows = 40

            [terminal]
            term = "xterm-256color"
        "#;
        let cfg: AppConfig = toml::from_str(toml).expect("parse should succeed");
        cfg.validate().expect("config should be valid");
        assert_eq!(cfg.window.columns, 120);
        assert_eq!(cfg.window.rows, 40);
    }

    #[test]
    fn session_config_from_defaults_has_shell_and_size() {
        let cfg = SessionConfig::default();
        assert!(!cfg.shell.is_empty());
        assert!(cfg.cols > 0);
        assert!(cfg.rows > 0);
        assert_eq!(cfg.term, "xterm-256color");
    }
}
