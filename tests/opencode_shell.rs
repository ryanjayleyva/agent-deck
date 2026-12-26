//! Runs `agent-deck export` and the shell `bin/opencode-export` against the same fixture
//! database and compares stdout, stderr, the exit code, the written files (content and mode)
//! and the cache folder mode. Skipped unless `AGENT_DECK_SHELL_DIR` points at a checkout of
//! the `shell-final` tag. The fixture database is built with the sqlite3 CLI; the user's real
//! OpenCode database is never touched.
//!
//! Decided differences are applied to the shell side only: the cache segment
//! `rex-agent-launcher` becomes `agent-deck`, and the usage text gets its three edits.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tempfile::TempDir;

const WIDE_PATH: &str = "/opt/homebrew/bin:/usr/bin:/bin";
const USAGE_HEAD: &str = "Usage: agent-deck export SESSION-ID";

struct Fx {
    _tmp: TempDir,
    root: PathBuf,
    home: PathBuf,
    shell: PathBuf,
}

/// None when the shell checkout is not configured, so the test returns early.
fn fx() -> Option<Fx> {
    let shell = common::shell_dir()?.join("bin/opencode-export");
    let tmp = TempDir::new().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    // Holds only sed, which the shell's usage text needs, and no sqlite3 or jq.
    fs::create_dir_all(root.join("empty")).unwrap();
    symlink("/usr/bin/sed", root.join("empty/sed")).unwrap();
    let fx = Fx {
        _tmp: tmp,
        root,
        home,
        shell,
    };
    sqlite(&fx.root.join("opencode.db"), &fixture_sql(&fx.root));
    Some(fx)
}

fn sqlite(db: &Path, sql: &str) {
    fs::create_dir_all(db.parent().unwrap()).unwrap();
    let mut child = Command::new("sqlite3")
        .arg(db)
        .env("PATH", WIDE_PATH)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), sql.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "sqlite3 fixture failed");
}

/// Modeled on the shell test's database, with more awkward rows.
fn fixture_sql(root: &Path) -> String {
    let r = root.to_str().unwrap().replace('\'', "''");
    format!(
        r#"
create table session_v2 (id text primary key, parent_id text, directory text,
  title text, time_updated integer);
create table session_message (id text primary key, session_id text, type text,
  seq integer, data text);
create table session_part (message_id text, session_id text, ordinal integer,
  type text, data text);
insert into session_v2 values
  ('ses_old', null, '/work/it''s', 'Old', 1000),
  ('ses_new', null, '/work/it''s', 'New', 2000),
  ('ses_sub', 'ses_new', '/work/it''s', 'Subagent', 3000),
  ('ses_subonly', 'ses_new', '/work/only-sub', 'Only a subagent', 3500),
  ('ses-dash_9', null, '/work/dash', 'Dash "quoted" \ title', 100),
  ('ses_proj_old', null, '{r}/work/proj', 'Proj old', 4000),
  ('ses_proj', null, '{r}/work/proj', 'Proj', 5000),
  ('ses_real', null, '{r}/real', 'Real dir', 6000),
  ('ses_nulls', null, null, null, 7000),
  ('ses_nodir', null, '/work/nodir', null, 7100),
  ('ses_empty', null, '/work/empty', 'No messages', 7200),
  ('ses_textless', null, '/work/textless', 'Nothing to say', 7300),
  ('ses_odd', null, '/work/odd', 'Odd text', 7400),
  ('ses_long', null, '/work/long', 'Long', 7500),
  ('ses_utf', null, '/work/caf'||char(233)||' '||char(128512), 'T'||char(233)||'st '||char(8232)||char(127), 7600);
insert into session_message values
  ('m4', 'ses_new', 'assistant', 4, '{{"content":[]}}'),
  ('m1', 'ses_new', 'user', 1, '{{"text":"fix the bug"}}'),
  ('m3', 'ses_new', 'idle', 3, '{{}}'),
  ('m2', 'ses_new', 'assistant', 2, '{{"content":[]}}'),
  ('m5', 'ses_new', 'user', 5, '{{"text":""}}'),
  ('m6', 'ses_new', 'user', 6, '{{"nothing":1}}'),
  ('m7', 'ses_new', 'assistant', 7, '{{}}'),
  ('m8', 'ses_new', 'user', 8, '{{"text":"last one"}}'),
  ('m9', 'ses_new', 'summary', 9, '{{"text":"not a chat message"}}'),
  ('s1', 'ses_sub', 'user', 1, '{{"text":"subagent work"}}'),
  ('o1', 'ses_old', 'user', 1, '{{"text":"old session"}}'),
  ('p1', 'ses_proj', 'user', 1, '{{"text":"project question"}}'),
  ('p2', 'ses_proj', 'assistant', 2, '{{}}'),
  ('r1', 'ses_real', 'user', 1, '{{"text":"real dir question"}}'),
  ('n1', 'ses_nulls', 'user', 1, '{{"text":"no dir, no title"}}'),
  ('d1', 'ses-dash_9', 'user', 1, '{{"text":"dash id"}}'),
  ('t1', 'ses_textless', 'assistant', 1, '{{}}'),
  ('t2', 'ses_textless', 'user', 2, '{{"text":null}}'),
  ('x1', 'ses_odd', 'user', 1, '{{"text":"tab\there\nnewline \"q\" back\\slash /slash"}}'),
  ('x2', 'ses_odd', 'user', 2, '{{"text":"escaped \u007f \u2028 \u2029 \u0001 \u001f \u00e9 \ud83d\ude00"}}'),
  ('x3', 'ses_odd', 'user', 3, '{{"text":"raw ' || char(127) || ' ' || char(8232) || ' ' || char(8233) || ' ' || char(9) || ' ' || char(128512) || ' ' || char(233) || ' </script> & < > ~"}}'),
  ('x4', 'ses_odd', 'user', 4, '{{"text":"lone \ud800 end"}}'),
  ('x5', 'ses_odd', 'user', 5, '{{"text":"lone low \udc00 end"}}'),
  ('x6', 'ses_odd', 'assistant', 6, '{{}}'),
  ('x7', 'ses_odd', 'user', 7, '{{"text":"nul \u0000 inside"}}'),
  ('l1', 'ses_long', 'user', 1, json_object('text', 'x' || replace(hex(zeroblob(50000)), '00', 'a"')));
insert into session_part values
  ('m2', 'ses_new', 2, 'text', '{{"text":"world"}}'),
  ('m2', 'ses_new', 0, 'reasoning', '{{"text":"thinking"}}'),
  ('m2', 'ses_new', 1, 'text', '{{"text":"hello "}}'),
  ('m2', 'ses_new', 3, 'tool', '{{"text":"tool output"}}'),
  ('m4', 'ses_new', 0, 'reasoning', '{{"text":"only thinking"}}'),
  ('m4', 'ses_new', 1, 'tool', '{{"text":"only a tool"}}'),
  ('m7', 'ses_new', 0, 'text', '{{"text":""}}'),
  ('p2', 'ses_proj', 1, 'text', '{{"text":"project answer"}}'),
  ('t1', 'ses_textless', 0, 'text', '{{"other":1}}'),
  ('x6', 'ses_odd', 1, 'text', '{{"text":"part two \u2028"}}'),
  ('x6', 'ses_odd', 0, 'text', '{{"text":"part one \u007f"}}');
"#
    )
}

#[derive(Clone)]
enum Pre {
    Nothing,
    /// A cache folder that exists with mode 0755 and holds a longer file with mode 0644.
    LooseOldFile,
}

#[derive(Clone)]
struct Spec {
    args: Vec<String>,
    env: BTreeMap<&'static str, Option<String>>,
    pre: Pre,
}

impl Spec {
    fn new(args: &[&str]) -> Spec {
        let mut env = BTreeMap::new();
        env.insert("OPENCODE_DB", Some("<T>/opencode.db".to_string()));
        env.insert("XDG_CACHE_HOME", Some("<T>/xcache".to_string()));
        env.insert("PATH", Some(WIDE_PATH.to_string()));
        Spec {
            args: args.iter().map(|a| a.to_string()).collect(),
            env,
            pre: Pre::Nothing,
        }
    }
    fn set(mut self, k: &'static str, v: &str) -> Spec {
        self.env.insert(k, Some(v.to_string()));
        self
    }
    fn unset(mut self, k: &'static str) -> Spec {
        self.env.insert(k, None);
        self
    }
    fn pre(mut self, p: Pre) -> Spec {
        self.pre = p;
        self
    }
}

#[derive(Debug, PartialEq)]
struct Out {
    stdout: String,
    stderr: String,
    code: i32,
    /// Mode bits of the opencode cache folder, if it exists.
    dir_mode: Option<u32>,
    /// (file name, mode bits, content) of everything in the cache folder.
    files: Vec<(String, u32, String)>,
}

/// The decided edits to the shell's usage text.
fn usage_edits(s: &str) -> String {
    s.replace("rex-agent-launcher", "agent-deck")
        .replace(
            "so\nbin/handoff and session-browser can point another agent at it. OpenCode keeps\nsessions in a SQLite database, not in files an agent can be told to read.",
            "so\n`agent-deck handoff` and `agent-deck sessions` can point another agent at it.\nOpenCode keeps sessions in a SQLite database, not in files an agent can be told\nto read.",
        )
        .replace(
            "Usage: opencode-export SESSION-ID\n       opencode-export --directory",
            "Usage: agent-deck export SESSION-ID\n       agent-deck export --directory",
        )
        .replace("Needs sqlite3 and jq.", "Needs sqlite3.")
        .replace(
            "1  missing database, sqlite3 or jq, no such session, or bad arguments",
            "1  missing database or sqlite3, no such session, or bad arguments",
        )
}

fn run(fx: &Fx, spec: &Spec, rust: bool) -> Out {
    let root = fx.root.to_str().unwrap();
    let sub = |s: &str| s.replace("<T>", root);
    let env: BTreeMap<_, _> = spec
        .env
        .iter()
        .map(|(k, v)| (*k, v.as_ref().map(|v| sub(v))))
        .collect();
    let base = match env.get("XDG_CACHE_HOME") {
        Some(Some(v)) if !v.is_empty() => PathBuf::from(v),
        _ => fx.home.join(".cache"),
    };
    // A clean slate for each run, and the shell and Rust never see each other's output.
    // Only the two program folders go, so a symlinked cache base survives.
    for b in [&base, &fx.home.join(".cache"), &fx.root.join("xcache")] {
        for segment in ["agent-deck", "rex-agent-launcher"] {
            let _ = fs::remove_dir_all(b.join(segment));
        }
    }
    let segment = if rust {
        "agent-deck"
    } else {
        "rex-agent-launcher"
    };
    let cache = base.join(segment).join("opencode");
    if let Pre::LooseOldFile = spec.pre {
        fs::create_dir_all(&cache).unwrap();
        fs::set_permissions(&cache, fs::Permissions::from_mode(0o755)).unwrap();
        let old = cache.join("ses_new.jsonl");
        fs::write(
            &old,
            "old line that is much longer than any new line\n".repeat(200),
        )
        .unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o644)).unwrap();
    }
    let mut cmd = if rust {
        let mut c = Command::new(env!("CARGO_BIN_EXE_agent-deck"));
        c.arg("export");
        c
    } else {
        let mut c = Command::new("/bin/bash");
        c.arg(&fx.shell);
        c
    };
    cmd.args(&spec.args)
        .current_dir(&fx.root)
        .env_clear()
        .env("HOME", &fx.home)
        .env("LC_ALL", "en_US.UTF-8");
    for (k, v) in &env {
        if let Some(v) = v {
            cmd.env(k, v);
        }
    }
    let out = cmd.output().unwrap();
    let norm = |s: &[u8]| {
        // jq makes one U+FFFD per bad sequence and Rust one per bad byte, so runs of
        // them are collapsed on both sides.
        let mut s = String::from_utf8_lossy(s).replace(root, "<T>");
        while s.contains("\u{FFFD}\u{FFFD}") {
            s = s.replace("\u{FFFD}\u{FFFD}", "\u{FFFD}");
        }
        if rust {
            s
        } else {
            common::shell_messages_as_ours(&s)
                .replace("/rex-agent-launcher/opencode", "/agent-deck/opencode")
        }
    };
    let mut files = vec![];
    if let Ok(rd) = fs::read_dir(&cache) {
        for e in rd.flatten() {
            let mode = e.metadata().unwrap().permissions().mode() & 0o7777;
            files.push((
                e.file_name().to_string_lossy().into_owned(),
                mode,
                norm(&fs::read(e.path()).unwrap()),
            ));
        }
    }
    files.sort();
    Out {
        stdout: norm(&out.stdout),
        stderr: norm(&out.stderr),
        code: out.status.code().unwrap_or(-1),
        dir_mode: fs::metadata(&cache)
            .ok()
            .map(|m| m.permissions().mode() & 0o7777),
        files,
    }
}

/// Run the shell, check my assumption about it, then run Rust and require identical results.
/// With `usage`, the shell's stderr gets the three decided edits first.
fn check(fx: &Fx, spec: &Spec, code: i32, needle: &str, usage: bool) -> Out {
    let mut sh = run(fx, spec, false);
    if usage {
        sh.stderr = usage_edits(&sh.stderr);
    }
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

fn both(fx: &Fx, spec: &Spec, code: i32, needle: &str) -> Out {
    check(fx, spec, code, needle, false)
}

fn exp(args: &[&str]) -> Spec {
    Spec::new(args)
}

#[test]
fn usage_errors() {
    let Some(fx) = fx() else { return };
    for args in [
        &[][..],
        &["--directory"][..],
        &["-x"][..],
        &["-"][..],
        &["a", "b", "c"][..],
        &["a", "b"][..],
        &["--directory", "a", "b"][..],
        &["--dir", "x"][..],
    ] {
        let o = check(&fx, &exp(args), 1, USAGE_HEAD, true);
        assert_eq!(o.stdout, "");
        assert!(o.files.is_empty());
    }
}

/// A decided difference: `--help` is a request, so the usage goes to stdout and the exit
/// code is 0, where the shell treats it as a bad argument and prints to stderr.
#[test]
fn help_prints_the_usage_and_exits_zero() {
    let Some(fx) = fx() else { return };
    for flag in ["-h", "--help"] {
        let spec = exp(&[flag]);
        let sh = run(&fx, &spec, false);
        let shell_usage = usage_edits(&sh.stderr);
        // The shell only knows --help as a bad option; -h is the same to it.
        assert_eq!(sh.code, 1);
        assert!(shell_usage.contains(USAGE_HEAD), "{sh:?}");
        let rs = run(&fx, &spec, true);
        assert_eq!(rs.code, 0, "{rs:?}");
        assert_eq!(rs.stdout.trim_end(), shell_usage.trim_end());
        assert_eq!(rs.stderr, "");
        assert!(rs.files.is_empty());
    }
}

#[test]
fn usage_comes_before_every_other_check() {
    let Some(fx) = fx() else { return };
    let spec = exp(&[])
        .set("PATH", "<T>/empty")
        .set("OPENCODE_DB", "<T>/nope.db");
    check(&fx, &spec, 1, USAGE_HEAD, true);
}

#[test]
fn missing_database() {
    let Some(fx) = fx() else { return };
    let spec = |a: &[&str]| exp(a).set("OPENCODE_DB", "<T>/nope/missing.db");
    both(
        &fx,
        &spec(&["ses_new"]),
        1,
        "agent-deck export: no OpenCode database at <T>/nope/missing.db",
    );
    both(
        &fx,
        &spec(&["--directory", "/x"]),
        1,
        "no OpenCode database at",
    );
    // A directory is not a database file.
    both(
        &fx,
        &exp(&["ses_new"]).set("OPENCODE_DB", "<T>/home"),
        1,
        "no OpenCode database at <T>/home",
    );
}

#[test]
fn missing_sqlite3() {
    let Some(fx) = fx() else { return };
    let spec = |a: &[&str]| exp(a).set("PATH", "<T>/empty");
    both(
        &fx,
        &spec(&["ses_new"]),
        1,
        "agent-deck export: sqlite3 is not installed",
    );
    both(
        &fx,
        &spec(&["--directory", "/work/it's"]),
        1,
        "sqlite3 is not installed",
    );
    // sqlite3 is checked before the database and before the id.
    let s = spec(&["bad id"]).set("OPENCODE_DB", "<T>/nope.db");
    both(&fx, &s, 1, "sqlite3 is not installed");
}

#[test]
fn database_is_checked_before_the_id_charset() {
    let Some(fx) = fx() else { return };
    let s = exp(&["bad id"]).set("OPENCODE_DB", "<T>/nope.db");
    both(&fx, &s, 1, "no OpenCode database at <T>/nope.db");
}

#[test]
fn invalid_id_characters() {
    let Some(fx) = fx() else { return };
    for id in [
        "x'; drop table session_v2",
        "ses new",
        "a/b",
        "../ses_new",
        "caf\u{e9}",
        "ses_\u{65e5}",
        "ses_new\n",
        "ses_new.jsonl",
        "a;b",
        "a\"b",
        "%",
        "ses_new ",
    ] {
        let o = both(&fx, &exp(&[id]), 1, "agent-deck export: not a session id: ");
        assert!(o.files.is_empty(), "no file for {id:?}");
        assert_eq!(o.dir_mode, None, "no folder for {id:?}");
    }
}

#[test]
fn empty_id_argument() {
    let Some(fx) = fx() else { return };
    // The shell fails by accident ("directory: unbound variable") and names its own
    // script path, so only the exit code is compared.
    let sh = run(&fx, &exp(&[""]), false);
    let rs = run(&fx, &exp(&[""]), true);
    assert_eq!((sh.code, rs.code), (1, 1));
    assert_eq!(rs.stderr, "agent-deck export: not a session id: \n");
    assert!(rs.files.is_empty());
}

#[test]
fn unknown_id() {
    let Some(fx) = fx() else { return };
    let o = both(
        &fx,
        &exp(&["ses_missing"]),
        1,
        "agent-deck export: no OpenCode session with id ses_missing",
    );
    assert_eq!(o.dir_mode, None, "nothing is created for a missing session");
    // Ids are case sensitive.
    both(
        &fx,
        &exp(&["SES_NEW"]),
        1,
        "no OpenCode session with id SES_NEW",
    );
}

#[test]
fn export_by_id() {
    let Some(fx) = fx() else { return };
    let o = both(
        &fx,
        &exp(&["ses_new"]),
        0,
        "<T>/xcache/agent-deck/opencode/ses_new.jsonl",
    );
    assert_eq!(o.dir_mode, Some(0o700));
    assert_eq!(o.files.len(), 1);
    assert_eq!(o.files[0].1, 0o600);
    // The printed path is the real path of the folder.
    assert_eq!(o.stdout, "<T>/xcache/agent-deck/opencode/ses_new.jsonl\n");
    assert_eq!(o.stderr, "");
    let body = &o.files[0].2;
    assert!(
        body.starts_with("{\"type\":\"session\",\"id\":\"ses_new\""),
        "{body}"
    );
    assert!(body.contains("hello world"), "{body}");
    assert!(
        !body.contains("thinking") && !body.contains("tool output"),
        "{body}"
    );
}

#[test]
fn export_by_id_with_dash_and_underscore() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &exp(&["ses-dash_9"]), 0, "ses-dash_9.jsonl");
    assert!(
        o.files[0]
            .2
            .contains(r#""title":"Dash \"quoted\" \\ title""#),
        "{o:?}"
    );
}

#[test]
fn export_by_directory_picks_the_newest_top_level() {
    let Some(fx) = fx() else { return };
    let o = both(
        &fx,
        &exp(&["--directory", "/work/it's"]),
        0,
        "ses_new.jsonl",
    );
    assert!(!o.files[0].2.contains("subagent work"));
    both(
        &fx,
        &exp(&[
            "--directory",
            "<T>/work/proj"
                .replace("<T>", fx.root.to_str().unwrap())
                .as_str(),
        ]),
        0,
        "ses_proj.jsonl",
    );
}

#[test]
fn directory_with_only_a_subagent_or_nothing() {
    let Some(fx) = fx() else { return };
    both(
        &fx,
        &exp(&["--directory", "/work/only-sub"]),
        1,
        "agent-deck export: no OpenCode session found for /work/only-sub",
    );
    both(
        &fx,
        &exp(&["--directory", "/nowhere"]),
        1,
        "no OpenCode session found for /nowhere",
    );
    both(
        &fx,
        &exp(&["--directory", ""]),
        1,
        "no OpenCode session found for ",
    );
    // An exact match only: no prefix, no trailing slash, no wildcard.
    both(
        &fx,
        &exp(&["--directory", "/work"]),
        1,
        "no OpenCode session found for /work",
    );
    both(
        &fx,
        &exp(&["--directory", "/work/dash/"]),
        1,
        "no OpenCode session found for",
    );
    both(
        &fx,
        &exp(&["--directory", "/work/%"]),
        1,
        "no OpenCode session found for /work/%",
    );
    both(
        &fx,
        &exp(&["--directory", "/WORK/DASH"]),
        1,
        "no OpenCode session found for",
    );
}

#[test]
fn directory_values_that_look_like_sql() {
    let Some(fx) = fx() else { return };
    for d in [
        "' or '1'='1",
        "x' or 1=1 --",
        "'; drop table session_v2; --",
        "''",
        "\\",
        "a\"b",
    ] {
        let o = both(
            &fx,
            &exp(&["--directory", d]),
            1,
            "no OpenCode session found for ",
        );
        assert_eq!(o.dir_mode, None);
    }
    // The table survived.
    both(&fx, &exp(&["ses_new"]), 0, "ses_new.jsonl");
}

#[test]
fn directory_with_unicode() {
    let Some(fx) = fx() else { return };
    let d = "/work/caf\u{e9} \u{1f600}";
    both(&fx, &exp(&["--directory", d]), 0, "ses_utf.jsonl");
}

#[test]
fn directory_value_starting_with_a_dash() {
    let Some(fx) = fx() else { return };
    both(
        &fx,
        &exp(&["--directory", "-x"]),
        1,
        "no OpenCode session found for -x",
    );
    both(
        &fx,
        &exp(&["--directory", "--directory"]),
        1,
        "no OpenCode session found for --directory",
    );
}

#[test]
fn repeat_export_overwrites_a_longer_file() {
    let Some(fx) = fx() else { return };
    let spec = exp(&["ses_new"]).pre(Pre::LooseOldFile);
    let o = both(&fx, &spec, 0, "ses_new.jsonl");
    assert!(!o.files[0].2.contains("old line"), "{o:?}");
}

#[test]
fn loose_folder_and_file_modes_are_tightened() {
    let Some(fx) = fx() else { return };
    let o = both(
        &fx,
        &exp(&["ses_new"]).pre(Pre::LooseOldFile),
        0,
        "ses_new.jsonl",
    );
    assert_eq!(o.dir_mode, Some(0o700));
    assert_eq!(o.files[0].1, 0o600);
}

#[test]
fn second_run_in_the_same_state_is_stable() {
    let Some(fx) = fx() else { return };
    // `run` wipes the cache, so run twice by hand on the Rust side.
    let spec = exp(&["ses_new"]);
    let first = run(&fx, &spec, true);
    assert_eq!(first.code, 0, "{first:?}");
    let cache = fx.root.join("xcache/agent-deck/opencode/ses_new.jsonl");
    fs::write(&cache, "x".repeat(100_000)).unwrap();
    let again = Command::new(env!("CARGO_BIN_EXE_agent-deck"))
        .args(["export", "ses_new"])
        .env_clear()
        .env("HOME", &fx.home)
        .env("PATH", WIDE_PATH)
        .env("OPENCODE_DB", fx.root.join("opencode.db"))
        .env("XDG_CACHE_HOME", fx.root.join("xcache"))
        .output()
        .unwrap();
    assert!(again.status.success());
    assert_eq!(
        fs::read_to_string(&cache).unwrap(),
        first.files[0].2.replace("<T>", fx.root.to_str().unwrap())
    );
}

#[test]
fn cache_folder_from_xdg_empty_or_unset() {
    let Some(fx) = fx() else { return };
    let o = both(
        &fx,
        &exp(&["ses_new"]).set("XDG_CACHE_HOME", ""),
        0,
        "<T>/home/.cache/agent-deck/opencode/ses_new.jsonl",
    );
    assert_eq!(o.dir_mode, Some(0o700));
    both(
        &fx,
        &exp(&["ses_new"]).unset("XDG_CACHE_HOME"),
        0,
        "<T>/home/.cache/agent-deck/opencode/ses_new.jsonl",
    );
    both(
        &fx,
        &exp(&["ses_new"]).set("XDG_CACHE_HOME", "<T>/some where/else"),
        0,
        "<T>/some where/else/agent-deck/opencode/ses_new.jsonl",
    );
}

#[test]
fn cache_folder_through_a_symlink_prints_the_real_path() {
    let Some(fx) = fx() else { return };
    let real = fx.root.join("realcache");
    fs::create_dir_all(&real).unwrap();
    symlink(&real, fx.root.join("linkcache")).unwrap();
    let spec = exp(&["ses_new"]).set("XDG_CACHE_HOME", "<T>/linkcache");
    // `run` wipes the link's target through the link only on the folder, not the link itself.
    let sh = run(&fx, &spec, false);
    let rs = run(&fx, &spec, true);
    assert_eq!(sh.code, 0, "{sh:?}");
    assert_eq!(
        rs.stdout, "<T>/realcache/agent-deck/opencode/ses_new.jsonl\n",
        "{rs:?}"
    );
    assert_eq!(
        sh.stdout.replace("rex-agent-launcher", "agent-deck"),
        rs.stdout
    );
}

#[test]
fn database_location_defaults() {
    let Some(fx) = fx() else { return };
    let db = fx.root.join("opencode.db");
    let data = fx.root.join("xdgdata/opencode/opencode.db");
    fs::create_dir_all(data.parent().unwrap()).unwrap();
    fs::copy(&db, &data).unwrap();
    let via_xdg = exp(&["ses_new"])
        .unset("OPENCODE_DB")
        .set("XDG_DATA_HOME", "<T>/xdgdata");
    both(&fx, &via_xdg, 0, "ses_new.jsonl");
    // An empty OPENCODE_DB counts as unset.
    both(
        &fx,
        &via_xdg.clone().set("OPENCODE_DB", ""),
        0,
        "ses_new.jsonl",
    );
    // Neither set: HOME/.local/share.
    let home_db = fx.home.join(".local/share/opencode/opencode.db");
    fs::create_dir_all(home_db.parent().unwrap()).unwrap();
    fs::copy(&db, &home_db).unwrap();
    let via_home = exp(&["ses_new"])
        .unset("OPENCODE_DB")
        .unset("XDG_DATA_HOME");
    both(&fx, &via_home, 0, "ses_new.jsonl");
    both(
        &fx,
        &via_home.clone().set("XDG_DATA_HOME", ""),
        0,
        "ses_new.jsonl",
    );
    // XDG_DATA_HOME wins over HOME, and OPENCODE_DB wins over both.
    let moved = fx.root.join("xdgdata/opencode/opencode.db");
    sqlite(
        &moved,
        "drop table session_v2; create table session_v2 (id text, parent_id text, directory text, title text, time_updated integer);",
    );
    both(&fx, &via_xdg, 1, "no OpenCode session with id ses_new");
    let explicit = via_xdg.clone().set("OPENCODE_DB", "<T>/opencode.db");
    both(&fx, &explicit, 0, "ses_new.jsonl");
}

#[test]
fn unusual_text() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &exp(&["ses_odd"]), 0, "ses_odd.jsonl");
    assert!(o.files[0].2.contains("part one"), "{o:?}");
}

#[test]
fn unusual_text_one_row_at_a_time() {
    // `unusual_text` tells that something differs; this says which row.
    let Some(fx) = fx() else { return };
    let db = fx.root.join("rows.db");
    let rows = [
        (
            "x1",
            r#"{"text":"tab\there\nnewline \"q\" back\\slash /slash"}"#,
        ),
        (
            "x2",
            r#"{"text":"escaped \u007f \u2028 \u2029 \u0001 \u001f \u00e9 \ud83d\ude00"}"#,
        ),
        ("x4", r#"{"text":"lone \ud800 end"}"#),
        ("x5", r#"{"text":"lone low \udc00 end"}"#),
        ("x7", r#"{"text":"nul \u0000 inside"}"#),
        ("x8", r#"{"text":"\ud83d alone then \ude00"}"#),
        ("x9", "{\"text\":\"raw tab\there\"}"),
    ];
    let mut failures = vec![];
    for (id, data) in rows {
        let _ = fs::remove_file(&db);
        let sql = format!(
            "create table session_v2 (id text primary key, parent_id text, directory text, title text, time_updated integer);\
             create table session_message (id text primary key, session_id text, type text, seq integer, data text);\
             create table session_part (message_id text, session_id text, ordinal integer, type text, data text);\
             insert into session_v2 values ('s', null, '/d', 't', 1);\
             insert into session_message values ('m', 's', 'user', 1, '{}');",
            data.replace('\'', "''")
        );
        sqlite(&db, &sql);
        let spec = exp(&["s"]).set("OPENCODE_DB", "<T>/rows.db");
        let sh = run(&fx, &spec, false);
        let rs = run(&fx, &spec, true);
        if sh != rs {
            failures.push(format!("{id}\n  shell: {sh:?}\n  rust:  {rs:?}"));
        }
    }
    assert!(failures.is_empty(), "differences:\n{}", failures.join("\n"));
}

#[test]
fn very_long_text() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &exp(&["ses_long"]), 0, "ses_long.jsonl");
    assert!(o.files[0].2.len() > 100_000);
}

#[test]
fn null_directory_and_title() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &exp(&["ses_nulls"]), 0, "ses_nulls.jsonl");
    assert!(
        o.files[0].2.starts_with(
            "{\"type\":\"session\",\"id\":\"ses_nulls\",\"directory\":null,\"title\":null}\n"
        ),
        "{o:?}"
    );
    let o = both(&fx, &exp(&["ses_nodir"]), 0, "ses_nodir.jsonl");
    assert!(o.files[0].2.contains("\"title\":null"), "{o:?}");
}

#[test]
fn session_without_messages_or_text() {
    let Some(fx) = fx() else { return };
    let o = both(&fx, &exp(&["ses_empty"]), 0, "ses_empty.jsonl");
    assert_eq!(o.files[0].2.lines().count(), 1);
    let o = both(&fx, &exp(&["ses_textless"]), 0, "ses_textless.jsonl");
    assert_eq!(o.files[0].2.lines().count(), 1);
}

#[test]
fn utf8_session_fields() {
    let Some(fx) = fx() else { return };
    both(&fx, &exp(&["ses_utf"]), 0, "ses_utf.jsonl");
}

#[test]
fn unreadable_database_file() {
    let Some(fx) = fx() else { return };
    fs::write(
        fx.root.join("garbage.db"),
        "this is not a database at all, just text\n".repeat(50),
    )
    .unwrap();
    let s = exp(&["ses_new"]).set("OPENCODE_DB", "<T>/garbage.db");
    let sh = run(&fx, &s, false);
    let rs = run(&fx, &s, true);
    // The shell lets sqlite3's own exit code through (1 or 26, depending on the sqlite3
    // version), against its documented "1". The port always exits 1 (DECISIONS D-11), so the
    // code is checked on its own. sqlite3's message is passed through by both, and so is
    // compared exactly, with the output files.
    assert_ne!(sh.code, 0, "shell {sh:?}");
    assert_eq!(rs.code, 1, "rust {rs:?}");
    assert_eq!(rs.stderr, sh.stderr);
    assert_eq!(rs.stdout, sh.stdout);
    assert_eq!(rs.files, sh.files);
}
