//! Compares the frames of `agent-deck pick` with the shell's `agent-picker`, byte for
//! byte, in a pty. Skipped unless `AGENT_DECK_SHELL_DIR` points at a checkout of the
//! shell launcher. Enter, number keys and ctrl+e are left to the launch tests.
//!
//! agent-deck no longer installs agents and tags no row, so its frames differ from the shell's
//! in exactly four ways (see [`shell_as_ours`] and [`ours_as_shell`]); everything else is
//! compared byte for byte.

mod common;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize};

/// How long the output must stay unchanged before the next key is sent.
const SETTLE: Duration = Duration::from_millis(200);
/// The longest wait for the frame a key should draw.
const FRAME_WAIT: Duration = Duration::from_secs(15);

/// Tools the shell needs, linked into a PATH of their own.
const TOOLS: [&str; 6] = ["zsh", "stty", "sleep", "cat", "dd", "mkdir"];

/// name|binaries|url|description|hint. Installed: those whose binary is a stub below.
const AGENTS: &str = "\
Claude Code|zz-claude|example.invalid/claude|Anthropic's coding agent for the terminal|--resume
Codex CLI|zz-codex|example.invalid/codex|OpenAI's coding agent with a rather long description that has to be cut when the terminal is narrow|--model o3
Gemini CLI|zz-gemini|example.invalid/gemini|Google's agent, résumé 日本語 included
OpenCode|zz-opencode|example.invalid/opencode|Open source agent|--continue
Pi|zz-pi|example.invalid/pi
Aider|zz-aider|example.invalid/aider|Pair programming in the terminal|--model sonnet
Amp|zz-amp|example.invalid/amp|Agentic coding from Sourcegraph
Copilot CLI|zz-copilot|example.invalid/copilot|GitHub's agent|--resume
Crush|zz-crush|example.invalid/crush|Glamorous agent
Cursor Agent|zz-cursor|example.invalid/cursor|Cursor in the terminal|--print
Droid|zz-droid|example.invalid/droid|Factory's agent
Goose|zz-nogoose,zz-goose|example.invalid/goose|Block's extensible agent|--name x
Kiro|zz-kiro|example.invalid/kiro|AWS agent
Qwen Code|zz-qwen|example.invalid/qwen|Alibaba's agent
";

const STUBS: [&str; 5] = ["zz-claude", "zz-codex", "zz-gemini", "zz-opencode", "zz-pi"];

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    work: PathBuf,
    path: String,
    state: PathBuf,
    conf: PathBuf,
    conf_malformed: PathBuf,
    conf_one: PathBuf,
}

fn build_fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    let work = home.join("work/app");
    fs::create_dir_all(&work).unwrap();
    let work = fs::canonicalize(&work).unwrap();

    let bin = root.join("bin");
    let stubs = root.join("stubs");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&stubs).unwrap();
    for tool in TOOLS {
        let found = ["/opt/homebrew/bin", "/usr/bin", "/bin"]
            .iter()
            .map(|d| Path::new(d).join(tool))
            .find(|p| p.is_file());
        if let Some(found) = found {
            std::os::unix::fs::symlink(found, bin.join(tool)).unwrap();
        }
    }
    for stub in STUBS {
        let file = stubs.join(stub);
        fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
        let mut perms = fs::metadata(&file).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        fs::set_permissions(&file, perms).unwrap();
    }

    // Both programs remember the agent launched last, each in its own file.
    let state = root.join("state");
    for sub in ["rex-agent-launcher", "agent-deck"] {
        fs::create_dir_all(state.join(sub)).unwrap();
        fs::write(state.join(sub).join("last"), "Codex CLI\n").unwrap();
    }

    let conf = root.join("agents.conf");
    fs::write(&conf, format!("# agents\n\n{AGENTS}")).unwrap();
    let conf_malformed = root.join("malformed.conf");
    fs::write(
        &conf_malformed,
        format!("{AGENTS}broken line\nonly|two\n|empty|name\n"),
    )
    .unwrap();
    let conf_one = root.join("one.conf");
    fs::write(&conf_one, "Pi|zz-pi|example.invalid/pi|Just one\n").unwrap();

    Fixture {
        _dir: dir,
        home,
        work,
        path: format!("{}:{}", bin.display(), stubs.display()),
        state,
        conf,
        conf_malformed,
        conf_one,
    }
}

struct Job {
    size: (u16, u16),
    conf: PathBuf,
    env: Vec<(&'static str, &'static str)>,
    name: &'static str,
    keys: Vec<&'static [u8]>,
}

/// Start `cmd` in a pty of the given size, send each key and wait for the output to settle.
fn run_program(fx: &Fixture, mut cmd: CommandBuilder, job: &Job) -> Vec<u8> {
    let pair = common::open_pty(PtySize {
        rows: job.size.1,
        cols: job.size.0,
        pixel_width: 0,
        pixel_height: 0,
    });
    cmd = without_echo(cmd);
    cmd.env_clear();
    cmd.env("HOME", &fx.home);
    cmd.env("PATH", &fx.path);
    cmd.env("XDG_STATE_HOME", &fx.state);
    // The pty library fills in SHELL from the user's account; agent-deck would start that
    // login shell and find the developer's real agents. The shell picker never reads it.
    cmd.env("SHELL", "/nonexistent");
    cmd.env("TERM", "xterm-256color");
    cmd.env("LANG", "en_US.UTF-8");
    cmd.env("PWD", &fx.work);
    for (k, v) in &job.env {
        cmd.env(k, v);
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
        thread::sleep(Duration::from_secs(120));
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
    let first_frame = Instant::now() + Duration::from_secs(60);
    while Instant::now() < first_frame && !out.lock().unwrap().windows(4).any(|w| w == b"\x1b[2J") {
        thread::sleep(Duration::from_millis(20));
    }
    settle(Duration::from_millis(400));
    let drawn = || count_frames(&out.lock().unwrap());
    for key in &job.keys {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        let before = drawn();
        let _ = writer.write_all(key).and_then(|()| writer.flush());
        // Every key redraws, but a slow program (zsh waits to tell a lone ESC from the start
        // of a sequence) can take longer than the settle time, so wait for the frame itself.
        let deadline = Instant::now() + FRAME_WAIT;
        while drawn() == before && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        settle(Duration::ZERO);
    }
    // The picker has no quit key, so it is stopped once the last frame is out.
    let _ = child.kill();
    let _ = child.wait();
    let bytes = out.lock().unwrap().clone();
    drop(out);
    bytes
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

/// The tag the shell puts after the name of the agent launched last; agent-deck prints none.
const LAST_USED_TAG: &str = "   (Last used)";
/// The banner title the shell prints; agent-deck prints its own name.
const SHELL_TITLE: &str = "Rex Agent Launcher";
/// What ends every row of the list: the padding, then the right edge of the box.
const ROW_END: &str = "\x1b[0m\x1b[2m│\x1b[0m";

/// Map one line of agent-deck's frame to what the shell prints, for the footer: in the browse
/// footer (the one with `j/k` and `1-9`), `enter launch` becomes the shell's
/// `enter launch or install`. The filter footer says `launch` in both programs.
fn ours_as_shell(line: &str) -> String {
    if line.contains("j/k") && line.contains("1-9") {
        let launch = "enter\x1b[0m\x1b[2m launch\x1b[0m";
        return line.replacen(launch, "enter\x1b[0m\x1b[2m launch or install\x1b[0m", 1);
    }
    line.to_string()
}

/// Map one line of the shell's frame to what agent-deck prints, for three differences:
///
/// 1. A row carrying `   (Last used)` loses it, and the same number of columns goes back as
///    spaces just before the right edge (the tag sat in the padding, so the row keeps its
///    width). A row without the tag (another agent, or the shell dropped it because the box
///    was too narrow) is already what agent-deck prints and is left alone.
/// 2. Where the shell prints ` Install: <url>` under the description, agent-deck prints an
///    empty line. The url cannot be recovered from agent-deck's frame, so the shell's line is
///    emptied instead. Only a line that is exactly that dim text qualifies.
/// 3. The banner reads `Rex Agent Launcher` in the shell and `agent-deck` here.
fn shell_as_ours(line: &str) -> String {
    let body = line.trim_end_matches(['\r', '\n']);
    let line_end = &line[body.len()..];
    if let (Some(at), Some(rest)) = (body.find(LAST_USED_TAG), body.strip_suffix(ROW_END)) {
        let (before, after) = rest.split_at(at);
        let after = &after[LAST_USED_TAG.len()..];
        let give_back = " ".repeat(LAST_USED_TAG.chars().count());
        return format!("{before}{after}{give_back}{ROW_END}{line_end}");
    }
    if body.contains(SHELL_TITLE) {
        return line.replacen(SHELL_TITLE, "agent-deck", 1);
    }
    let is_install_line = body.starts_with(" \x1b[2mInstall: ") && body.ends_with("\x1b[0m");
    if is_install_line {
        return line_end.to_string();
    }
    line.to_string()
}

/// Apply `change` to each line of a frame, keeping the line ends.
fn map_lines(frame: &str, change: fn(&str) -> String) -> String {
    frame.split_inclusive('\n').map(change).collect()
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
fn diff(shell: &[u8], rust: &[u8]) -> Option<String> {
    let (mut a, mut b) = (frames(shell), frames(rust));
    // Both programs are killed once the last frame is out, and what they print while
    // stopping (the cursor shown again) may or may not be captured before the pty is read.
    // Terminal restore on a signal is checked in picker_pty.rs.
    for last in [a.last_mut(), b.last_mut()].into_iter().flatten() {
        while let Some(rest) = last.strip_suffix("\x1b[?25h") {
            *last = rest.to_owned();
        }
    }
    // The terminal layer hides the cursor on entry; the shell hides it in each frame.
    if let Some(first) = b.first_mut() {
        *first = first.strip_prefix("\x1b[?25l").unwrap_or(first).to_owned();
    }
    // The three intentional differences, taken out of the comparison.
    a = a.iter().map(|f| map_lines(f, shell_as_ours)).collect();
    b = b.iter().map(|f| map_lines(f, ours_as_shell)).collect();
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
    None
}

fn repeat(key: &'static [u8], n: usize) -> Vec<&'static [u8]> {
    vec![key; n]
}

fn scripts() -> Vec<(&'static str, Vec<&'static [u8]>)> {
    let mut scroll = repeat(b"j", 16);
    scroll.extend(repeat(b"k", 7));
    let mut arrows = repeat(b"\x1b[B", 4);
    arrows.extend(repeat(b"\x1b[A", 2));
    arrows.push(b"\x1b[C");
    arrows.push(b"\x1bOB");
    let mut expand = vec![&b"?"[..], b"j", b"j", b"j", b"j", b"j", b"j", b"?", b"\t"];
    expand.extend(repeat(b"\t", 1));
    vec![
        ("none", vec![]),
        ("scroll", scroll),
        ("arrows", arrows),
        ("expand", expand),
        (
            "filter typing",
            vec![b"/", b"c", b"o", b"\x7f", b"\x7f", b"\x7f", b"\x1b"],
        ),
        ("letter c", vec![b"c", b"o", b"d"]),
        ("letter p", vec![b"p", b"\x1b"]),
        ("slash j", vec![b"/", b"j", b"\x7f", b"k"]),
        (
            "nothing",
            vec![b"/", b"z", b"z", b"z", b"j", b"\x1b[A", b"\x1b"],
        ),
        (
            "only missing",
            vec![b"/", b"g", b"o", b"s", b"\x0e", b"\x10"],
        ),
        (
            "ctrl n p",
            vec![b"/", b"c", b"\x0e", b"\x0e", b"\x10", b"\x0e", b"\x1b[B"],
        ),
        ("unknown", vec![b"\x01", b"\x1b[Z", b"\x1b[5~"]),
    ]
}

#[test]
fn frames_match_the_shell() {
    let Some(shell_dir) = common::shell_dir() else {
        return;
    };
    let picker = shell_dir.join("bin/agent-picker");
    let fx = build_fixture();
    let rust_exe = env!("CARGO_BIN_EXE_agent-deck");
    let zsh = PathBuf::from(fx.path.split(':').next().unwrap()).join("zsh");

    let mut jobs = Vec::new();
    for size in [
        (80u16, 24u16),
        (40, 12),
        (20, 8),
        (14, 18),
        (13, 18),
        (80, 17),
    ] {
        for (name, keys) in scripts() {
            jobs.push(Job {
                size,
                conf: fx.conf.clone(),
                env: vec![],
                name,
                keys,
            });
        }
    }
    let subset = |names: &[&str]| -> Vec<(&'static str, Vec<&'static [u8]>)> {
        scripts()
            .into_iter()
            .filter(|(n, _)| names.contains(n))
            .collect()
    };
    for (name, keys) in subset(&["none", "scroll", "expand", "filter typing"]) {
        for env in [
            vec![("NO_COLOR", "1")],
            vec![("COLORTERM", "truecolor")],
            vec![("COLORTERM", "24bit")],
        ] {
            jobs.push(Job {
                size: (80, 24),
                conf: fx.conf.clone(),
                env,
                name,
                keys: keys.clone(),
            });
        }
    }
    for (name, keys) in subset(&["none", "letter c", "scroll"]) {
        for conf in [&fx.conf_malformed, &fx.conf_one] {
            jobs.push(Job {
                size: (80, 24),
                conf: conf.clone(),
                env: vec![],
                name,
                keys: keys.clone(),
            });
        }
    }
    jobs.push(Job {
        size: (40, 12),
        conf: fx.conf_one.clone(),
        env: vec![],
        name: "expand",
        keys: vec![b"?", b"j", b"k"],
    });

    let jobs = Arc::new(jobs);
    let next = Arc::new(AtomicUsize::new(0));
    let problems = Arc::new(Mutex::new(Vec::new()));
    let fx = Arc::new(fx);
    let mut workers = Vec::new();
    for _ in 0..6 {
        let (jobs, next, problems, fx) = (jobs.clone(), next.clone(), problems.clone(), fx.clone());
        let (picker, zsh) = (picker.clone(), zsh.clone());
        workers.push(thread::spawn(move || {
            loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(job) = jobs.get(i) else {
                    return;
                };
                let mut shell_cmd = CommandBuilder::new(&zsh);
                shell_cmd.arg(&picker);
                shell_cmd.arg(&job.conf);
                let mut rust_cmd = CommandBuilder::new(rust_exe);
                rust_cmd.args(["pick", "--config"]);
                rust_cmd.arg(&job.conf);
                let (fx2, jobs2) = (fx.clone(), jobs.clone());
                let shell_run = thread::spawn(move || run_program(&fx2, shell_cmd, &jobs2[i]));
                let rust = run_program(&fx, rust_cmd, job);
                let shell = shell_run.join().unwrap();
                if let Some(d) = diff(&shell, &rust) {
                    problems.lock().unwrap().push(format!(
                        "size {}x{} env {:?} conf {} script {:?}: {d}",
                        job.size.0,
                        job.size.1,
                        job.env,
                        job.conf.file_name().unwrap().to_string_lossy(),
                        job.name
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

#[cfg(test)]
mod normalizer {
    use super::*;

    const TAGGED_SHELL: &str = "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 2   Beta\x1b[0m\x1b[2m   (Last used)   \x1b[0m\x1b[2m│\x1b[0m\r\n";
    const TAGGED_OURS: &str = "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 2   Beta\x1b[0m\x1b[2m                 \x1b[0m\x1b[2m│\x1b[0m\r\n";
    const FOOTER: &str = " \x1b[34mj/k\x1b[0m\x1b[2m move\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9\x1b[0m\x1b[2m launch\x1b[0m\r\n";

    #[test]
    fn the_tag_goes_and_its_columns_come_back_as_padding() {
        assert_eq!(shell_as_ours(TAGGED_SHELL), TAGGED_OURS);
        // On the selection bar.
        let shell = "\x1b[44m Pi   (Last used)  \x1b[0m\x1b[2m│\x1b[0m";
        let ours = "\x1b[44m Pi                \x1b[0m\x1b[2m│\x1b[0m";
        assert_eq!(shell_as_ours(shell), ours);
    }

    #[test]
    fn a_row_whose_tag_the_shell_dropped_for_width_is_left_alone() {
        let cut = "\x1b[2m│\x1b[0m \x1b[2m○\x1b[0m ·   \x1b[2mDelta Tool\x1b[0m\x1b[2m     \x1b[0m\x1b[2m│\x1b[0m\r\n";
        assert_eq!(shell_as_ours(cut), cut);
        let installed =
            "\x1b[2m│\x1b[0m \x1b[32m●\x1b[0m 1   Alpha\x1b[0m\x1b[2m  \x1b[0m\x1b[2m│\x1b[0m";
        assert_eq!(shell_as_ours(installed), installed);
    }

    #[test]
    fn only_the_browse_footer_gets_or_install() {
        let shell = FOOTER.replace(
            "launch\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9",
            "launch or install\x1b[0m\x1b[2m  \x1b[0m\x1b[34m1-9",
        );
        assert_eq!(ours_as_shell(FOOTER), shell);
        // The filter footer says `launch` in both programs; so does the `1-9 launch` hint.
        let filter = " \x1b[34mtype\x1b[0m\x1b[2m filter\x1b[0m\x1b[2m  \x1b[0m\x1b[34menter\x1b[0m\x1b[2m launch\x1b[0m";
        assert_eq!(ours_as_shell(filter), filter);
        assert_eq!(ours_as_shell(&shell), shell);
    }

    #[test]
    fn the_shells_install_line_is_emptied_and_nothing_else() {
        let line = " \x1b[2mInstall: https://d.example\x1b[0m\r\n";
        assert_eq!(shell_as_ours(line), "\r\n");
        assert_eq!(shell_as_ours(" \x1b[2mInstall: x\x1b[0m\n"), "\n");
        for same in [
            " Not installed one\r\n",
            " Install: plain text\r\n",
            "\r\n",
            " \x1b[2mInstall: cut",
        ] {
            assert_eq!(shell_as_ours(same), same);
        }
    }

    #[test]
    fn the_shells_banner_title_becomes_ours_and_other_lines_stay() {
        let shell = " \x1b[1mRex Agent Launcher\x1b[0m\r\n";
        assert_eq!(shell_as_ours(shell), " \x1b[1magent-deck\x1b[0m\r\n");
        for same in [" \x1b[1magent-deck\x1b[0m\r\n", " rex agent launcher\r\n"] {
            assert_eq!(shell_as_ours(same), same);
        }
    }

    #[test]
    fn a_whole_frame_is_mapped_line_by_line() {
        let shell = format!("top\r\n{TAGGED_SHELL}\r\n{FOOTER}");
        let ours = format!("top\r\n{TAGGED_OURS}\r\n{FOOTER}");
        assert_eq!(map_lines(&shell, shell_as_ours), ours);
    }
}
