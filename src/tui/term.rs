//! The terminal: raw-ish input while a screen is open, restored after.

use std::io::{self, IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use super::keys::ByteSource;

/// Holds the terminal in cbreak mode until it is restored or dropped.
pub struct Terminal {
    /// The `stty -g` string to restore, `None` when nothing was changed.
    saved: Option<String>,
    /// Set when HUP, INT or TERM arrives while the terminal is held.
    signaled: Arc<AtomicBool>,
}

/// Run stty on the terminal that stdin is attached to.
fn stty(args: &[&str]) -> io::Result<String> {
    let out = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .stderr(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("stty failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn write_out(s: &str) {
    let mut out = io::stdout();
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

impl Terminal {
    /// Turn off echo and line buffering and hide the cursor. When stdin is not a
    /// terminal nothing is changed and reads block until the input ends. On a
    /// terminal, HUP, INT and TERM no longer stop the program: reads give the end
    /// of the input and [`Terminal::signaled`] is true, so the program can restore
    /// the terminal and exit like the shell launcher's traps did.
    pub fn enter() -> io::Result<Terminal> {
        let signaled = Arc::new(AtomicBool::new(false));
        if !io::stdin().is_terminal() {
            return Ok(Terminal {
                saved: None,
                signaled,
            });
        }
        for signal in [SIGHUP, SIGINT, SIGTERM] {
            signal_hook::flag::register(signal, Arc::clone(&signaled))?;
        }
        let saved = stty(&["-g"])?;
        // `min 0 time 1` is the escape timeout: a read gives up after 100 ms.
        let set = stty(&["-icanon", "-echo", "-isig", "min", "0", "time", "1"]);
        if let Err(e) = set {
            let _ = stty(&[&saved]);
            return Err(e);
        }
        write_out("\x1b[?25l");
        Ok(Terminal {
            saved: Some(saved),
            signaled,
        })
    }

    /// Whether HUP, INT or TERM arrived. The program should then exit with 1.
    pub fn signaled(&self) -> bool {
        self.signaled.load(Ordering::Relaxed)
    }

    /// Rows and columns, 24 and 80 when they cannot be read.
    pub fn size(&self) -> (usize, usize) {
        let parsed = stty(&["size"]).ok().and_then(|s| {
            let mut it = s.split_whitespace();
            let rows = it.next()?.parse::<usize>().ok()?;
            let cols = it.next()?.parse::<usize>().ok()?;
            Some((rows, cols))
        });
        match parsed {
            Some((r, c)) if r > 0 && c > 0 => (r, c),
            _ => (24, 80),
        }
    }

    /// Put the terminal back as it was and show the cursor. Safe to call twice.
    /// Call it before `exec`, because `Drop` does not run then.
    pub fn restore(&mut self) {
        if let Some(saved) = self.saved.take() {
            let _ = stty(&[&saved]);
            write_out("\x1b[?25h");
        }
    }
}

impl ByteSource for Terminal {
    fn read_byte(&mut self, timeout: bool) -> io::Result<Option<u8>> {
        let mut buf = [0u8; 1];
        loop {
            if self.signaled() {
                return Ok(None);
            }
            let started = Instant::now();
            match io::stdin().read(&mut buf) {
                Ok(1) => return Ok(Some(buf[0])),
                Ok(_) if self.saved.is_some() => {
                    // A real timeout takes the full tenth of a second. A read that
                    // returns at once is a hangup, so the input has ended.
                    if timeout || started.elapsed() < Duration::from_millis(50) {
                        return Ok(None);
                    }
                }
                Ok(_) => return Ok(None),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.restore();
    }
}
