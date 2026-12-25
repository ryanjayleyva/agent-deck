//! The `agent-deck pick` screen in a real pty, with stub agents that report how they ran.

use std::io::{Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize};

mod common;

const EXE: &str = env!("CARGO_BIN_EXE_agent-deck");
const SHOW_CURSOR: &str = "\x1b[?25h";
const LAUNCH_RESET: &str = "\x1b[?25h\x1b[2J\x1b[H";

/// A temp dir with a HOME, a PATH holding stub agents `alpha` and `beta` (but not
/// `gamma`) and stty, and an agents.conf listing them and a fourth, Zeta (`pi`, also missing).
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for name in ["alpha", "beta"] {
            let stub = bin.join(name);
            // Perl reads the environment as it was received; a shell would correct a stale PWD.
            let script = "#!/usr/bin/perl\nprint \"AGENT-RAN [@ARGV] $$\\n\";\nprint \"AGENT-PWD $ENV{PWD}\\n\";\nprint \"AGENT-ARG <$_>\\n\" for @ARGV;\nif ($ENV{STUB_READ}) {\n use IO::Select;\n system(\"stty\", \"-icanon\", \"min\", \"1\");\n my $sel = IO::Select->new(\\*STDIN);\n my $got = \"\";\n while ($sel->can_read(0.5)) { my $n = sysread(STDIN, my $b, 100); last unless $n; $got .= $b; }\n print \"AGENT-GOT [$got]\\n\";\n}\nexit 7;\n";
            std::fs::write(&stub, script).unwrap();
            std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // The terminal layer runs stty from PATH.
        symlink("/bin/stty", bin.join("stty")).unwrap();
        std::fs::create_dir_all(dir.path().join("home/project")).unwrap();
        std::fs::write(
            dir.path().join("agents.conf"),
            "Alpha|alpha|example.invalid/alpha|The first one\n\
             Beta|beta|example.invalid/beta\n\
             Gamma|gamma|example.invalid/gamma\n\
             Zeta|pi|example.invalid/zeta\n",
        )
        .unwrap();
        Self { dir }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    fn conf(&self) -> PathBuf {
        self.dir.path().join("agents.conf")
    }

    fn state_file(&self) -> PathBuf {
        self.dir.path().join("state/agent-deck/last")
    }

    fn command(&self) -> CommandBuilder {
        let mut cmd = CommandBuilder::new(EXE);
        cmd.args(["pick", "--config"]);
        cmd.arg(self.conf());
        cmd.env_clear();
        cmd.env("HOME", self.home());
        cmd.env("PATH", self.dir.path().join("bin"));
        cmd.env("XDG_STATE_HOME", self.dir.path().join("state"));
        cmd.env("TERM", "xterm-256color");
        cmd.cwd(self.home());
        cmd
    }
}

struct Run {
    out: Arc<Mutex<Vec<u8>>>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    master: Box<dyn portable_pty::MasterPty + Send>,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Run {
    /// Start `cmd` in a 100x30 pty and wait for the first frame.
    fn start(cmd: CommandBuilder) -> Self {
        let size = PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        };
        let pair = common::open_pty(size);
        let child = pair.slave.spawn_command(cmd).unwrap();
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
            thread::sleep(Duration::from_secs(10));
            let _ = killer.kill();
        });
        let run = Self {
            out,
            writer,
            child,
            master: pair.master,
        };
        run.wait_for("Alpha");
        run
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, needle: &str) {
        let end = Instant::now() + Duration::from_secs(8);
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

    fn pid(&self) -> u32 {
        self.child.process_id().unwrap()
    }

    /// Whether the pty has the modes of a fresh pty.
    fn modes_are_default(&self) -> bool {
        let size = PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        };
        let fresh = common::open_pty(size).master.get_termios();
        fresh.is_some() && fresh == self.master.get_termios()
    }

    /// Wait for the exit and check the code.
    fn exit_code(&mut self) -> u32 {
        self.child.wait().unwrap().exit_code()
    }

    /// Wait for the exit, then check the code, that the cursor is shown last and
    /// that the terminal modes are back.
    fn finish_restored(&mut self, code: u32) {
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
        assert!(self.modes_are_default(), "terminal modes not restored");
    }

    /// The picker exec'd a stub: same pid, exit 7, no arguments, reset sequence first.
    fn assert_launched(&mut self, fixture: &Fixture, name: &str) {
        let pid = self.pid();
        assert_eq!(self.exit_code(), 7, "output {:?}", self.text());
        let marker = format!("AGENT-RAN [] {pid}");
        for _ in 0..50 {
            if self.text().contains(&marker) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let text = self.text();
        let reset = text.rfind(LAUNCH_RESET).expect("no reset sequence");
        assert!(text[reset..].contains(&marker), "output {text:?}");
        assert_eq!(
            std::fs::read_to_string(fixture.state_file()).unwrap(),
            format!("{name}\n")
        );
    }
}

/// Run `agent-deck` with `args` and a piped stdin that is already closed.
fn run_piped(fixture: &Fixture, args: &[&str]) -> std::process::Output {
    let child = Command::new(EXE)
        .args(args)
        .env_clear()
        .env("HOME", fixture.home())
        .env("PATH", fixture.dir.path().join("bin"))
        .env("XDG_STATE_HOME", fixture.dir.path().join("state"))
        .current_dir(fixture.home())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    // Watchdog: a hung run is killed after 10 seconds.
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(10));
        let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
    });
    child.wait_with_output().unwrap()
}

#[test]
fn a_number_key_launches_the_agent_in_place() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"1");
    run.assert_launched(&fixture, "Alpha");
}

#[test]
fn the_second_number_launches_the_second_agent() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"2");
    run.assert_launched(&fixture, "Beta");
}

#[test]
fn enter_launches_the_selected_agent() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"j\r");
    run.assert_launched(&fixture, "Beta");
}

#[test]
fn enter_on_a_missing_agent_opens_the_install_menu_and_keeps_running() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    // Tab shows the agents that are not installed; Alpha, Beta, Gamma, then Zeta. Zeta is a
    // binary the install menu knows. Enter on Gamma would open its page in a real browser,
    // so no test may press enter (or ctrl+e) on it.
    run.send(b"\tjjj\r");
    run.wait_for("Install Zeta with");
    thread::sleep(Duration::from_millis(200));
    assert!(run.child.try_wait().unwrap().is_none(), "the picker quit");
    assert!(!fixture.state_file().exists());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn a_number_key_without_an_agent_does_nothing() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"7");
    thread::sleep(Duration::from_millis(300));
    assert!(run.child.try_wait().unwrap().is_none(), "the picker quit");
    assert!(!fixture.state_file().exists());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn a_filter_picks_the_agent_to_launch() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"/bet");
    thread::sleep(Duration::from_millis(200));
    run.send(b"\r");
    run.assert_launched(&fixture, "Beta");
}

#[test]
fn the_end_of_input_exits_zero_after_a_frame() {
    let fixture = Fixture::new();
    let conf = fixture.conf();
    let out = run_piped(&fixture, &["pick", "--config", conf.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "stdout {stdout:?}");
    assert!(stdout.contains("Alpha"), "stdout {stdout:?}");
}

#[test]
fn an_unreadable_config_is_an_error() {
    let fixture = Fixture::new();
    let missing = fixture.dir.path().join("missing.conf");
    let out = run_piped(&fixture, &["pick", "--config", missing.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim_end(),
        format!("agent-deck: cannot read agents file: {}", missing.display())
    );
}

#[test]
fn a_config_without_agents_is_an_error() {
    let fixture = Fixture::new();
    let empty = fixture.dir.path().join("empty.conf");
    std::fs::write(&empty, "# nothing here\nbroken line\n").unwrap();
    let out = run_piped(&fixture, &["pick", "--config", empty.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim_end(),
        format!("agent-deck: no valid agents in {}", empty.display())
    );
}

#[test]
fn an_unknown_argument_prints_the_usage() {
    let fixture = Fixture::new();
    let out = run_piped(&fixture, &["pick", "--bogus"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim_end(),
        "usage: agent-deck pick [--config <path>]"
    );
}

#[test]
fn a_signal_exits_one_and_restores_the_terminal() {
    for signal in ["HUP", "INT", "TERM"] {
        let fixture = Fixture::new();
        let mut run = Run::start(fixture.command());
        let status = Command::new("kill")
            .args([format!("-{signal}"), run.pid().to_string()])
            .status()
            .unwrap();
        assert!(status.success());
        run.finish_restored(1);
    }
}

#[test]
fn the_launch_directory_is_shortened_under_home() {
    let fixture = Fixture::new();
    let mut cmd = fixture.command();
    let project = fixture.home().join("project");
    cmd.cwd(&project);
    cmd.env("HOME", fixture.home());
    cmd.env("PWD", &project);
    let mut run = Run::start(cmd);
    run.wait_for("~/project");
    assert!(run.text().contains("Launch in"), "output {:?}", run.text());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn a_program_in_the_current_directory_is_not_run_in_place_of_the_agent() {
    let fixture = Fixture::new();
    let project = fixture.home().join("project");
    let decoy = project.join("alpha");
    std::fs::write(&decoy, "#!/bin/sh\necho DECOY-RAN\nexit 9\n").unwrap();
    std::fs::set_permissions(&decoy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = fixture.command();
    // The empty entry first means "the current directory" to a program that searches PATH.
    let mut path = std::ffi::OsString::from(":");
    path.push(fixture.dir.path().join("bin"));
    cmd.env("PATH", path);
    cmd.cwd(&project);
    let mut run = Run::start(cmd);
    run.send(b"1");
    run.assert_launched(&fixture, "Alpha");
    assert!(!run.text().contains("DECOY-RAN"), "output {:?}", run.text());
}

#[test]
fn a_stale_pwd_is_replaced_for_the_agent() {
    let fixture = Fixture::new();
    let project = fixture.home().join("project");
    let mut cmd = fixture.command();
    cmd.cwd(&project);
    cmd.env("PWD", "/no/such/place");
    let mut run = Run::start(cmd);
    run.send(b"1");
    run.assert_launched(&fixture, "Alpha");
    let real = std::fs::canonicalize(&project).unwrap();
    let text = run.text();
    assert!(
        text.contains(&format!("AGENT-PWD {}", real.display())),
        "output {text:?}"
    );
    assert!(!text.contains("/no/such/place"), "output {text:?}");
}

#[test]
fn without_home_the_picker_runs_and_remembers_nothing() {
    let fixture = Fixture::new();
    let mut cmd = fixture.command();
    cmd.env_remove("HOME");
    cmd.env_remove("XDG_STATE_HOME");
    let mut run = Run::start(cmd);
    run.send(b"1");
    let pid = run.pid();
    assert_eq!(run.exit_code(), 7, "output {:?}", run.text());
    assert!(run.text().contains(&format!("AGENT-RAN [] {pid}")));
    assert!(!fixture.state_file().exists());
    // Nothing was made up under the current directory either.
    assert!(!fixture.home().join(".local").exists());
}

#[test]
fn a_damaged_state_file_is_ignored_and_then_replaced() {
    let fixture = Fixture::new();
    let state = fixture.state_file();
    std::fs::create_dir_all(state.parent().unwrap()).unwrap();
    std::fs::write(&state, [0xff, 0xfe, 0x00, b'\n']).unwrap();
    let mut run = Run::start(fixture.command());
    run.send(b"2");
    run.assert_launched(&fixture, "Beta");
    let mode = std::fs::metadata(&state).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

/// The command with the stub agents told to report what is waiting on their input.
fn reading_command(fixture: &Fixture) -> CommandBuilder {
    let mut cmd = fixture.command();
    cmd.env("STUB_READ", "1");
    cmd
}

#[test]
fn typeahead_after_a_number_key_reaches_the_agent() {
    let fixture = Fixture::new();
    let mut run = Run::start(reading_command(&fixture));
    run.send(b"1abc");
    run.assert_launched(&fixture, "Alpha");
    assert!(
        run.text().contains("AGENT-GOT [abc]"),
        "output {:?}",
        run.text()
    );
}

#[test]
fn typeahead_after_enter_reaches_the_agent() {
    let fixture = Fixture::new();
    let mut run = Run::start(reading_command(&fixture));
    run.send(b"\rabc");
    run.assert_launched(&fixture, "Alpha");
    assert!(
        run.text().contains("AGENT-GOT [abc]"),
        "output {:?}",
        run.text()
    );
}

#[test]
fn a_cut_short_character_does_not_swallow_the_next_key() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    // Two thirds of a euro sign, then "2": the "2" still picks the second agent.
    run.send(b"\xe2\x822");
    run.assert_launched(&fixture, "Beta");
}

#[test]
fn a_character_cut_short_by_a_pause_does_not_wait_for_the_next_key() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"\xe2\x82");
    thread::sleep(Duration::from_millis(300));
    run.send(b"2");
    run.assert_launched(&fixture, "Beta");
}

impl Run {
    /// What the program wrote after the first `seen` bytes.
    fn text_after(&self, seen: usize) -> String {
        String::from_utf8_lossy(&self.out.lock().unwrap()[seen..]).into_owned()
    }

    fn bytes_seen(&self) -> usize {
        self.out.lock().unwrap().len()
    }

    /// Make the window 20 rows by 60 columns, as a person dragging it would.
    fn resize_small(&self) {
        self.master
            .resize(PtySize {
                rows: 20,
                cols: 60,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
    }

    /// Wait until what came after `seen` has `needle`.
    fn wait_after(&self, seen: usize, needle: &str) {
        let end = Instant::now() + Duration::from_secs(5);
        while !self.text_after(seen).contains(needle) {
            assert!(
                Instant::now() < end,
                "never saw {needle:?} in {:?}",
                self.text_after(seen)
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn a_resize_redraws_at_the_new_size_without_a_key() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    let seen = run.bytes_seen();
    run.resize_small();
    // Nothing was typed, yet a frame as wide as the new window arrives.
    run.wait_after(seen, &"─".repeat(40));
    assert!(!run.text_after(seen).contains(&"─".repeat(90)));
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn a_resize_keeps_the_install_menu_and_the_picker_working() {
    let fixture = Fixture::new();
    let mut run = Run::start(fixture.command());
    run.send(b"\tjjj\r");
    run.wait_for("Install Zeta with");
    let seen = run.bytes_seen();
    run.resize_small();
    run.wait_after(seen, "Install Zeta with");
    // The picker still takes keys after the redraw.
    let seen = run.bytes_seen();
    run.send(b"\x1b[A");
    run.wait_after(seen, "\x1b[2J");
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn the_login_shell_path_finds_the_agent_and_reaches_it() {
    let fixture = Fixture::new();
    let dir = fixture.dir.path();
    // `gamma` is on no PATH the picker starts with; only the login shell's PATH has it.
    let extra = dir.join("login-bin");
    std::fs::create_dir_all(&extra).unwrap();
    let agent = extra.join("gamma");
    std::fs::write(
        &agent,
        "#!/usr/bin/perl\nprint \"AGENT-RAN [@ARGV] $$\\n\";\nprint \"AGENT-PATH $ENV{PATH}\\n\";\nexit 7;\n",
    )
    .unwrap();
    std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
    let login = format!("{}:{}", extra.display(), dir.join("bin").display());
    let shell = dir.join("login-shell");
    std::fs::write(
        &shell,
        format!("#!/bin/sh\nprintf '\\n__REX_PATH__%s__REX_END__\\n' '{login}'\n"),
    )
    .unwrap();
    std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cmd = fixture.command();
    cmd.env("SHELL", &shell);
    let mut run = Run::start(cmd);
    run.send(b"3");
    run.assert_launched(&fixture, "Gamma");
    assert!(
        run.text().contains(&format!("AGENT-PATH {login}")),
        "output {:?}",
        run.text()
    );
}

/// A fixture and a run started on it.
fn args_fixture_run() -> (Fixture, Run) {
    let fixture = Fixture::new();
    let run = Run::start(fixture.command());
    (fixture, run)
}

#[test]
fn ctrl_e_launches_with_the_typed_arguments_exactly() {
    let (fixture, mut run) = args_fixture_run();
    run.send(b"\x05");
    run.wait_for("Arguments for Alpha (empty to cancel): ");
    assert!(
        run.text()
            .contains("Hint: run alpha --help to see the options")
    );
    run.send(b"--name \"a b\" 'c d' e\\ f\r");
    let pid = run.pid();
    assert_eq!(run.exit_code(), 7, "output {:?}", run.text());
    for _ in 0..50 {
        if run.text().contains("AGENT-ARG <e f>") {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let text = run.text();
    assert!(
        text.contains(&format!("AGENT-RAN [--name a b c d e f] {pid}")),
        "{text:?}"
    );
    let arg = |a: &str| text.find(&format!("AGENT-ARG <{a}>")).unwrap_or(usize::MAX);
    assert!(arg("--name") < arg("a b") && arg("a b") < arg("c d") && arg("c d") < arg("e f"));
    assert!(text.rfind(LAUNCH_RESET).is_some(), "{text:?}");
    assert_eq!(
        std::fs::read_to_string(fixture.state_file()).unwrap(),
        "Alpha\n"
    );
}

#[test]
fn an_empty_line_cancels_and_redraws_the_list() {
    for line in [&b"\r"[..], b"  \t \r"] {
        let (fixture, mut run) = args_fixture_run();
        run.send(b"\x05");
        run.wait_for("empty to cancel");
        let seen = run.bytes_seen();
        run.send(line);
        run.wait_after(seen, "Beta");
        assert!(!fixture.state_file().exists());
        assert!(run.child.try_wait().unwrap().is_none(), "the picker quit");
        // The keys mode is back: a number key still launches.
        run.send(b"2");
        run.assert_launched(&fixture, "Beta");
    }
}

#[test]
fn ctrl_d_at_the_prompt_cancels_and_the_terminal_is_restored() {
    let (fixture, mut run) = args_fixture_run();
    run.send(b"\x05");
    run.wait_for("empty to cancel");
    let seen = run.bytes_seen();
    run.send(b"\x04");
    run.wait_after(seen, "Beta");
    assert!(!fixture.state_file().exists());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn an_unterminated_quote_shows_a_message_and_launches_nothing() {
    let (fixture, mut run) = args_fixture_run();
    run.send(b"\x05");
    run.wait_for("empty to cancel");
    run.send(b"--x 'oops\r");
    run.wait_for("Unterminated quote in the arguments.");
    assert!(!fixture.state_file().exists());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn a_resize_keeps_the_message_and_the_picker_working() {
    let (_fixture, mut run) = args_fixture_run();
    run.send(b"\x05");
    run.wait_for("empty to cancel");
    run.send(b"'oops\r");
    run.wait_for("Unterminated quote in the arguments.");
    let seen = run.bytes_seen();
    run.resize_small();
    run.wait_after(seen, "Unterminated quote");
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn ctrl_e_on_a_missing_agent_opens_the_install_menu() {
    let (fixture, mut run) = args_fixture_run();
    run.send(b"\tjjj\x05");
    run.wait_for("Install Zeta with");
    assert!(!run.text().contains("Arguments for"));
    assert!(!fixture.state_file().exists());
    run.send(&[3]);
    run.finish_restored(1);
}

#[test]
fn ctrl_c_at_the_prompt_exits_one_and_restores_the_terminal() {
    let (_fixture, mut run) = args_fixture_run();
    run.send(b"\x05");
    run.wait_for("empty to cancel");
    run.send(&[3]);
    run.finish_restored(1);
}
