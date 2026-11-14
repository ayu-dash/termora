//! Termora binary.
//!
//! Early Phase 1 foundation: headless terminal core smoke test (PTY + engine + session).
//! GUI/rendering integration is pending (see ADR-001/005 and environment dependencies).

use std::time::Duration;
use termora::config::SessionConfig;
use termora::session::{SessionState, TerminalSession};

fn main() -> anyhow::Result<()> {
    // Headless smoke mode: proves PTY + terminal engine integration without GUI.
    let config = SessionConfig {
        args: vec![
            "-lc".to_string(),
            "printf 'TERMORA_READY\\n'; echo TERMORA_CORE_OK".to_string(),
        ],
        ..SessionConfig::default()
    };

    let mut session = TerminalSession::spawn(config)?;
    session.run_until_exit(Duration::from_secs(5))?;

    let text = session.engine.visible_text().join("\n");
    println!("--- session visible text ---");
    println!("{text}");
    println!("--- end ---");
    println!("state={:?}", session.state());
    println!("exit_status={:?}", session.exit_status());
    println!("cursor={:?}", session.engine.cursor());

    let ok = text.contains("TERMORA_CORE_OK");
    println!("core_smoke_ok={ok}");
    if !ok || session.state() != SessionState::Exited {
        anyhow::bail!("headless core smoke test failed");
    }
    println!("Termora core foundation smoke: OK (GUI not started; see ADR-001).");
    Ok(())
}
