//! Terminal session: coordinates PTY I/O and terminal engine state.

use crate::config::SessionConfig;
use crate::pty::{PtyHandle, PtyOutput};
use crate::terminal::TerminalEngine;
use anyhow::Result;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Running,
    Exited,
    Failed,
}

pub struct TerminalSession {
    pub config: SessionConfig,
    pub engine: TerminalEngine,
    pty: PtyHandle,
    rx: mpsc::Receiver<PtyOutput>,
    state: SessionState,
    exit_status: Option<String>,
}

impl TerminalSession {
    pub fn spawn(config: SessionConfig) -> Result<Self> {
        let engine = TerminalEngine::with_scrollback(
            config.cols,
            config.rows,
            config.scrollback_lines.max(1),
        );
        let (pty, rx) = PtyHandle::spawn(&config)?;
        Ok(Self {
            config,
            engine,
            pty,
            rx,
            state: SessionState::Running,
            exit_status: None,
        })
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn exit_status(&self) -> Option<&str> {
        self.exit_status.as_deref()
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<()> {
        if self.state != SessionState::Running {
            return Ok(());
        }
        self.pty.write(bytes)
    }

    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.config.cols = cols;
        self.config.rows = rows;
        self.engine.resize(cols, rows);
        self.pty.resize(cols, rows)
    }

    /// Drain available PTY output and update terminal state. Non-blocking except short recv timeout.
    pub fn poll(&mut self, timeout: Duration) -> Result<()> {
        if self.state != SessionState::Running {
            return Ok(());
        }
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let remaining = deadline.saturating_duration_since(now);
            match self
                .rx
                .recv_timeout(remaining.min(Duration::from_millis(20)))
            {
                Ok(PtyOutput::Data(data)) => {
                    self.engine.process_bytes(&data);
                }
                Ok(PtyOutput::Eof) => {
                    // Drain any pending data quickly, then mark for exit check.
                    while let Ok(PtyOutput::Data(data)) = self.rx.try_recv() {
                        self.engine.process_bytes(&data);
                    }
                    self.check_exit()?;
                    if self.state == SessionState::Running {
                        // EOF seen but process state not yet observed; keep running until waitable.
                    }
                    break;
                }
                Ok(PtyOutput::ReadError(e)) => {
                    self.state = SessionState::Failed;
                    self.exit_status = Some(format!("pty read error: {e}"));
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // Periodically check process status.
                    self.check_exit()?;
                    if self.state != SessionState::Running {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.check_exit()?;
                    if self.state == SessionState::Running {
                        self.state = SessionState::Exited;
                    }
                    break;
                }
            }
        }
        // Final exit check.
        if self.state == SessionState::Running {
            self.check_exit()?;
        }
        Ok(())
    }

    /// Run until process exits or timeout elapses.
    pub fn run_until_exit(&mut self, timeout: Duration) -> Result<()> {
        let start = Instant::now();
        while self.state == SessionState::Running && start.elapsed() < timeout {
            self.poll(Duration::from_millis(50))?;
        }
        if self.state == SessionState::Running {
            self.check_exit()?;
        }
        Ok(())
    }

    fn check_exit(&mut self) -> Result<()> {
        if let Some(status) = self.pty.try_wait()? {
            self.exit_status = Some(format!("{status:?}"));
            self.state = SessionState::Exited;
        }
        Ok(())
    }
}
