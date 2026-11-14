//! Terminal session configuration (minimal, Phase 1 foundation).

#[derive(Debug, Clone)]
pub struct SessionConfig {
    pub shell: String,
    pub args: Vec<String>,
    pub cols: u16,
    pub rows: u16,
    pub term: String,
    pub colorterm: Option<String>,
}

impl Default for SessionConfig {
    fn default() -> Self {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        Self {
            shell,
            args: Vec::new(),
            cols: 80,
            rows: 24,
            term: "xterm-256color".to_string(),
            colorterm: Some("truecolor".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SessionConfig;

    #[test]
    fn default_has_reasonable_terminal_size() {
        let cfg = SessionConfig::default();
        assert!(cfg.cols > 0);
        assert!(cfg.rows > 0);
        assert!(!cfg.shell.is_empty());
        assert_eq!(cfg.term, "xterm-256color");
    }
}
