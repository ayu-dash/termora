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
    println!("  termora                       Start interactive terminal session (TTY) or run smoke test (non-TTY)");
    println!("  termora --gui                 Start GTK terminal window");
    println!("  termora -i, --interactive     Start interactive terminal session in current terminal (Unix)");
    println!("  termora --smoke               Run headless core smoke test");
    println!(
        "  termora --cmd <shell command> Run command via PTY/session and print visible output"
    );
    println!("  termora -e <cmd> [args...]    Run command (shell -lc) via PTY/session");
    println!("  termora --print-default-config Print default config as TOML");
    println!("  termora -V, --version         Show version");
    println!("  termora -h, --help            Show this help");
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
    let args: Vec<String> = env::args().skip(1).collect();
    let app_cfg = AppConfig::load_default_path().unwrap_or_default();

    match args.first().map(String::as_str) {
        Some("--help" | "-h") => {
            print_usage();
            return Ok(());
        }
        Some("--version" | "-V") => {
            println!("termora {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--print-default-config") => {
            print!("{}", app_cfg.to_toml_string()?);
            return Ok(());
        }
        Some("--smoke") => return run_smoke(&app_cfg),
        Some("--gui") => {
            #[cfg(feature = "gui")]
            {
                return termora::gui::run();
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
