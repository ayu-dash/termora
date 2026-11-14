//! Interactive host-terminal mode (runs a PTY session attached to current stdin/stdout).
//!
//! This provides a basic usable terminal experience without a GUI window by forwarding
//! input/output between the host terminal and a spawned PTY. It is an incremental step;
//! full GUI rendering/integration is separate (ADR-001/005).

use crate::config::SessionConfig;
use crate::pty::PtyHandle;
use anyhow::{Context, Result};
use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nix::sys::termios::{self, LocalFlags, SetArg, Termios};
use std::io::Write;
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicBool, Ordering};

static SIGWINCH_RECEIVED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigwinch(_: libc::c_int) {
    SIGWINCH_RECEIVED.store(true, Ordering::Relaxed);
}

struct RawModeGuard {
    fd: i32,
    original: Termios,
}

impl RawModeGuard {
    fn enable(fd: i32) -> Result<Self> {
        let borrowed = unsafe { BorrowedFd::borrow_raw(fd) };
        let original = termios::tcgetattr(borrowed).context("tcgetattr failed")?;
        let mut raw = original.clone();
        termios::cfmakeraw(&mut raw);
        // Keep output processing reasonable for host terminal.
        raw.local_flags.insert(LocalFlags::ISIG);
        termios::tcsetattr(borrowed, SetArg::TCSANOW, &raw).context("tcsetattr(raw) failed")?;
        Ok(Self { fd, original })
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let borrowed = unsafe { BorrowedFd::borrow_raw(self.fd) };
        let _ = termios::tcsetattr(borrowed, SetArg::TCSANOW, &self.original);
    }
}

fn install_sigwinch_handler() -> Result<()> {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = handle_sigwinch as *const () as usize;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = 0;
        if libc::sigaction(libc::SIGWINCH, &sa, std::ptr::null_mut()) != 0 {
            anyhow::bail!("failed to install SIGWINCH handler");
        }
    }
    Ok(())
}

fn query_terminal_size() -> Option<(u16, u16)> {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) == 0
            && ws.ws_col > 0
            && ws.ws_row > 0
        {
            return Some((ws.ws_col, ws.ws_row));
        }
    }
    None
}

/// Run an interactive session attached to the current terminal.
/// Returns when the child process exits.
pub fn run_interactive(mut config: SessionConfig) -> Result<()> {
    if let Some((cols, rows)) = query_terminal_size() {
        config.cols = cols;
        config.rows = rows;
    }

    let (mut pty, rx) = PtyHandle::spawn(&config)?;
    let _raw = RawModeGuard::enable(libc::STDIN_FILENO)?;
    install_sigwinch_handler()?;

    // We need master fd for polling reads in this mode. portable-pty MasterPty implements AsRawFd on Unix.
    let master_fd = pty
        .master_as_raw_fd()
        .context("master fd unavailable for interactive mode")?;

    let stdin_fd = libc::STDIN_FILENO;
    let mut stdout = std::io::stdout();
    let mut stdin_buf = [0u8; 4096];

    loop {
        // Handle resize signal.
        if SIGWINCH_RECEIVED.swap(false, Ordering::Relaxed) {
            if let Some((cols, rows)) = query_terminal_size() {
                let _ = pty.resize(cols, rows);
            }
        }

        // Check child exit.
        if let Ok(Some(_status)) = pty.try_wait() {
            // Drain remaining output.
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    crate::pty::PtyOutput::Data(data) => {
                        let _ = stdout.write_all(&data);
                        let _ = stdout.flush();
                    }
                    crate::pty::PtyOutput::Eof | crate::pty::PtyOutput::ReadError(_) => break,
                }
            }
            break;
        }

        let stdin_bfd = unsafe { BorrowedFd::borrow_raw(stdin_fd) };
        let master_bfd = unsafe { BorrowedFd::borrow_raw(master_fd) };
        let mut fds = [
            PollFd::new(stdin_bfd, PollFlags::POLLIN),
            PollFd::new(master_bfd, PollFlags::POLLIN),
        ];

        let poll_res = poll(
            &mut fds,
            PollTimeout::try_from(100).unwrap_or(PollTimeout::ZERO),
        );
        match poll_res {
            Ok(0) => continue,
            Ok(_) => {}
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => return Err(anyhow::anyhow!("poll failed: {e}")),
        }

        // stdin -> pty
        if let Some(revents) = fds[0].revents() {
            if revents.contains(PollFlags::POLLIN) {
                let n = unsafe {
                    libc::read(
                        stdin_fd,
                        stdin_buf.as_mut_ptr() as *mut libc::c_void,
                        stdin_buf.len(),
                    )
                };
                if n > 0 {
                    let _ = pty.write(&stdin_buf[..n as usize]);
                } else if n == 0 {
                    // Host stdin closed; stop sending input but keep draining output.
                }
            }
        }

        // pty -> stdout (prefer channel-drained data already read by reader thread)
        let mut got_output = false;
        while let Ok(msg) = rx.try_recv() {
            got_output = true;
            match msg {
                crate::pty::PtyOutput::Data(data) => {
                    stdout.write_all(&data).ok();
                }
                crate::pty::PtyOutput::Eof | crate::pty::PtyOutput::ReadError(_) => {
                    stdout.flush().ok();
                    return Ok(());
                }
            }
        }
        if got_output {
            stdout.flush().ok();
        }

        // Also react to master poll readability by yielding; actual bytes come via reader thread/channel.
        let _ = fds[1].revents();
    }

    stdout.flush().ok();
    Ok(())
}
