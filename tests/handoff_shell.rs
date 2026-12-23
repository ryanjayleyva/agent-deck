//! Runs `agent-deck handoff` and the shell `bin/handoff` in the same fixture and compares
//! stdout, stderr, the exit code and the clipboard text. Skipped unless `AGENT_DECK_SHELL_DIR`
//! points at a checkout of the `shell-final` tag.
//!
//! The clipboard is always a fake tool in a private PATH, so a run never touches the real one.

use std::fs::{self, File};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use agent_deck::naming::{claude_folder_name, pi_folder_name};
use tempfile::TempDir;

const BASE: u64 = 1_700_000_000;
const OPENCODE_MSG: &str = "handoff: OpenCode is not supported yet\n";
const USAGE_HEAD: &str = "Print a prompt that points a new agent";

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    shell: PathBuf,
}

/// None when the shell checkout is not configured, so the test returns early.
fn fx() -> Option<Fx> {
    let shell = PathBuf::from(std::env::var_os("AGENT_DECK_SHELL_DIR")?).join("bin/handoff");
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    Some(Fx {
        _tmp: tmp,
        root,
        home,
        shell,
    })
}

impl Fx {
    fn dir(&self, rel: &str) -> PathBuf {
        let p = self.root.join(rel);
        fs::create_dir_all(&p).unwrap();
        p
    }

    /// Create a small transcript with an mtime of BASE + `secs`.
    fn put(&self, path: &Path, secs: u64) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "{}\n").unwrap();
        let f = File::options().write(true).open(path).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(BASE + secs))
            .unwrap();
        path.to_path_buf()
    }

    fn claude_dir(&self, cwd: &Path) -> PathBuf {
        self.home
            .join(".claude/projects")
            .join(claude_folder_name(cwd.to_str().unwrap()))
    }

    fn pi_dir(&self, cwd: &Path) -> PathBuf {
        self.home
            .join(".pi/agent/sessions")
            .join(pi_folder_name(cwd.to_str().unwrap()))
    }

    fn claude(&self, cwd: &Path, id: &str, secs: u64) -> PathBuf {
        self.put(&self.claude_dir(cwd).join(format!("{id}.jsonl")), secs)
    }

    fn pi(&self, cwd: &Path, id: &str, secs: u64) -> PathBuf {
        self.put(
            &self
                .pi_dir(cwd)
                .join(format!("2025-01-01T00-00-00_{id}.jsonl")),
            secs,
        )
    }
}

#[derive(Clone)]
struct Spec {
    args: Vec<String>,
    cwd: Option<PathBuf>,
    pwd: Option<String>,
    env: Vec<(&'static str, String)>,
    tools: Vec<&'static str>,
    clip_fails: bool,
}

impl Spec {
    fn new(args: &[&str]) -> Spec {
        Spec {
            args: args.iter().map(|a| a.to_string()).collect(),
            cwd: None,
            pwd: None,
            env: vec![],
            tools: vec!["pbcopy"],
            clip_fails: false,
        }
    }
    fn cwd(mut self, p: &Path) -> Spec {
        self.cwd = Some(p.to_path_buf());
        self
    }
    fn pwd(mut self, p: &Path) -> Spec {
        self.pwd = Some(p.to_str().unwrap().to_string());
        self
    }
    fn env(mut self, k: &'static str, v: impl Into<String>) -> Spec {
        self.env.push((k, v.into()));
        self
    }
    fn tools(mut self, t: &[&'static str]) -> Spec {
        self.tools = t.to_vec();
        self
    }
}

#[derive(Debug, PartialEq)]
struct Out {
    stdout: String,
    stderr: String,
    code: i32,
    clip: Option<String>,
}

/// A PATH holding only the tools the shell script needs, plus fake clipboard tools.
fn make_bin(fx: &Fx, spec: &Spec) -> PathBuf {
    let bin = fx.root.join("bin");
    let _ = fs::remove_dir_all(&bin);
    fs::create_dir_all(&bin).unwrap();
    for (name, target) in [
        ("bash", "/bin/bash"),
        ("sed", "/usr/bin/sed"),
        ("dirname", "/usr/bin/dirname"),
        ("basename", "/usr/bin/basename"),
    ] {
        symlink(target, bin.join(name)).unwrap();
    }
    for tool in &spec.tools {
        let path = bin.join(tool);
        let script = format!(
            "#!/bin/sh\nprintf '{tool}:' > \"$CLIP_FILE\"\n/bin/cat >> \"$CLIP_FILE\"\n[ -z \"$CLIP_FAIL\" ]\n"
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn run(fx: &Fx, spec: &Spec, rust: bool) -> Out {
    let bin = make_bin(fx, spec);
    let cwd = spec.cwd.clone().unwrap_or_else(|| fx.root.clone());
    let clip = fx.root.join(if rust { "clip-rust" } else { "clip-shell" });
    let _ = fs::remove_file(&clip);
    let mut cmd = if rust {
        let mut c = Command::new(env!("CARGO_BIN_EXE_agent-deck"));
        c.arg("handoff");
        c
    } else {
        let mut c = Command::new("/bin/bash");
        c.arg(&fx.shell);
        c
    };
    let pwd = spec
        .pwd
        .clone()
        .unwrap_or_else(|| cwd.to_str().unwrap().to_string());
    cmd.args(&spec.args)
        .current_dir(&cwd)
        .env_clear()
        .env("HOME", &fx.home)
        .env("PWD", pwd)
        .env("PATH", &bin)
        // The shell's folder rules count characters only in a UTF-8 locale.
        .env("LC_ALL", "en_US.UTF-8")
        .env("CLIP_FILE", &clip);
    if spec.clip_fails {
        cmd.env("CLIP_FAIL", "1");
    }
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    let out = cmd.output().unwrap();
    let root = fx.root.to_str().unwrap();
    let norm = |s: &[u8]| String::from_utf8_lossy(s).replace(root, "<T>");
    Out {
        stdout: norm(&out.stdout),
        stderr: norm(&out.stderr),
        code: out.status.code().unwrap_or(-1),
        clip: fs::read(&clip).ok().map(|b| norm(&b)),
    }
}

/// Run the shell first and check my assumption about it (`code`, and `needle` somewhere in
/// stdout or stderr), then run Rust and require identical output.
fn both(fx: &Fx, spec: &Spec, code: i32, needle: &str) -> Out {
    let sh = run(fx, spec, false);
    assert_eq!(
        sh.code, code,
        "shell exit code, args {:?}: {sh:?}",
        spec.args
    );
    assert!(
        sh.stdout.contains(needle) || sh.stderr.contains(needle),
        "shell output lacks {needle:?}, args {:?}: {sh:?}",
        spec.args
    );
    let rs = run(fx, spec, true);
    assert_eq!(rs, sh, "rust (left) vs shell (right), args {:?}", spec.args);
    sh
}

#[test]
fn usage_for_a_bad_agent() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &Spec::new(&["--agent", "bogus"]), 1, USAGE_HEAD);
    assert_eq!(o.stdout, "");
}

#[test]
fn usage_for_a_dash_first_argument() {
    let Some(fx) = fx() else { return };
    both(&fx, &Spec::new(&["-h"]), 1, USAGE_HEAD);
    both(&fx, &Spec::new(&["--help"]), 1, USAGE_HEAD);
    both(&fx, &Spec::new(&["-"]), 1, USAGE_HEAD);
}

#[test]
fn usage_for_two_positionals() {
    let Some(fx) = fx() else { return };
    both(&fx, &Spec::new(&["a", "b"]), 1, USAGE_HEAD);
    both(&fx, &Spec::new(&["--agent", "pi", "a", "b"]), 1, USAGE_HEAD);
}

#[test]
fn usage_when_agent_is_not_first() {
    let Some(fx) = fx() else { return };
    both(&fx, &Spec::new(&["x", "--agent", "pi"]), 1, USAGE_HEAD);
    both(&fx, &Spec::new(&["x", "--agent"]), 1, USAGE_HEAD);
}

#[test]
fn usage_when_agent_has_no_value() {
    let Some(fx) = fx() else { return };
    both(&fx, &Spec::new(&["--agent"]), 1, USAGE_HEAD);
    both(&fx, &Spec::new(&["--agent", ""]), 1, USAGE_HEAD);
}

#[test]
fn claude_by_id_copies_to_clipboard() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("elsewhere"), "abc-123", 10);
    let o = both(&fx, &Spec::new(&["abc-123"]), 0, "abc-123.jsonl");
    assert!(o.stderr.contains("(copied to the clipboard)"));
    assert_eq!(o.clip.unwrap(), format!("pbcopy:{}", o.stdout.trim_end()));
    both(
        &fx,
        &Spec::new(&["--agent", "claude", "abc-123"]),
        0,
        "Read ",
    );
}

#[test]
fn claude_id_found_in_first_matching_folder() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("a"), "dup", 1);
    fx.claude(&fx.dir("b"), "dup", 99);
    // A timestamp_id name is matched too.
    fx.put(&fx.home.join(".claude/projects/zzz/ts_other.jsonl"), 7);
    both(&fx, &Spec::new(&["dup"]), 0, "Read ");
    both(&fx, &Spec::new(&["other"]), 0, "ts_other.jsonl");
}

#[test]
fn claude_by_absolute_and_relative_jsonl() {
    let Some(fx) = fx() else { return };
    let t = fx.put(&fx.root.join("sub/s.jsonl"), 1);
    both(
        &fx,
        &Spec::new(&[t.to_str().unwrap()]),
        0,
        "<T>/sub/s.jsonl",
    );
    both(&fx, &Spec::new(&["sub/s.jsonl"]), 0, "<T>/sub/s.jsonl");
    both(
        &fx,
        &Spec::new(&["../sub/s.jsonl"]).cwd(&fx.dir("sub")),
        0,
        "<T>/sub/s.jsonl",
    );
    both(
        &fx,
        &Spec::new(&["s.jsonl"]).cwd(&fx.dir("sub")),
        0,
        "<T>/sub/s.jsonl",
    );
    // --agent changes nothing for a transcript file.
    both(
        &fx,
        &Spec::new(&["--agent", "pi", "sub/s.jsonl"]),
        0,
        "<T>/sub/s.jsonl",
    );
}

#[test]
fn claude_by_cwd_picks_the_newest() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("work/proj");
    fx.claude(&cwd, "old", 1);
    fx.claude(&cwd, "new", 50);
    fx.claude(&cwd, "mid", 20);
    // Not a transcript, and a dotfile transcript is skipped by the glob.
    fx.put(&fx.claude_dir(&cwd).join("notes.txt"), 500);
    fx.put(&fx.claude_dir(&cwd).join(".hidden.jsonl"), 600);
    let o = both(&fx, &Spec::new(&[]).cwd(&cwd), 0, "new.jsonl");
    assert!(!o.stdout.contains("hidden"));
}

#[test]
fn equal_mtimes_keep_the_first_in_glob_order() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("tie");
    fx.claude(&cwd, "b", 30);
    fx.claude(&cwd, "a", 30);
    fx.claude(&cwd, "c", 30);
    both(&fx, &Spec::new(&[]).cwd(&cwd), 0, "/a.jsonl");
}

#[test]
fn session_id_variable_is_used_without_an_argument() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("proj");
    fx.claude(&cwd, "newest", 90);
    fx.claude(&fx.dir("other"), "from-env", 1);
    let spec = |a: &[&str], v: &str| Spec::new(a).cwd(&cwd).env("CLAUDE_CODE_SESSION_ID", v);
    both(&fx, &spec(&[], "from-env"), 0, "from-env.jsonl");
    // An argument wins over it, and an empty value is ignored.
    both(&fx, &spec(&["newest"], "from-env"), 0, "newest.jsonl");
    both(&fx, &spec(&[], ""), 0, "newest.jsonl");
    // A variable naming a missing session fails; it does not fall back to the directory.
    both(
        &fx,
        &spec(&[], "gone"),
        1,
        "no Claude Code session with id gone",
    );
}

#[test]
fn session_id_variable_is_ignored_for_pi() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("proj");
    fx.claude(&cwd, "c1", 1);
    let spec = Spec::new(&["--agent", "pi"])
        .cwd(&cwd)
        .env("CLAUDE_CODE_SESSION_ID", "c1");
    both(&fx, &spec, 1, "no Pi session found for");
}

#[test]
fn id_with_a_slash_is_rejected() {
    let Some(fx) = fx() else { return };
    both(
        &fx,
        &Spec::new(&["../x"]),
        1,
        "handoff: not a session id: ../x",
    );
    both(&fx, &Spec::new(&["a/b"]), 1, "not a session id");
    both(
        &fx,
        &Spec::new(&["/nope/x.jsonl"]),
        1,
        "not a session id: /nope/x.jsonl",
    );
    both(
        &fx,
        &Spec::new(&["--agent", "pi", "a/b"]),
        1,
        "not a session id",
    );
}

#[test]
fn missing_id_and_missing_files() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("p"), "real", 1);
    both(
        &fx,
        &Spec::new(&["nope"]),
        1,
        "handoff: no Claude Code session with id nope",
    );
    // A missing .jsonl without a slash is looked up as an id; so is an existing non-jsonl file.
    both(
        &fx,
        &Spec::new(&["nope.jsonl"]),
        1,
        "no Claude Code session with id nope.jsonl",
    );
    fs::write(fx.root.join("notes.txt"), "x").unwrap();
    both(
        &fx,
        &Spec::new(&["notes.txt"]),
        1,
        "no Claude Code session with id notes.txt",
    );
    let cwd = fx.dir("nothing here");
    both(
        &fx,
        &Spec::new(&[]).cwd(&cwd),
        1,
        "no Claude Code session found for <T>/nothing here",
    );
}

#[test]
fn claude_cwd_with_dots_and_spaces() {
    let Some(fx) = fx() else { return };
    for name in ["my.app", "my app", "a..b  c.d"] {
        let cwd = fx.dir(&format!("odd/{name}"));
        fx.claude(&cwd, "s", 5);
        let o = both(&fx, &Spec::new(&[]).cwd(&cwd), 0, "s.jsonl");
        assert!(o.clip.is_some());
    }
}

/// The shell cannot be the oracle here: bash 3.2 keeps "\u{e9}" under `[^a-zA-Z0-9]` in a UTF-8
/// locale and dashes every byte in the C locale, while Claude Code (and `claude_folder_name`)
/// use one dash per character. So only the Rust side is checked, against that rule.
#[test]
fn claude_cwd_with_non_ascii_rust_only() {
    let Some(fx) = fx() else { return };
    for name in ["r\u{e9}sum\u{e9} \u{65e5}\u{672c}\u{8a9e}.v2", "e\u{301}x"] {
        let cwd = fx.dir(&format!("odd/{name}"));
        fx.claude(&cwd, "s", 5);
        let o = run(&fx, &Spec::new(&[]).cwd(&cwd), true);
        assert_eq!(o.code, 0, "{o:?}");
        assert!(o.stdout.contains("/s.jsonl"), "{o:?}");
    }
}

#[test]
fn transcript_path_with_a_space_is_quoted() {
    let Some(fx) = fx() else { return };
    let t = fx.put(&fx.root.join("with space/s.jsonl"), 1);
    let want = "Read \"<T>/with space/s.jsonl\" for context on the previous task.";
    let o = both(&fx, &Spec::new(&[t.to_str().unwrap()]), 0, want);
    assert_eq!(o.clip.unwrap(), format!("pbcopy:{want}"));
    // A project folder reached through a cwd with a space still quotes nothing extra.
    let cwd = fx.dir("sp ace");
    fx.claude(&cwd, "x", 1);
    both(&fx, &Spec::new(&["x"]).cwd(&cwd), 0, "Read ");
}

#[test]
fn symlinked_cwd_uses_logical_then_physical_path() {
    let Some(fx) = fx() else { return };
    let real = fx.dir("real");
    let link = fx.root.join("link");
    symlink(&real, &link).unwrap();
    // Session stored under the physical folder: found through the pwd -P fallback.
    fx.claude(&real, "phys", 1);
    both(&fx, &Spec::new(&[]).cwd(&link).pwd(&link), 0, "phys.jsonl");
    // Session stored under the logical folder wins over the physical one.
    fx.claude(&link, "logical", 1);
    both(
        &fx,
        &Spec::new(&[]).cwd(&link).pwd(&link),
        0,
        "logical.jsonl",
    );
    // A transcript path through a symlinked directory is resolved.
    fx.put(&real.join("t.jsonl"), 1);
    both(&fx, &Spec::new(&["link/t.jsonl"]), 0, "<T>/real/t.jsonl");
    // A PWD that does not name the real directory falls back to pwd -P.
    let stale = fx.root.join("stale");
    both(&fx, &Spec::new(&[]).cwd(&real).pwd(&stale), 0, "phys.jsonl");
}

#[test]
fn pi_by_id() {
    let Some(fx) = fx() else { return };
    fx.pi(&fx.dir("proj"), "p-1", 3);
    let o = both(&fx, &Spec::new(&["--agent", "pi", "p-1"]), 0, "_p-1.jsonl");
    assert!(o.stderr.contains("copied"));
    // The Claude Code root is a different folder.
    both(
        &fx,
        &Spec::new(&["p-1"]),
        1,
        "no Claude Code session with id p-1",
    );
}

#[test]
fn pi_by_cwd() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("pi proj/v1.2");
    fx.pi(&cwd, "old", 1);
    fx.pi(&cwd, "zzz", 40);
    fx.pi(&fx.dir("other"), "elsewhere", 99);
    both(
        &fx,
        &Spec::new(&["--agent", "pi"]).cwd(&cwd),
        0,
        "_zzz.jsonl",
    );
}

#[test]
fn pi_missing() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("proj");
    both(
        &fx,
        &Spec::new(&["--agent", "pi", "nope"]),
        1,
        "handoff: no Pi session with id nope",
    );
    both(
        &fx,
        &Spec::new(&["--agent", "pi"]).cwd(&cwd),
        1,
        "handoff: no Pi session found for <T>/proj",
    );
}

#[test]
fn opencode_accepts_a_jsonl_file() {
    let Some(fx) = fx() else { return };
    let t = fx.put(&fx.root.join("oc.jsonl"), 1);
    both(
        &fx,
        &Spec::new(&["--agent", "opencode", t.to_str().unwrap()]),
        0,
        "<T>/oc.jsonl",
    );
    both(
        &fx,
        &Spec::new(&["--agent", "opencode", "oc.jsonl"]),
        0,
        "<T>/oc.jsonl",
    );
}

#[test]
fn opencode_lookup_is_not_supported_yet() {
    let Some(fx) = fx() else { return };
    // The shell would run opencode-export here, so only the Rust side is checked.
    for args in [
        &["--agent", "opencode", "ses_123"][..],
        &["--agent", "opencode"][..],
    ] {
        let o = run(&fx, &Spec::new(args), true);
        assert_eq!(o.stdout, "");
        assert_eq!(o.stderr, OPENCODE_MSG);
        assert_eq!(o.code, 1);
        assert_eq!(o.clip, None);
    }
}

#[test]
fn claude_config_dir_empty_is_unset_and_custom_is_used() {
    let Some(fx) = fx() else { return };
    let cwd = fx.dir("proj");
    fx.claude(&cwd, "home-one", 1);
    both(
        &fx,
        &Spec::new(&["home-one"]).env("CLAUDE_CONFIG_DIR", ""),
        0,
        "home-one.jsonl",
    );

    let custom = fx.dir("custom cfg");
    let folder = claude_folder_name(cwd.to_str().unwrap());
    fx.put(&custom.join("projects").join(folder).join("cust.jsonl"), 5);
    let spec = |a: &[&str]| {
        Spec::new(a)
            .cwd(&cwd)
            .env("CLAUDE_CONFIG_DIR", custom.to_str().unwrap())
    };
    let o = both(&fx, &spec(&["cust"]), 0, "cust.jsonl");
    assert!(o.stdout.contains("\"<T>/custom cfg/projects/"));
    both(&fx, &spec(&[]), 0, "cust.jsonl");
    // The default home folder is not searched when the variable is set.
    both(
        &fx,
        &spec(&["home-one"]),
        1,
        "no Claude Code session with id home-one",
    );
    // Pi ignores CLAUDE_CONFIG_DIR.
    fx.pi(&cwd, "pp", 1);
    both(&fx, &spec(&["--agent", "pi", "pp"]), 0, "_pp.jsonl");
}

#[test]
fn dotfile_project_folders_are_ignored_by_the_id_glob() {
    let Some(fx) = fx() else { return };
    fx.put(&fx.home.join(".claude/projects/.hidden/ghost.jsonl"), 1);
    fx.put(&fx.home.join(".claude/projects/.hidden/ts_ghost2.jsonl"), 1);
    both(
        &fx,
        &Spec::new(&["ghost"]),
        1,
        "no Claude Code session with id ghost",
    );
    both(
        &fx,
        &Spec::new(&["ghost2"]),
        1,
        "no Claude Code session with id ghost2",
    );
    // A directory named like a transcript is not a file.
    fs::create_dir_all(fx.home.join(".claude/projects/dir/isdir.jsonl")).unwrap();
    both(
        &fx,
        &Spec::new(&["isdir"]),
        1,
        "no Claude Code session with id isdir",
    );
    // A visible folder next to the hidden one is found.
    fx.put(&fx.home.join(".claude/projects/vis/ghost.jsonl"), 1);
    both(&fx, &Spec::new(&["ghost"]), 0, "vis/ghost.jsonl");
}

#[test]
fn clipboard_tool_chain() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("p"), "s", 1);
    for (tools, first) in [
        (&["xsel", "wl-copy", "pbcopy"][..], "pbcopy:"),
        (&["xsel", "xclip", "wl-copy"][..], "wl-copy:"),
        (&["xsel", "xclip"][..], "xclip:"),
        (&["xsel"][..], "xsel:"),
    ] {
        let o = both(&fx, &Spec::new(&["s"]).tools(tools), 0, "copied");
        assert!(o.clip.unwrap().starts_with(first));
    }
}

#[test]
fn no_clipboard_tool_prints_nothing_extra() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("p"), "s", 1);
    let o = both(&fx, &Spec::new(&["s"]).tools(&[]), 0, "Read ");
    assert_eq!(o.stderr, "");
    assert_eq!(o.clip, None);
}

#[test]
fn failing_clipboard_tool_prints_no_copied_line() {
    let Some(fx) = fx() else { return };
    fx.claude(&fx.dir("p"), "s", 1);
    let mut spec = Spec::new(&["s"]);
    spec.clip_fails = true;
    let o = both(&fx, &spec, 0, "Read ");
    assert_eq!(o.stderr, "");
    assert!(o.clip.is_some());
}
