use std::time::Duration;
use termora::config::SessionConfig;
use termora::session::{SessionState, TerminalSession};

#[test]
fn spawns_command_and_captures_output() {
    let config = SessionConfig {
        shell: "sh".to_string(),
        args: vec![
            "-lc".to_string(),
            "printf 'INT_READY\\n'; printf 'INT_OK\\n'".to_string(),
        ],
        ..SessionConfig::default()
    };

    let mut session = TerminalSession::spawn(config).expect("spawn should succeed");
    session
        .run_until_exit(Duration::from_secs(5))
        .expect("run should succeed");

    let text = session.engine.visible_text().join("\n");
    assert_eq!(session.state(), SessionState::Exited);
    assert!(text.contains("INT_OK"), "visible text: {text}");
}

#[test]
fn writes_input_to_interactive_shell_command() {
    let config = SessionConfig {
        shell: "sh".to_string(),
        args: vec![
            "-lc".to_string(),
            // Read a line from stdin and echo it back.
            "IFS= read line; printf 'GOT:%s\\n' \"$line\"".to_string(),
        ],
        ..SessionConfig::default()
    };

    let mut session = TerminalSession::spawn(config).expect("spawn should succeed");
    // Give shell a moment to start, then send input.
    session.poll(Duration::from_millis(100)).ok();
    session
        .write(b"hello-termora\n")
        .expect("write should succeed");
    session
        .run_until_exit(Duration::from_secs(5))
        .expect("run should succeed");

    let text = session.engine.visible_text().join("\n");
    assert_eq!(session.state(), SessionState::Exited);
    assert!(text.contains("GOT:hello-termora"), "visible text: {text}");
}

#[test]
fn resize_updates_session_and_engine() {
    let config = SessionConfig::default();
    let mut session = TerminalSession::spawn(SessionConfig {
        shell: "sh".to_string(),
        args: vec!["-lc".to_string(), "sleep 0.2".to_string()],
        ..config
    })
    .expect("spawn should succeed");

    session.resize(120, 40).expect("resize should succeed");
    assert_eq!(session.engine.size(), (120, 40));
    session
        .run_until_exit(Duration::from_secs(5))
        .expect("run should succeed");
}
