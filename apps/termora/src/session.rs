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

    pub fn child_process_id(&self) -> Option<u32> {
        self.pty.process_id()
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

    /// Drain available PTY output and update terminal state.
    /// Always drains immediately available output; if `timeout` is non-zero, may wait for more.
    pub fn poll(&mut self, timeout: Duration) -> Result<()> {
        if self.state != SessionState::Running {
            // Still allow draining any buffered output after exit if needed in future.
            return Ok(());
        }

        // Drain all currently available output first.
        loop {
            match self.rx.try_recv() {
                Ok(PtyOutput::Data(data)) => {
                    self.engine.process_bytes(&data);
                }
                Ok(PtyOutput::Eof) => {
                    while let Ok(PtyOutput::Data(data)) = self.rx.try_recv() {
                        self.engine.process_bytes(&data);
                    }
                    self.check_exit()?;
                    break;
                }
                Ok(PtyOutput::ReadError(e)) => {
                    self.state = SessionState::Failed;
                    self.exit_status = Some(format!("pty read error: {e}"));
                    self.check_exit().ok();
                    return Ok(());
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.check_exit()?;
                    if self.state == SessionState::Running {
                        self.state = SessionState::Exited;
                    }
                    return Ok(());
                }
            }
        }

        if timeout.is_zero() {
            if self.state == SessionState::Running {
                self.check_exit()?;
            }
            return Ok(());
        }

        let deadline = Instant::now() + timeout;
        while self.state == SessionState::Running {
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
                    // Drain any burst that arrived.
                    while let Ok(PtyOutput::Data(more)) = self.rx.try_recv() {
                        self.engine.process_bytes(&more);
                    }
                }
                Ok(PtyOutput::Eof) => {
                    while let Ok(PtyOutput::Data(data)) = self.rx.try_recv() {
                        self.engine.process_bytes(&data);
                    }
                    self.check_exit()?;
                    break;
                }
                Ok(PtyOutput::ReadError(e)) => {
                    self.state = SessionState::Failed;
                    self.exit_status = Some(format!("pty read error: {e}"));
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.check_exit()?;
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

    /// Request termination of the child process (best-effort).
    pub fn terminate(&mut self) {
        let _ = self.pty.kill();
        // Reap if possible.
        if let Ok(Some(status)) = self.pty.try_wait() {
            self.exit_status = Some(format!("{status:?}"));
        }
        if self.state == SessionState::Running {
            self.state = SessionState::Exited;
            if self.exit_status.is_none() {
                self.exit_status = Some("terminated".to_string());
            }
        }
    }

    fn check_exit(&mut self) -> Result<()> {
        if let Some(status) = self.pty.try_wait()? {
            self.exit_status = Some(format!("{status:?}"));
            self.state = SessionState::Exited;
        }
        Ok(())
    }
}
