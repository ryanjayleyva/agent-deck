//! The script in `integrations/launcher.lua` that Rex and WezTerm both run to start
//! agent-deck. The test takes the script text out of the Lua file and runs it with
//! `sh`, so it is the very text the terminals run and no Lua is needed.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

/// The text between `M.script = [[` and the closing `]]`.
fn script() -> String {
    let lua = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/integrations/launcher.lua"
    ))
    .unwrap();
    let start = lua.find("M.script = [[\n").expect("script start") + "M.script = [[\n".len();
    let end = start + lua[start..].find("]]").expect("script end");
    lua[start..end].to_string()
}

/// A stub `agent-deck` that says which one it is and the arguments it got.
fn stub(path: &Path, label: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let body = format!(
        "#!/bin/sh\nprintf 'RAN {label}'\nfor a in \"$@\"; do printf ' [%s]' \"$a\"; done\n"
    );
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Setup {
    dir: tempfile::TempDir,
}

impl Setup {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }

    /// The repo root the script is given, with a space in it on purpose.
    fn repo(&self) -> PathBuf {
        self.dir.path().join("my repo")
    }

    fn command(&self, bin: &str, path: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", &script(), "sh", bin])
            .arg(self.repo())
            .args(args)
            .env_clear()
            .env("PATH", path)
            .env("HOME", self.home())
            .env("HOMEBREW_PREFIX", self.dir.path().join("brew"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    /// Run with Enter already typed, so a pause for Enter ends at once.
    fn run(&self, mut cmd: Command) -> Output {
        let mut child = cmd.spawn().unwrap();
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
        child.wait_with_output().unwrap()
    }
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn the_given_binary_runs_with_every_argument_intact() {
    let s = Setup::new();
    let bin = s.dir.path().join("bin dir/agent-deck");
    stub(&bin, "given");
    let out = s.run(s.command(
        bin.to_str().unwrap(),
        "/usr/bin:/bin",
        &["pick", "--config", "/a b/agents.conf", "it's \"quoted\""],
    ));
    assert_eq!(
        text(&out),
        "RAN given [pick] [--config] [/a b/agents.conf] [it's \"quoted\"]"
    );
    assert!(out.status.success());
}

#[test]
fn a_binary_that_is_not_executable_is_named_and_not_run() {
    let s = Setup::new();
    let bin = s.dir.path().join("agent-deck");
    std::fs::write(&bin, "#!/bin/sh\nprintf RAN\n").unwrap();
    let out = s.run(s.command(bin.to_str().unwrap(), "/usr/bin:/bin", &["pick"]));
    let shown = text(&out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        shown.contains(&format!("(not executable: {})", bin.display())),
        "{shown}"
    );
    assert!(!shown.contains("RAN"), "{shown}");
}

#[test]
fn a_folder_given_as_the_binary_is_not_run() {
    let s = Setup::new();
    let folder = s.dir.path().join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    let out = s.run(s.command(folder.to_str().unwrap(), "/usr/bin:/bin", &["pick"]));
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).contains("(not executable:"), "{}", text(&out));
}

#[test]
fn without_a_binary_it_looks_on_path_then_brew_then_cargo_then_beside_then_the_repo_build() {
    let s = Setup::new();
    let on_path = s.dir.path().join("onpath/agent-deck");
    let brew = s.dir.path().join("brew/bin/agent-deck");
    let cargo = s.home().join(".cargo/bin/agent-deck");
    let beside = s.repo().join("agent-deck");
    let release = s.repo().join("target/release/agent-deck");
    stub(&on_path, "path");
    stub(&brew, "brew");
    stub(&cargo, "cargo");
    stub(&beside, "beside");
    stub(&release, "release");
    let path = format!("{}:/usr/bin:/bin", on_path.parent().unwrap().display());
    assert_eq!(
        text(&s.run(s.command("", &path, &["pick"]))),
        "RAN path [pick]"
    );
    std::fs::remove_file(&on_path).unwrap();
    assert_eq!(
        text(&s.run(s.command("", &path, &["pick"]))),
        "RAN brew [pick]"
    );
    std::fs::remove_file(&brew).unwrap();
    assert_eq!(
        text(&s.run(s.command("", &path, &["pick"]))),
        "RAN cargo [pick]"
    );
    std::fs::remove_file(&cargo).unwrap();
    assert_eq!(
        text(&s.run(s.command("", &path, &["pick"]))),
        "RAN beside [pick]"
    );
    std::fs::remove_file(&beside).unwrap();
    assert_eq!(
        text(&s.run(s.command("", &path, &["pick"]))),
        "RAN release [pick]"
    );
}

#[test]
fn cargo_home_replaces_the_default_cargo_folder() {
    let s = Setup::new();
    stub(&s.home().join(".cargo/bin/agent-deck"), "home cargo");
    let elsewhere = s.dir.path().join("elsewhere");
    stub(&elsewhere.join("bin/agent-deck"), "cargo home");
    let mut cmd = s.command("", "/usr/bin:/bin", &["sessions"]);
    cmd.env("CARGO_HOME", &elsewhere);
    assert_eq!(text(&s.run(cmd)), "RAN cargo home [sessions]");
}

#[test]
fn when_nothing_is_found_it_says_how_to_install_and_exits_one() {
    let s = Setup::new();
    let out = s.run(s.command("", "/usr/bin:/bin", &["pick"]));
    let shown = text(&out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        shown.contains("The agent-deck binary was not found."),
        "{shown}"
    );
    assert!(
        shown.contains("brew install ryanjayleyva/tap/agent-deck"),
        "{shown}"
    );
    assert!(
        shown.contains("https://github.com/ryanjayleyva/agent-deck/releases"),
        "{shown}"
    );
    assert!(shown.contains("Press enter to close."), "{shown}");
    assert!(!shown.contains("not executable"), "{shown}");
}

#[test]
fn it_waits_for_enter_before_closing() {
    let s = Setup::new();
    let mut child = s.command("", "/usr/bin:/bin", &["pick"]).spawn().unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(
        child.try_wait().unwrap().is_none(),
        "it closed without Enter"
    );
    child.stdin.take().unwrap().write_all(b"\n").unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(1));
}
