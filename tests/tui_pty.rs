//! Smoke tests of the terminal layer in a real pty.

use std::io::{Read, Write};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

struct Run {
    out: Arc<Mutex<Vec<u8>>>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    master: Box<dyn portable_pty::MasterPty + Send>,
}

fn start() -> Run {
    // The test runs from a build dir that may differ, so look up the tree.
    let exe = std::env::current_exe().unwrap();
    let path = exe
        .ancestors()
        .map(|d| d.join("examples/tui_smoke"))
        .find(|p| p.is_file())
        .expect("build the example first: cargo build --examples");
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 40,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut cmd = CommandBuilder::new(path);
    cmd.env("PATH", "/usr/bin:/bin");
    let child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().unwrap();
    let out = Arc::new(Mutex::new(Vec::new()));
    let sink = out.clone();
    thread::spawn(move || {
        let mut buf = [0u8; 1024];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock().unwrap().extend_from_slice(&buf[..n]);
        }
    });
    let writer = pair.master.take_writer().unwrap();
    let mut killer = child.clone_killer();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(30));
        let _ = killer.kill();
    });
    let run = Run {
        out,
        writer,
        child,
        master: pair.master,
    };
    run.wait_for("size 40x100");
    run
}

impl Run {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, needle: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        while !self.text().contains(needle) {
            assert!(
                Instant::now() < end,
                "never saw {needle:?} in {:?}",
                self.text()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Whether the pty has the modes of a fresh pty.
    fn modes_are_default(&self) -> bool {
        let size = PtySize {
            rows: 40,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        };
        let fresh = native_pty_system()
            .openpty(size)
            .unwrap()
            .master
            .get_termios();
        fresh.is_some() && fresh == self.master.get_termios()
    }

    fn send(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).unwrap();
        self.writer.flush().unwrap();
    }

    /// Wait for the exit, then check the cursor is shown and the modes are back.
    fn finish(mut self, code: u32) {
        let status = self.child.wait().unwrap();
        assert_eq!(status.exit_code(), code, "output {:?}", self.text());
        // The reader thread may still be copying the last bytes.
        for _ in 0..50 {
            if self.text().ends_with("\x1b[?25h") {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            self.text().ends_with("\x1b[?25h"),
            "output {:?}",
            self.text()
        );
        assert!(self.text().contains("\x1b[?25l"));
        assert!(self.modes_are_default());
    }
}

#[test]
fn q_exits_zero() {
    let mut run = start();
    assert!(
        !run.modes_are_default(),
        "should be in cbreak mode while running"
    );
    run.send(b"q");
    run.finish(0);
}

#[test]
fn ctrl_c_exits_one() {
    let mut run = start();
    run.send(&[3]);
    run.finish(1);
}

#[test]
fn keys_are_named() {
    let mut run = start();
    run.send(b"\x1b[A");
    run.wait_for("key up");
    run.send(b"\x1b[B");
    run.wait_for("key down");
    run.send(b"\x1b");
    run.wait_for("key escape");
    run.send(b"x");
    run.wait_for("key char x");
    run.send(b"q");
    run.finish(0);
}

#[test]
fn a_resize_is_reported_once_per_change() {
    let mut run = start();
    for (rows, cols) in [(20, 60), (30, 90)] {
        run.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        run.wait_for(&format!("size {rows}x{cols}"));
    }
    run.send(b"q");
    run.finish(0);
}

/// Send `signal` to the program and expect it to restore the terminal and exit 1.
fn signal_exits_one(signal: &str) {
    let run = start();
    let pid = run.child.process_id().unwrap();
    let status = Command::new("kill")
        .args([format!("-{signal}"), pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    run.finish(1);
}

#[test]
fn term_restores_the_terminal() {
    signal_exits_one("TERM");
}

#[test]
fn hup_restores_the_terminal() {
    signal_exits_one("HUP");
}

#[test]
fn int_restores_the_terminal() {
    signal_exits_one("INT");
}
