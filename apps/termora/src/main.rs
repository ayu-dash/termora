//! Termora binary.
//!
//! Early Phase 1 foundation: headless terminal core (PTY + engine + session).
//! GUI/rendering integration is pending (see ADR-001/005 and environment dependencies).

use std::env;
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
}

fn print_usage() {
    println!("Termora (early foundation)");
    println!("Usage:");
    println!("  termora                       Run headless core smoke test");
    println!("  termora --smoke               Run headless core smoke test");
    println!("  termora --interactive|-i      Run interactive shell in current terminal (Unix)");
    println!(
        "  termora --cmd <shell command> Run command via PTY/session and print visible output"
    );
    println!("  termora --print-default-config Print default config as TOML");
    println!("  termora --version             Show version");
    println!("  termora --help                Show this help");
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.first().map(String::as_str) == Some("--help")
        || args.first().map(String::as_str) == Some("-h")
    {
        print_usage();
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--version")
        || args.first().map(String::as_str) == Some("-V")
    {
        println!("termora {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--print-default-config") {
        let cfg = AppConfig::default();
        print!("{}", cfg.to_toml_string()?);
        return Ok(());
    }

    let app_cfg = AppConfig::load_default_path().unwrap_or_default();

    if args.first().map(String::as_str) == Some("--interactive")
        || args.first().map(String::as_str) == Some("-i")
    {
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

    let config = if args.is_empty() || args == ["--smoke"] {
        SessionConfig {
            args: vec![
                "-lc".to_string(),
                "printf 'TERMORA_READY\\n'; echo TERMORA_CORE_OK".to_string(),
            ],
            ..SessionConfig::from_app_config(&app_cfg)
        }
    } else {
        let command = if args.first().map(String::as_str) == Some("--cmd") {
            args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ")
        } else {
            args.join(" ")
        };
        SessionConfig {
            args: vec!["-lc".to_string(), command],
            ..SessionConfig::from_app_config(&app_cfg)
        }
    };

    let mut session = TerminalSession::spawn(config)?;
    session.run_until_exit(Duration::from_secs(30))?;
    print_session(&session);

    if args.is_empty() || args == ["--smoke"] {
        let text = session.engine.visible_text().join("\n");
        let ok = text.contains("TERMORA_CORE_OK") && session.state() == SessionState::Exited;
        println!("core_smoke_ok={ok}");
        if !ok {
            anyhow::bail!("headless core smoke test failed");
        }
        println!("Termora core foundation smoke: OK (GUI not started; see ADR-001).");
    }

    Ok(())
}
