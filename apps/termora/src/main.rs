//! Termora binary.
//!
//! Terminal emulator core application.
//! - Interactive mode: runs a PTY-backed shell session in the current terminal (Unix).
//! - Headless/command modes: execute commands via PTY+engine for scripting/tests.
//! - Native GTK GUI window is not yet available in environments lacking verified GTK4 dev deps (ADR-001).

use std::env;
use std::io::IsTerminal;
use std::time::Duration;
use termora::config::{AppConfig, SessionConfig};
use termora::session::{SessionState, TerminalSession};

fn print_session(session: &TerminalSession) {
    let text = session.engine.visible_text().join("\n");
    println!("--- session visible text ---");
    println!("{text}");
    println!("--- end ---");
    println!("state={:?}", session.state());
    println!("exit_status={:?}", session.exit_status());
    println!("cursor={:?}", session.engine.cursor());
    if let Some(title) = session.engine.title() {
        println!("title={title:?}");
    }
}

fn print_usage() {
    println!("Termora {}", env!("CARGO_PKG_VERSION"));
    println!("Usage:");
    println!("  termora [--config <path>] [mode] [args...]");
    println!("Modes:");
    println!("  (default)                     Start interactive terminal session (TTY) or run smoke test (non-TTY)");
    println!("  --gui                         Start GTK terminal window");
    println!("  -i, --interactive             Start interactive terminal session in current terminal (Unix)");
    println!("  --smoke                       Run headless core smoke test");
    println!(
        "  --cmd <shell command>         Run command via PTY/session and print visible output"
    );
    println!("  -e <cmd> [args...]            Run command (shell -lc) via PTY/session");
    println!("  --print-default-config        Print loaded/default config as TOML");
    println!("  -V, --version                 Show version");
    println!("  -h, --help                    Show this help");
    println!("Options:");
    println!("  --config <path>               Load config from path (supports ~). If omitted, use default config path or built-in defaults.");
}

fn parse_config_path_and_args(raw: Vec<String>) -> anyhow::Result<(Option<String>, Vec<String>)> {
    let mut config_path: Option<String> = None;
    let mut rest: Vec<String> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let arg = &raw[i];
        if arg == "--config" {
            let value = raw
                .get(i + 1)
                .ok_or_else(|| anyhow::anyhow!("--config requires a path"))?;
            if value.starts_with('-') {
                anyhow::bail!("--config requires a path");
            }
            if config_path.is_some() {
                anyhow::bail!("--config specified more than once");
            }
            config_path = Some(value.clone());
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            if value.is_empty() {
                anyhow::bail!("--config requires a path");
            }
            if config_path.is_some() {
                anyhow::bail!("--config specified more than once");
            }
            config_path = Some(value.to_string());
            i += 1;
            continue;
        }
        rest.push(arg.clone());
        i += 1;
    }
    Ok((config_path, rest))
}

fn run_smoke(app_cfg: &AppConfig) -> anyhow::Result<()> {
    let config = SessionConfig {
        args: vec![
            "-lc".to_string(),
            "printf 'TERMORA_READY\\n'; echo TERMORA_CORE_OK".to_string(),
        ],
        ..SessionConfig::from_app_config(app_cfg)
    };
    let mut session = TerminalSession::spawn(config)?;
    session.run_until_exit(Duration::from_secs(5))?;
    print_session(&session);
    let text = session.engine.visible_text().join("\n");
    let ok = text.contains("TERMORA_CORE_OK") && session.state() == SessionState::Exited;
    println!("core_smoke_ok={ok}");
    if !ok {
        anyhow::bail!("headless core smoke test failed");
    }
    println!("Termora core smoke: OK");
    Ok(())
}

fn run_command(app_cfg: &AppConfig, command: String) -> anyhow::Result<()> {
    let config = SessionConfig {
        args: vec!["-lc".to_string(), command],
        ..SessionConfig::from_app_config(app_cfg)
    };
    let mut session = TerminalSession::spawn(config)?;
    session.run_until_exit(Duration::from_secs(30))?;
    print_session(&session);
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let (config_path, args) = parse_config_path_and_args(raw_args)?;

    // For help/version, config is not required (but if provided, we don't need to fail early).
    match args.first().map(String::as_str) {
        Some("--help" | "-h") => {
            print_usage();
            return Ok(());
        }
        Some("--version" | "-V") => {
            println!("termora {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }

    let app_cfg = AppConfig::load(config_path.as_deref())?;

    match args.first().map(String::as_str) {
        Some("--print-default-config") => {
            print!("{}", app_cfg.to_toml_string()?);
            return Ok(());
        }
        Some("--smoke") => return run_smoke(&app_cfg),
        Some("--gui") => {
            #[cfg(feature = "gui")]
            {
                return termora::gui::run(app_cfg);
            }
            #[cfg(not(feature = "gui"))]
            {
                anyhow::bail!("GUI support not compiled in (enable feature 'gui')");
            }
        }
        Some("--interactive" | "-i") => {
            #[cfg(unix)]
            {
                let config = SessionConfig::from_app_config(&app_cfg);
                return termora::interactive::run_interactive(config);
            }
            #[cfg(not(unix))]
            {
                anyhow::bail!("--interactive is only supported on Unix");
            }
        }
        Some("--cmd") => {
            let command = args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
            if command.is_empty() {
                anyhow::bail!("--cmd requires a shell command");
            }
            return run_command(&app_cfg, command);
        }
        Some("-e" | "--execute") => {
            let command = args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
            if command.is_empty() {
                anyhow::bail!("-e/--execute requires a command");
            }
            return run_command(&app_cfg, command);
        }
        Some(_) => {
            let command = args.join(" ");
            return run_command(&app_cfg, command);
        }
        None => {}
    }

    // Default behavior: interactive in a terminal, smoke in non-interactive contexts.
    let stdin_tty = std::io::stdin().is_terminal();
    let stdout_tty = std::io::stdout().is_terminal();
    if stdin_tty && stdout_tty {
        #[cfg(unix)]
        {
            let config = SessionConfig::from_app_config(&app_cfg);
            return termora::interactive::run_interactive(config);
        }
    }
    run_smoke(&app_cfg)
}
