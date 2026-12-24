//! Compares the frames of `agent-deck sessions` with the shell's `session-browser`,
//! byte for byte, in a pty. Skipped unless `AGENT_DECK_SHELL_DIR` points at a
//! checkout of the shell launcher.

mod common;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

/// How long the output must stay unchanged before the next key is sent.
const SETTLE: Duration = Duration::from_millis(200);
/// The longest wait for the frame a key should draw.
const FRAME_WAIT: Duration = Duration::from_secs(5);

/// Tools the shell needs, linked into a PATH of their own so no clipboard tool is found.
const TOOLS: [&str; 14] = [
    "zsh", "jq", "sqlite3", "grep", "head", "tail", "stty", "sed", "tr", "cat", "sleep", "date",
    "dd", "stat",
];

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    work: PathBuf,
    bin: PathBuf,
    db: PathBuf,
}

fn set_age(path: &Path, seconds: u64) {
    let when = SystemTime::now() - Duration::from_secs(seconds);
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(when).unwrap();
}

/// Age in seconds of the k-th newest session, in the middle of its bucket. Both programs read
/// the clock themselves while the test runs for a minute or so, so the buckets are hours and
/// days, where half an hour of drift changes nothing. Minute buckets are compared with a
/// fixed clock in text_shell.rs.
fn age(k: u64) -> u64 {
    match k {
        0..=12 => k * 3600 + 5400,
        _ => (k - 13) * 86400 + 129_600,
    }
}

fn build_fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    let work = home.join("work/app");
    fs::create_dir_all(&work).unwrap();
    let work = fs::canonicalize(&work).unwrap();

    let mut k = 0u64;
    let mut next_age = || {
        k += 1;
        age(k - 1)
    };

    // Claude: the current directory's project, then three others.
    let here_key: String = work
        .to_str()
        .unwrap()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let claude = home.join(".claude/projects");
    let projects = [
        (here_key.as_str(), work.to_str().unwrap(), 3),
        ("-Users-me-alpha", "/Users/me/alpha", 5),
        ("-Users-me-beta-service", "/Users/me/beta-service", 4),
        (
            "-Users-me-gamma",
            "/Users/me/gamma/with a very long project folder name",
            3,
        ),
    ];
    for (key, cwd, count) in projects {
        fs::create_dir_all(claude.join(key)).unwrap();
        for i in 0..count {
            let path = claude.join(key).join(format!("c{i}-{}.jsonl", key.len()));
            let title = match i {
                0 => r#"{"type":"ai-title","aiTitle":"Fix the flaky login test"}"#.to_string(),
                1 => r#"{"type":"ai-title","aiTitle":"Résumé 日本語 titles with a rather long description that must be cut"}"#.to_string(),
                _ => String::new(),
            };
            let text = format!(
                "{{\"type\":\"summary\",\"cwd\":\"{cwd}\"}}\n{title}\n\
                 {{\"type\":\"user\",\"origin\":{{\"kind\":\"human\"}},\"message\":{{\"content\":\"First prompt {i} in {key}\"}}}}\n\
                 {{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"Answer {i}\\nsecond line   spaced\"}}]}}}}\n\
                 {{\"type\":\"user\",\"origin\":{{\"kind\":\"human\"}},\"message\":{{\"content\":\"Follow up {i}\"}}}}\n"
            );
            fs::write(&path, text.replace("\n\n", "\n")).unwrap();
            set_age(&path, next_age());
        }
    }

    // Pi: two folders, named and unnamed sessions.
    for (folder, cwd, count) in [
        ("--Users-me-pi-one--", "/Users/me/pi-one", 4),
        ("--tmp-pi-two--", "/tmp/pi-two", 3),
    ] {
        let dirpath = home.join(".pi/agent/sessions").join(folder);
        fs::create_dir_all(&dirpath).unwrap();
        for i in 0..count {
            let path = dirpath.join(format!("20260101T00000{i}_pi{i}.jsonl"));
            let name = if i % 2 == 0 {
                format!("{{\"type\":\"session_info\",\"name\":\"Pi named {i}\"}}\n")
            } else {
                String::new()
            };
            let text = format!(
                "{{\"type\":\"session\",\"cwd\":\"{cwd}\"}}\n{name}\
                 {{\"type\":\"message\",\"message\":{{\"role\":\"user\",\"content\":\"Pi prompt {i}\"}}}}\n\
                 {{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"Pi answer {i}\"}}]}}}}\n"
            );
            fs::write(&path, text).unwrap();
            set_age(&path, next_age());
        }
    }

    // OpenCode: three directories and one subagent session, which is not listed.
    let db = root.join("opencode.db");
    let mut sql = String::from(
        "create table session_v2 (id text, parent_id text, directory text, title text, time_updated integer);
         create table session_message (id text, session_id text, type text, seq integer, data text);
         create table session_part (message_id text, type text, ordinal integer, data text);",
    );
    let now_ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let dirs = [
        ("/Users/me/oc-one", 3),
        ("/Users/me/oc-two", 2),
        ("/opt/oc-three", 2),
    ];
    let mut n = 0;
    for (directory, count) in dirs {
        for _ in 0..count {
            let stamp = now_ms - next_age() * 1000;
            sql += &format!(
                "insert into session_v2 values ('ses_{n}', null, '{directory}', 'OpenCode title {n}', {stamp});
                 insert into session_message values ('m{n}a', 'ses_{n}', 'user', 1, '{{\"text\":\"Ask {n}\"}}');
                 insert into session_message values ('m{n}b', 'ses_{n}', 'assistant', 2, '{{}}');
                 insert into session_part values ('m{n}b', 'text', 1, '{{\"text\":\"Reply {n}\"}}');"
            );
            n += 1;
        }
    }
    sql += &format!(
        "insert into session_v2 values ('ses_sub', 'ses_0', '/Users/me/oc-one', 'subagent', {now_ms});"
    );
    let status = Command::new("sqlite3").arg(&db).arg(&sql).status().unwrap();
    assert!(status.success());

    // A PATH with the tools the shell needs and nothing else.
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for tool in TOOLS {
        let found = ["/opt/homebrew/bin", "/usr/bin", "/bin"]
            .iter()
            .map(|d| Path::new(d).join(tool))
            .find(|p| p.is_file());
        if let Some(found) = found {
            std::os::unix::fs::symlink(found, bin.join(tool)).unwrap();
        }
    }
    Fixture {
        _dir: dir,
        home,
        work,
        bin,
        db,
    }
}

struct Run {
    out: Vec<u8>,
    code: Option<u32>,
}

/// Start `cmd` in a pty of the given size, send each key and wait for the output to settle.
fn run_program(
    fx: &Fixture,
    mut cmd: CommandBuilder,
    size: (u16, u16),
    no_color: bool,
    keys: &[&[u8]],
) -> Run {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: size.1,
            cols: size.0,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    cmd = without_echo(cmd);
    cmd.env_clear();
    cmd.env("HOME", &fx.home);
    cmd.env("PATH", &fx.bin);
    cmd.env("OPENCODE_DB", &fx.db);
    cmd.env("TERM", "xterm-256color");
    cmd.env("LANG", "en_US.UTF-8");
    cmd.env("LC_ALL", "en_US.UTF-8");
    cmd.env("PWD", &fx.work);
    if no_color {
        cmd.env("NO_COLOR", "1");
    }
    cmd.cwd(&fx.work);
    let mut child = pair.slave.spawn_command(cmd).unwrap();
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
    let mut writer = pair.master.take_writer().unwrap();
    let mut killer = child.clone_killer();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(45));
        let _ = killer.kill();
    });

    let len = || out.lock().unwrap().len();
    let settle = |min: Duration| {
        let start = Instant::now();
        let (mut last, mut since) = (len(), Instant::now());
        loop {
            thread::sleep(Duration::from_millis(20));
            let now = len();
            if now != last {
                (last, since) = (now, Instant::now());
            }
            if since.elapsed() >= SETTLE && start.elapsed() >= min {
                return;
            }
        }
    };
    // A key sent before the program has drawn its first frame is echoed by the terminal.
    let first_frame = Instant::now() + Duration::from_secs(20);
    while Instant::now() < first_frame && !out.lock().unwrap().windows(4).any(|w| w == b"\x1b[2J") {
        thread::sleep(Duration::from_millis(20));
    }
    settle(Duration::from_millis(400));
    let drawn = || count_frames(&out.lock().unwrap());
    for key in keys {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        let before = drawn();
        let _ = writer.write_all(key).and_then(|()| writer.flush());
        // A slow program (zsh waits to tell a lone ESC from the start of a sequence) can take
        // longer than the settle time to redraw, so wait for the frame itself, or for the exit
        // that a quit key causes instead of a frame.
        let deadline = Instant::now() + FRAME_WAIT;
        while drawn() == before && child.try_wait().unwrap().is_none() && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(20));
        }
        settle(Duration::ZERO);
    }
    let mut code = None;
    for attempt in 0..2 {
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            if let Some(status) = child.try_wait().unwrap() {
                code = Some(status.exit_code());
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if code.is_some() || attempt == 1 {
            break;
        }
        let _ = writer.write_all(b"q").and_then(|()| writer.flush());
    }
    if code.is_none() {
        let _ = child.kill();
    }
    thread::sleep(Duration::from_millis(150));
    let bytes = out.lock().unwrap().clone();
    Run { out: bytes, code }
}

/// Run `cmd` with the terminal's echo off. A shell only turns echo off while it is inside a
/// read, so a key sent while it is still drawing would be echoed into the frame. The echo is
/// the terminal's, not the program's, and the same for both programs, so it is left out.
fn without_echo(cmd: CommandBuilder) -> CommandBuilder {
    let mut wrapped = CommandBuilder::new("/bin/sh");
    wrapped.args(["-c", "/bin/stty -echo; exec \"$@\"", "sh"]);
    wrapped.args(cmd.get_argv());
    wrapped
}

fn count_frames(out: &[u8]) -> usize {
    out.windows(4).filter(|w| w == b"\x1b[2J").count()
}

fn frames(out: &[u8]) -> Vec<String> {
    // The Rust program writes a frame in one big write. When that fills the pty's queue, macOS
    // can repeat the CR of its newline translation, which a terminal does not show.
    String::from_utf8_lossy(out)
        .replace("\r\r\n", "\r\n")
        .split("\x1b[2J")
        .map(str::to_owned)
        .collect()
}

/// A description of the first difference, or None when the runs agree.
fn diff(shell: &Run, rust: &Run) -> Option<String> {
    let (mut a, mut b) = (frames(&shell.out), frames(&rust.out));
    // A program that is killed after its last frame prints the cursor again while it stops,
    // and whether that is captured before the pty is read is a race. Terminal restore on
    // a signal is checked in browser_pty.rs.
    for last in [a.last_mut(), b.last_mut()].into_iter().flatten() {
        while let Some(rest) = last.strip_suffix("\x1b[?25h") {
            *last = rest.to_owned();
        }
    }
    // The terminal layer hides the cursor on entry; the shell hides it in each frame.
    if let Some(first) = b.first_mut() {
        *first = first.strip_prefix("\x1b[?25l").unwrap_or(first).to_owned();
    }
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i), b.get(i));
        if x != y {
            return Some(format!(
                "frame {i} of {}/{}\n shell: {x:?}\n rust:  {y:?}",
                a.len(),
                b.len()
            ));
        }
    }
    if shell.code != rust.code {
        return Some(format!(
            "exit code shell {:?} rust {:?}",
            shell.code, rust.code
        ));
    }
    None
}

fn repeat(key: &[u8], n: usize) -> Vec<&[u8]> {
    vec![key; n]
}

fn scripts(rows: usize) -> Vec<(&'static str, Vec<&'static [u8]>)> {
    let n = rows * 3 / 2;
    let mut scroll = repeat(b"j", n);
    scroll.extend(repeat(b"k", n / 3));
    scroll.push(b"q");
    vec![
        ("none", vec![]),
        ("scroll", scroll),
        ("G g", vec![b"G", b"g", b"q"]),
        ("preview", vec![b" ", b"j", b"j", b"k", b"q"]),
        ("preview then tiny", vec![b" ", b" ", b"q"]),
        ("unknown", vec![b"x", b"Z", b"q"]),
        ("esc", vec![b" ", b"\x1b", b"\x1b"]),
        ("q", vec![b"q"]),
    ]
}

#[test]
fn frames_match_the_shell() {
    let Some(shell_dir) = common::shell_dir() else {
        return;
    };
    let browser = shell_dir.join("bin/session-browser");
    let fx = build_fixture();
    let rust_exe = env!("CARGO_BIN_EXE_agent-deck");
    let zsh = fx.bin.join("zsh");

    let mut jobs = Vec::new();
    for size in [(80u16, 24u16), (40, 12), (20, 8), (14, 18)] {
        for (name, keys) in scripts(size.1 as usize) {
            jobs.push((size, false, name, keys));
        }
    }
    for (name, keys) in scripts(24) {
        jobs.push(((80, 24), true, name, keys));
    }

    let jobs = Arc::new(jobs);
    let next = Arc::new(AtomicUsize::new(0));
    let problems = Arc::new(Mutex::new(Vec::new()));
    let fx = Arc::new(fx);
    let mut workers = Vec::new();
    for _ in 0..4 {
        let (jobs, next, problems, fx) = (jobs.clone(), next.clone(), problems.clone(), fx.clone());
        let (browser, zsh) = (browser.clone(), zsh.clone());
        workers.push(thread::spawn(move || {
            loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some((size, no_color, name, keys)) = jobs.get(i) else {
                    return;
                };
                let mut shell_cmd = CommandBuilder::new(&zsh);
                shell_cmd.arg(&browser);
                let mut rust_cmd = CommandBuilder::new(rust_exe);
                rust_cmd.arg("sessions");
                let (fx2, keys2) = (fx.clone(), keys.to_vec());
                let (size2, color2) = (*size, *no_color);
                let shell_run =
                    thread::spawn(move || run_program(&fx2, shell_cmd, size2, color2, &keys2));
                let rust = run_program(&fx, rust_cmd, *size, *no_color, keys);
                let shell = shell_run.join().unwrap();
                if let Some(d) = diff(&shell, &rust) {
                    problems.lock().unwrap().push(format!(
                        "size {}x{} no_color {no_color} script {name:?}: {d}",
                        size.0, size.1
                    ));
                }
            }
        }));
    }
    for w in workers {
        w.join().unwrap();
    }
    let problems = problems.lock().unwrap();
    assert!(
        problems.is_empty(),
        "{} differences:\n{}",
        problems.len(),
        problems.join("\n\n")
    );
}
