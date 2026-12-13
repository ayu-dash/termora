//! PTY backend wrapper (portable-pty-backed, minimal).

use crate::config::SessionConfig;
use anyhow::{Context, Result};
use portable_pty::{Child, CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

pub enum PtyOutput {
    Data(Vec<u8>),
    ReadError(String),
    Eof,
}

pub struct PtyHandle {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Arc<Mutex<Box<dyn Child + Send>>>,
}

impl PtyHandle {
    pub fn spawn(config: &SessionConfig) -> Result<(Self, mpsc::Receiver<PtyOutput>)> {
        let pty_system = NativePtySystem::default();
        let pair = pty_system
            .openpty(PtySize {
                rows: config.rows,
                cols: config.cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("failed to open PTY")?;

        let mut cmd = CommandBuilder::new(&config.shell);
        for arg in &config.args {
            cmd.arg(arg);
        }
        cmd.env("TERM", &config.term);
        if let Some(ct) = &config.colorterm {
            cmd.env("COLORTERM", ct);
        }
        // Hint that Termora supports Kitty graphics protocol (for apps like tfm/chafa)
        cmd.env("TERM_PROGRAM", "termora");
        cmd.env("TERMORA", "1");
        // Optional: some tools check KITTY_WINDOW_ID; setting a dummy value can help
        cmd.env("KITTY_WINDOW_ID", "1");
        if let Ok(cwd) = std::env::current_dir() {
            cmd.cwd(cwd);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .context("failed to spawn shell")?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .context("failed to clone PTY reader")?;
        let writer = pair
            .master
            .take_writer()
            .context("failed to take PTY writer")?;

        let (tx, rx) = mpsc::channel::<PtyOutput>();
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => {
                        let _ = tx.send(PtyOutput::Eof);
                        break;
                    }
                    Ok(n) => {
                        if tx.send(PtyOutput::Data(buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(PtyOutput::ReadError(e.to_string()));
                        break;
                    }
                }
            }
        });

        let handle = PtyHandle {
            master: pair.master,
            writer,
            child: Arc::new(Mutex::new(child)),
        };
        Ok((handle, rx))
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.writer.write_all(bytes).context("PTY write failed")?;
        self.writer.flush().context("PTY flush failed")?;
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("PTY resize failed")
    }

    pub fn try_wait(&self) -> Result<Option<portable_pty::ExitStatus>> {
        let mut child = self
            .child
            .lock()
            .map_err(|_| anyhow::anyhow!("child lock poisoned"))?;
        child.try_wait().context("try_wait failed")
    }

    pub fn wait(&self) -> Result<portable_pty::ExitStatus> {
        let mut child = self
            .child
            .lock()
            .map_err(|_| anyhow::anyhow!("child lock poisoned"))?;
        child.wait().context("wait failed")
    }

    pub fn kill(&self) -> Result<()> {
        let mut child = self
            .child
            .lock()
            .map_err(|_| anyhow::anyhow!("child lock poisoned"))?;
        child.kill().context("failed to kill child process")
    }

    pub fn process_id(&self) -> Option<u32> {
        self.child.lock().ok().and_then(|c| c.process_id())
    }

    /// Raw fd of the PTY master (Unix), if available. Used for poll-based interactive mode.
    #[cfg(unix)]
    pub fn master_as_raw_fd(&self) -> Option<std::os::fd::RawFd> {
        self.master.as_raw_fd()
    }

    #[cfg(not(unix))]
    pub fn master_as_raw_fd(&self) -> Option<i32> {
        None
    }
}
