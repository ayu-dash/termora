//! Termora binary.
//!
//! Early Phase 1 foundation: headless terminal core (PTY + engine + session).
//! GUI/rendering integration is pending (see ADR-001/005 and environment dependencies).

use std::env;
use std::time::Duration;
use termora::config::SessionConfig;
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

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();

    let config = if args.is_empty() || args == ["--smoke"] {
        SessionConfig {
            args: vec![
                "-lc".to_string(),
                "printf 'TERMORA_READY\\n'; echo TERMORA_CORE_OK".to_string(),
            ],
            ..SessionConfig::default()
        }
    } else {
        let command = if args.first().map(String::as_str) == Some("--cmd") {
            args.iter().skip(1).cloned().collect::<Vec<_>>().join(" ")
        } else {
            args.join(" ")
        };
        SessionConfig {
            args: vec!["-lc".to_string(), command],
            ..SessionConfig::default()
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
