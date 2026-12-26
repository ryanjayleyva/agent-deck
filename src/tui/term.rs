//! The terminal: raw-ish input while a screen is open, restored after.

use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::os::fd::AsFd;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGWINCH};
use signal_hook::iterator::Signals;

use super::keys::ByteSource;

/// How long the program gets to notice a signal and exit by itself. After that the
/// signal thread restores the terminal and exits, so a program stuck in a slow
/// call (a hung clipboard tool) can still be stopped.
const SIGNAL_GRACE: Duration = Duration::from_millis(500);

/// Holds the terminal in cbreak mode until it is restored or dropped.
pub struct Terminal {
    /// Standard input without a buffer. `io::stdin()` reads ahead, and the bytes it
    /// took are lost at `exec`; what stays in the terminal reaches the agent.
    input: File,
    /// One byte handed back by [`ByteSource::push_back`], served before the terminal.
    pending: Option<u8>,
    /// Whether stdin is a terminal that was changed.
    tty: bool,
    /// The `stty -g` string to restore, `None` when nothing was changed or it was
    /// restored already. The signal thread restores it too.
    saved: Arc<Mutex<Option<String>>>,
    /// Set when HUP, INT or TERM arrives while the terminal is held.
    signaled: Arc<AtomicBool>,
    /// Set when the window is resized, cleared by [`ByteSource::resized`].
    winch: Arc<AtomicBool>,
    /// Rows and columns, read once at the start and again after each resize.
    size: (usize, usize),
}

/// Run stty on the terminal that stdin is attached to.
fn stty(args: &[&str]) -> io::Result<String> {
    let out = Command::new("/bin/stty")
        .args(args)
        .stdin(Stdio::inherit())
        .stderr(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other("stty failed"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Ask the terminal for its rows and columns, 24 and 80 when that fails.
fn read_size() -> (usize, usize) {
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

fn write_out(s: &str) {
    let mut out = io::stdout();
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

/// Put the terminal back as saved, once, and show the cursor.
fn restore_saved(saved: &Mutex<Option<String>>) {
    let Ok(mut saved) = saved.lock() else { return };
    if let Some(modes) = saved.take() {
        let _ = stty(&[&modes]);
        write_out("\x1b[?25h");
    }
}

impl Terminal {
    /// Turn off echo and line buffering and hide the cursor. When stdin is not a
    /// terminal nothing is changed and reads block until the input ends. On a
    /// terminal, HUP, INT and TERM no longer stop the program: reads give the end
    /// of the input and [`Terminal::signaled`] is true, so the program can restore
    /// the terminal and exit like the shell launcher's traps did. If it does not
    /// exit within half a second, the terminal is restored and the process exits
    /// with 1 anyway.
    pub fn enter() -> io::Result<Terminal> {
        let input = File::from(io::stdin().as_fd().try_clone_to_owned()?);
        let signaled = Arc::new(AtomicBool::new(false));
        let winch = Arc::new(AtomicBool::new(false));
        let saved = Arc::new(Mutex::new(None));
        if !io::stdin().is_terminal() {
            return Ok(Terminal {
                input,
                pending: None,
                tty: false,
                saved,
                signaled,
                winch,
                size: (24, 80),
            });
        }
        signal_hook::flag::register(SIGWINCH, Arc::clone(&winch))?;
        let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])?;
        let (flag, modes) = (Arc::clone(&signaled), Arc::clone(&saved));
        std::thread::spawn(move || {
            if signals.forever().next().is_some() {
                flag.store(true, Ordering::Relaxed);
                std::thread::sleep(SIGNAL_GRACE);
                restore_saved(&modes);
                std::process::exit(1);
            }
        });
        let before = stty(&["-g"]).map_err(|e| {
            io::Error::new(
                e.kind(),
                format!("agent-deck: cannot set up the terminal with stty: {e}"),
            )
        })?;
        // `min 0 time 1` is the escape timeout: a read gives up after 100 ms.
        let set = stty(&["-icanon", "-echo", "-isig", "min", "0", "time", "1"]);
        if let Err(e) = set {
            let _ = stty(&[&before]);
            return Err(e);
        }
        if let Ok(mut slot) = saved.lock() {
            *slot = Some(before);
        }
        write_out("\x1b[?25l");
        Ok(Terminal {
            input,
            pending: None,
            tty: true,
            saved,
            signaled,
            winch,
            size: read_size(),
        })
    }

    /// Whether HUP, INT or TERM arrived. The program should then exit with 1.
    pub fn signaled(&self) -> bool {
        self.signaled.load(Ordering::Relaxed)
    }

    /// Rows and columns, 24 and 80 when they cannot be read.
    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// Show `prompt` and read one line in cooked mode (echo, editing, ctrl+d), then go
    /// back to the keys mode. At most `max + 1` bytes are kept, the rest of the line is
    /// dropped. `None` is the end of the input (ctrl+d on an empty line) or a signal.
    /// The terminal is back in keys mode on every path, errors included.
    pub(crate) fn read_line(&mut self, prompt: &str, max: usize) -> io::Result<Option<String>> {
        let original = self.saved.lock().ok().and_then(|s| s.clone());
        if let Some(modes) = &original {
            stty(&[modes])?;
        }
        write_out(&format!("\x1b[?25h{prompt}"));
        let line = self.read_cooked_line(max);
        if original.is_some() {
            let raw = stty(&["-icanon", "-echo", "-isig", "min", "0", "time", "1"]);
            write_out("\x1b[?25l");
            raw?;
        }
        line
    }

    fn read_cooked_line(&mut self, max: usize) -> io::Result<Option<String>> {
        let (mut line, mut buf) = (Vec::new(), [0u8; 1]);
        loop {
            match self.input.read(&mut buf) {
                Ok(1) if buf[0] == b'\n' => break,
                Ok(1) => {
                    if line.len() <= max {
                        line.push(buf[0]);
                    }
                }
                Ok(_) => {
                    if line.is_empty() {
                        return Ok(None);
                    }
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    if self.signaled() {
                        return Ok(None);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        // A hangup in the middle of a line leaves half a line, and nobody asked to run it.
        if self.signaled() {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    }

    /// Put the terminal back as it was and show the cursor. Safe to call twice.
    /// Call it before `exec`, because `Drop` does not run then.
    pub fn restore(&mut self) {
        restore_saved(&self.saved);
    }
}

impl ByteSource for Terminal {
    fn read_byte(&mut self, timeout: bool) -> io::Result<Option<u8>> {
        if let Some(byte) = self.pending.take() {
            return Ok(Some(byte));
        }
        let mut buf = [0u8; 1];
        loop {
            // A resize ends a wait for a key at once; `resized` then says why.
            if self.signaled() || (!timeout && self.winch.load(Ordering::Relaxed)) {
                return Ok(None);
            }
            let started = Instant::now();
            match self.input.read(&mut buf) {
                Ok(1) => return Ok(Some(buf[0])),
                Ok(_) if self.tty => {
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

    fn push_back(&mut self, byte: u8) {
        self.pending = Some(byte);
    }

    fn resized(&mut self) -> bool {
        let changed = self.winch.swap(false, Ordering::Relaxed);
        if changed {
            self.size = read_size();
        }
        changed
    }
}

/// Write one frame, or any text meant for the screen, to standard output and flush it.
pub(crate) fn draw(text: &str) -> io::Result<()> {
    write_and_flush(&mut io::stdout().lock(), text)
}

/// Write `text` to `out`, then flush, so it is on the screen before the next key wait.
fn write_and_flush(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.flush()
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records the bytes and whether the last write was flushed.
    #[derive(Default)]
    struct Spy {
        bytes: Vec<u8>,
        flushed: bool,
    }

    impl Write for Spy {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.flushed = false;
            self.bytes.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.flushed = true;
            Ok(())
        }
    }

    #[test]
    fn a_frame_is_written_whole_and_flushed() {
        let mut spy = Spy::default();
        write_and_flush(&mut spy, "frame\n").unwrap();
        assert_eq!(spy.bytes, b"frame\n");
        assert!(spy.flushed);
    }
}
