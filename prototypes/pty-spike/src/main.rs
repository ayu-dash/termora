use anyhow::{Context, Result};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn main() -> Result<()> {
    let pty_system = NativePtySystem::default();

    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .context("openpty failed")?;

    let mut cmd = CommandBuilder::new("sh");
    cmd.arg("-lc");
    cmd.arg("printf 'READY\\n'; echo SPIKE_OK; sleep 0.1");
    cmd.env("TERM", "xterm-256color");

    let mut child = pair.slave.spawn_command(cmd).context("spawn failed")?;
    drop(pair.slave);

    let mut reader = pair.master.try_clone_reader().context("clone reader failed")?;
    let mut writer = pair.master.take_writer().context("take writer failed")?;

    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let read_handle = thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Demonstrate resize API call (best-effort; output correctness not asserted here).
    pair.master
        .resize(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .context("resize failed")?;

    // Demonstrate write path (newline to prompt-like contexts; harmless here).
    let _ = writer.write_all(b"\n");
    let _ = writer.flush();

    let mut collected = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(chunk) => collected.extend_from_slice(&chunk),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(_status)) = child.try_wait() {
                    // Drain briefly after exit.
                    while let Ok(chunk) = rx.recv_timeout(Duration::from_millis(50)) {
                        collected.extend_from_slice(&chunk);
                    }
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    let status = child.wait().context("wait failed")?;
    let _ = read_handle.join();

    let text = String::from_utf8_lossy(&collected);
    println!("--- PTY OUTPUT START ---");
    print!("{}", text);
    println!("--- PTY OUTPUT END ---");
    println!("exit_status={status:?}");
    println!("contains_READY={}", text.contains("READY"));
    println!("contains_SPIKE_OK={}", text.contains("SPIKE_OK"));

    if !text.contains("SPIKE_OK") {
        anyhow::bail!("expected SPIKE_OK in PTY output");
    }
    Ok(())
}
