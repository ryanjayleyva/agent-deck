//! The `agent-deck sessions` browser in a real pty, with a fixture HOME and a stub clipboard.

use std::io::{Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

const EXE: &str = env!("CARGO_BIN_EXE_agent-deck");
const SHOW_CURSOR: &str = "\x1b[?25h";

/// A fixture HOME and a PATH that holds only a stub clipboard tool, stty and sqlite3.
struct Fixture {
    dir: tempfile::TempDir,
    has_sqlite: bool,
}

impl Fixture {
    fn new() -> Self {
        Self::with_clipboard("/bin/cat >\"$HOME/clipboard\"")
    }

    /// A fixture whose `pbcopy` stub runs `script`. The default one keeps what it was
    /// given, so a test can see what was copied.
    fn with_clipboard(script: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let stub = bin.join("pbcopy");
        std::fs::write(&stub, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let sqlite = [
            "/usr/bin/sqlite3",
            "/opt/homebrew/bin/sqlite3",
            "/bin/sqlite3",
        ]
        .into_iter()
        .find(|p| Path::new(p).is_file());
        if let Some(sqlite) = sqlite {
            symlink(sqlite, bin.join("sqlite3")).unwrap();
        }
        std::fs::create_dir_all(dir.path().join("home")).unwrap();
        Self {
            dir,
            has_sqlite: sqlite.is_some(),
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    /// A Claude session written 3.5 hours ago; returns the transcript path.
    fn claude_session(&self) -> PathBuf {
        let dir = self.home().join(".claude/projects/-fixture-proj");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("c1.jsonl");
        let lines = [
            r#"{"type":"ai-title","aiTitle":"Fixture claude title"}"#,
            r#"{"type":"user","cwd":"/fixture/proj","origin":{"kind":"human"},"message":{"content":"what is the plan"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"the plan is to test"}]}}"#,
        ];
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        let aged = SystemTime::now() - Duration::from_secs(3 * 3600 + 1800);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(aged)
            .unwrap();
        // The prompt holds the real path, and the temp dir sits behind a symlink.
        file.canonicalize().unwrap()
    }

    /// An OpenCode database with one session `ses_1`; returns its path.
    fn opencode_db(&self) -> PathBuf {
        let db = self.home().join("opencode.db");
        let sql = "create table session_v2 (id text, parent_id text, directory text, title text, time_updated integer);
            create table session_message (id text, session_id text, type text, data text, seq integer);
            create table session_part (message_id text, type text, data text, ordinal integer);
            insert into session_v2 values ('ses_1', null, '/x/oc', 'Fixture opencode title', 1700000000000);
            insert into session_message values ('m1', 'ses_1', 'user', '{\"text\":\"hello opencode\"}', 1);";
        let status = Command::new("sqlite3").arg(&db).arg(sql).status().unwrap();
        assert!(status.success());
        db
    }

    fn command(&self) -> CommandBuilder {
        let mut cmd = CommandBuilder::new(EXE);
        cmd.arg("sessions");
        cmd.env_clear();
        cmd.env("HOME", self.home());
        cmd.env("PATH", self.path());
        cmd.env("OPENCODE_DB", self.home().join("opencode.db"));
        cmd.env("XDG_CACHE_HOME", self.home().join("cache"));
        cmd.cwd(self.home());
        cmd
    }
}

struct Run {
    out: Arc<Mutex<Vec<u8>>>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    _master: Box<dyn portable_pty::MasterPty + Send>,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Run {
    /// Start `agent-deck sessions` in a 100x30 pty.
    fn start(fixture: &Fixture) -> Self {
        let size = PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        };
        let pair = native_pty_system().openpty(size).unwrap();
        let child = pair.slave.spawn_command(fixture.command()).unwrap();
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let out = Arc::new(Mutex::new(Vec::new()));
        let sink = out.clone();
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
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
        Self {
            out,
            writer,
            child,
            _master: pair.master,
        }
    }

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

    fn send(&mut self, bytes: &[u8]) {
        self.writer.write_all(bytes).unwrap();
        self.writer.flush().unwrap();
    }

    /// Wait for the exit and check the code.
    fn exit_code(&mut self) -> u32 {
        self.child.wait().unwrap().exit_code()
    }

    /// Wait for the exit, then check the code and that the cursor is shown last.
    fn finish(&mut self, code: u32) {
        assert_eq!(self.exit_code(), code, "output {:?}", self.text());
        // The reader thread may still be copying the last bytes.
        for _ in 0..50 {
            if self.text().ends_with(SHOW_CURSOR) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(
            self.text().ends_with(SHOW_CURSOR),
            "output {:?}",
            self.text()
        );
    }
}

/// The text of the first OSC 52 sequence in `text`, decoded.
fn osc52_text(text: &str) -> String {
    let start = text.find("\x1b]52;c;").expect("no OSC 52 sequence") + "\x1b]52;c;".len();
    let len = text[start..].find('\x07').expect("OSC 52 never ends");
    String::from_utf8(STANDARD.decode(&text[start..start + len]).unwrap()).unwrap()
}

#[test]
fn no_sessions_prints_a_notice_and_exits_one() {
    let fixture = Fixture::new();
    let mut run = Run::start(&fixture);
    run.wait_for("No sessions found");
    run.send(b"q");
    assert_eq!(run.exit_code(), 1, "output {:?}", run.text());
}

#[test]
fn q_exits_zero_and_shows_the_cursor() {
    let fixture = Fixture::new();
    fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(b"q");
    run.finish(0);
}

#[test]
fn escape_exits_zero() {
    let fixture = Fixture::new();
    fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(b"\x1b");
    run.finish(0);
}

#[test]
fn ctrl_c_exits_one() {
    let fixture = Fixture::new();
    fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(&[3]);
    run.finish(1);
}

#[test]
fn space_opens_the_preview_and_escape_closes_it() {
    let fixture = Fixture::new();
    fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(b" ");
    // The speaker labels are drawn in their own colors, so look for the messages.
    run.wait_for("Preview");
    run.wait_for("what is the plan");
    run.wait_for("the plan is to test");
    // Escape closes the preview and redraws the list; it does not quit.
    let before = run.text().len();
    run.send(b"\x1b");
    let end = Instant::now() + Duration::from_secs(20);
    while run.text().len() == before {
        assert!(Instant::now() < end, "no redraw after escape");
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(200));
    assert!(
        run.child.try_wait().unwrap().is_none(),
        "escape quit the browser"
    );
    run.send(b"q");
    run.finish(0);
}

#[test]
fn enter_copies_the_prompt_for_a_claude_session() {
    let fixture = Fixture::new();
    let transcript = fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(b"\r");
    run.wait_for("Copied to the clipboard");
    run.send(b"q");
    run.finish(0);
    let want = format!(
        "Read {} for context on the previous task.",
        transcript.display()
    );
    assert_eq!(osc52_text(&run.text()), want);
    assert_eq!(
        std::fs::read_to_string(fixture.home().join("clipboard")).unwrap(),
        want
    );
}

#[test]
fn enter_exports_an_opencode_session() {
    let fixture = Fixture::new();
    if !fixture.has_sqlite {
        eprintln!("skip: sqlite3 is not installed");
        return;
    }
    fixture.opencode_db();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture opencode title");
    run.send(b"\r");
    run.wait_for("Copied to the clipboard");
    run.send(b"q");
    run.finish(0);
    let prompt = osc52_text(&run.text());
    assert!(
        prompt.starts_with("Read ")
            && prompt.ends_with("ses_1.jsonl for context on the previous task."),
        "prompt {prompt:?}"
    );
    let exported = fixture.home().join("cache/agent-deck/opencode/ses_1.jsonl");
    assert!(
        std::fs::read_to_string(exported)
            .unwrap()
            .contains("hello opencode")
    );
}

#[test]
fn piped_stdin_draws_a_frame_and_exits_zero() {
    let fixture = Fixture::new();
    fixture.claude_session();
    let mut child = Command::new(EXE)
        .arg("sessions")
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", fixture.path())
        .current_dir(fixture.home())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"q").unwrap();
    let pid = child.id();
    // Watchdog: a hung run is killed after 10 seconds.
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(30));
        let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
    });
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "stdout {stdout:?}");
    assert!(stdout.contains("Fixture claude title"), "stdout {stdout:?}");
}

#[test]
fn a_signal_exits_one_and_shows_the_cursor() {
    for signal in ["TERM", "HUP", "INT"] {
        let fixture = Fixture::new();
        fixture.claude_session();
        let mut run = Run::start(&fixture);
        run.wait_for("Fixture claude title");
        let pid = run.child.process_id().unwrap();
        let status = Command::new("kill")
            .args([format!("-{signal}"), pid.to_string()])
            .status()
            .unwrap();
        assert!(status.success());
        run.finish(1);
    }
}

#[test]
fn a_signal_stops_a_copy_that_hangs() {
    // The clipboard tool sleeps, so the browser is stuck in the copy when the signal comes.
    let fixture = Fixture::with_clipboard("/usr/bin/touch \"$HOME/started\"; exec /bin/sleep 60");
    fixture.claude_session();
    let mut run = Run::start(&fixture);
    run.wait_for("Fixture claude title");
    run.send(b"\r");
    // The signal must come while the tool runs, so wait for the tool to say it started.
    let end = Instant::now() + Duration::from_secs(20);
    while !fixture.home().join("started").exists() {
        assert!(Instant::now() < end, "the clipboard tool never started");
        thread::sleep(Duration::from_millis(20));
    }
    let signaled_at = Instant::now();
    let pid = run.child.process_id().unwrap();
    let status = Command::new("kill")
        .args(["-TERM".to_string(), pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    run.finish(1);
    // The tool sleeps for a minute, so a quick exit means the copy was stopped.
    assert!(signaled_at.elapsed() < Duration::from_secs(20));
}
