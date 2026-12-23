//! Compares the session readers with the shell launcher's readers. Skipped unless
//! `AGENT_DECK_SHELL_DIR` points at a checkout of the `shell-final` tag.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use agent_deck::Env;
use agent_deck::handoff::Agent;
use agent_deck::sessions;

/// Write `lines` to `home/rel` and set its mtime `age` seconds after a fixed epoch.
fn write(home: &Path, rel: &str, lines: &[&str], age: u64) -> PathBuf {
    let path = home.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    let mut text = lines.join("\n");
    text.push('\n');
    fs::write(&path, text).expect("write");
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + age);
    File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(t)
        .expect("mtime");
    path
}

/// Run `body` in zsh with the reader for `name` sourced, and return its stdout.
fn shell(root: &Path, home: &Path, name: &str, body: &str) -> String {
    let script = format!(
        "zmodload zsh/stat; add_session() {{ print -r -- \"$@\" }}; source {}/sessions/{name}.zsh; {body}",
        root.display()
    );
    let out = Command::new("zsh")
        .args(["-c", &script])
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    String::from_utf8(out.stdout).expect("utf-8")
}

fn shell_root() -> Option<PathBuf> {
    std::env::var_os("AGENT_DECK_SHELL_DIR").map(PathBuf::from)
}

fn env_for(home: &Path) -> Env {
    Env::from_pairs([("HOME", home.as_os_str().to_owned())])
}

/// Compare the list, then every file's title, directory and latest messages.
fn compare(root: &Path, home: &Path, agent: Agent, name: &str) {
    let env = env_for(home);
    let listed = sessions::list(agent, &env);
    let want_list = shell(root, home, name, &format!("{name}_load_sessions"));
    let got_list: String = listed
        .iter()
        .map(|s| {
            let secs = s
                .modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("epoch")
                .as_secs();
            format!(
                "{name} {} {} {} {secs}\n",
                s.project,
                s.path.display(),
                s.id
            )
        })
        .collect();
    assert_eq!(got_list, want_list, "{name} list");
    assert!(!listed.is_empty());
    let mut seen = (false, false, false);
    for s in &listed {
        let f = s.path.display();
        let title = shell(
            root,
            home,
            name,
            &format!("{name}_read_session_title '{f}'"),
        );
        assert_eq!(
            format!("{}\n", sessions::title(agent, &s.path)),
            title,
            "{name} title {f}"
        );
        seen.0 |= !title.trim().is_empty();
        let dir = shell(
            root,
            home,
            name,
            &format!("{name}_read_project_directory '{f}'"),
        );
        assert_eq!(
            format!("{}\n", sessions::project_directory(agent, &s.path)),
            dir,
            "{name} dir {f}"
        );
        seen.1 |= !dir.trim().is_empty();
        for n in [1, 3, 50] {
            let msgs = shell(
                root,
                home,
                name,
                &format!("{name}_read_latest_messages '{f}' {n}"),
            );
            let got: String = sessions::latest_messages(agent, &s.path, n)
                .iter()
                .map(|m| format!("{m}\n"))
                .collect();
            assert_eq!(got, msgs, "{name} messages({n}) {f}");
            seen.2 |= !msgs.is_empty();
        }
    }
    // The shell side really produced something, so the equal results mean something.
    assert_eq!(
        seen,
        (true, true, true),
        "{name} fixtures exercise every reader"
    );
}

#[test]
fn claude_reader_matches_the_shell_launcher() {
    let Some(root) = shell_root() else { return };
    let tmp = tempfile::tempdir().expect("tmp");
    let h = tmp.path();
    let p = ".claude/projects";
    write(
        h,
        &format!("{p}/-w-a/s1.jsonl"),
        &[
            r#"{"type":"user","origin":{"kind":"human"},"message":{"content":"first  question\nsecond line"},"cwd":"/w/a b"}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"answer one"},{"type":"tool_use","name":"x"}]}}"#,
            r#"{"type": "ai-title", "aiTitle": "Old title"}"#,
            r#"{"type":"ai-title","aiTitle":"New title"}"#,
            "not json at all",
            r#"{"type":"user","origin":{"kind":"human"},"message":{"content":"later  one"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"  spaced \n out "}]}}"#,
        ],
        10,
    );
    write(
        h,
        &format!("{p}/-w-b/s2_x.jsonl"),
        &[
            r#"{"type":"user","kind":"human","message":{"content":[{"type":"tool_result"}]}}"#,
            r#"{"kind": "human","type":"user","message":{"content":"typed prompt"}}"#,
            r#"{"cwd": "/w/b","type":"user","origin":{"kind":"human"},"message":{"content":"typed prompt"}}"#,
        ],
        20,
    );
    write(h, &format!("{p}/-w-b/empty.jsonl"), &[], 5);
    write(
        h,
        &format!("{p}/.hidden/s3.jsonl"),
        &[r#"{"cwd":"/h"}"#],
        30,
    );
    write(h, &format!("{p}/-w-a/notes.txt"), &["x"], 40);
    compare(&root, h, Agent::Claude, "claude");
}

#[test]
fn pi_reader_matches_the_shell_launcher() {
    let Some(root) = shell_root() else { return };
    let tmp = tempfile::tempdir().expect("tmp");
    let h = tmp.path();
    let p = ".pi/agent/sessions";
    write(
        h,
        &format!("{p}/--w-a--/2024-01-01T00-00-00_abc_def.jsonl"),
        &[
            r#"{"type":"session","cwd":"/w/a.b","id":"abc"}"#,
            r#"{"type":"message","id":"1","message":{"role":"user","content":"hello   there"}}"#,
            r#"{"type":"message","id":"2","message":{"role":"assistant","content":[{"type":"thinking","text":"hmm"},{"type":"text","text":"hi\nback"}]}}"#,
            r#"{"type":"session_info","name":"First name"}"#,
            r#"{"type": "session_info", "name": "Second name"}"#,
            "{broken",
            r#"{"type":"message","id":"3","message":{"role":"user","content":[{"type":"text","text":"block"},{"type":"image"},{"type":"text","text":"text"}]}}"#,
        ],
        10,
    );
    write(
        h,
        &format!("{p}/--w-b--/2024-01-02T00-00-00_nounderscore.jsonl"),
        &[
            r#"{"type":"session","cwd":"/w/b"}"#,
            r#"{"type":"message","message":{"role":"user","content":[{"type":"image"}]}}"#,
            r#"{"type":"message","message":{"role":"user","content":"  the prompt  "}}"#,
            r#"{"type":"session_info","name":""}"#,
        ],
        20,
    );
    write(
        h,
        &format!("{p}/--w-b--/plain.jsonl"),
        &[r#"{"type":"session"}"#],
        15,
    );
    compare(&root, h, Agent::Pi, "pi");
}

/// A small OpenCode database. Left out on purpose: a session without a directory (the shell
/// drops the empty word and shifts the columns) and a number as text (jq stops on it).
const OPENCODE_SQL: &str = r#"
create table session_v2 (id text primary key, parent_id text, directory text,
  title text, time_updated integer);
create table session_message (id text primary key, session_id text, type text,
  seq integer, data text);
create table session_part (message_id text, session_id text, ordinal integer,
  type text, data text);
insert into session_v2 values
  ('ses_old', null, '/work/it''s', 'Old', 1000999),
  ('ses_new', null, '/work/a b', 'New', 2000000),
  ('ses_sub', 'ses_new', '/work/a b', 'Subagent', 3000000),
  ('ses-dash_9', null, '/work/dash', null, 100000),
  ('ses_utf', null, '/w/caf' || char(233) || ' ' || char(128512), 'T' || char(233) || 'st', 7600000),
  ('ses_empty', null, '/work/empty', 'No messages', 7200000);
insert into session_message values
  ('m1', 'ses_new', 'user', 1, '{"text":"fix   the\nbug"}'),
  ('m2', 'ses_new', 'assistant', 2, '{}'),
  ('m3', 'ses_new', 'idle', 3, '{}'),
  ('m4', 'ses_new', 'user', 4, '{"text":"   "}'),
  ('m5', 'ses_new', 'assistant', 5, '{}'),
  ('m6', 'ses_new', 'user', 6, '{"text":"last \"one\" \u2028 here"}'),
  ('m7', 'ses_new', 'user', 7, '{"text":null}'),
  ('s1', 'ses_sub', 'user', 1, '{"text":"subagent work"}'),
  ('o1', 'ses_old', 'user', 1, '{"text":"old session"}'),
  ('d1', 'ses-dash_9', 'user', 1, '{"text":"dash id caf' || char(233) || '"}');
insert into session_part values
  ('m2', 'ses_new', 2, 'text', '{"text":"world"}'),
  ('m2', 'ses_new', 0, 'reasoning', '{"text":"thinking"}'),
  ('m2', 'ses_new', 1, 'text', '{"text":"hello "}'),
  ('m2', 'ses_new', 3, 'tool', '{"text":"tool output"}'),
  ('m5', 'ses_new', 0, 'tool', '{"text":"only a tool"}');
"#;

#[test]
fn opencode_reader_matches_the_shell_launcher() {
    let Some(root) = shell_root() else { return };
    let tmp = tempfile::tempdir().expect("tmp");
    let h = tmp.path();
    let db = h.join("opencode.db");
    let mut child = Command::new("sqlite3")
        .arg(&db)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("sqlite3 runs");
    std::io::Write::write_all(
        &mut child.stdin.take().expect("stdin"),
        OPENCODE_SQL.as_bytes(),
    )
    .expect("write sql");
    assert!(child.wait().expect("wait").success());

    let path = "/opt/homebrew/bin:/usr/bin:/bin";
    let env = Env::from_pairs([
        ("HOME", h.as_os_str().to_owned()),
        ("OPENCODE_DB", db.as_os_str().to_owned()),
        ("PATH", path.into()),
    ]);
    let run = |body: &str| -> String {
        let script = format!(
            "add_session() {{ print -r -- \"$@\" }}; source {}/sessions/opencode.zsh; {body}",
            root.display()
        );
        let out = Command::new("zsh")
            .args(["-c", &script])
            .env_clear()
            .env("HOME", h)
            .env("OPENCODE_DB", &db)
            .env("PATH", path)
            .env("LC_ALL", "en_US.UTF-8")
            .output()
            .expect("zsh runs");
        String::from_utf8(out.stdout).expect("utf-8")
    };

    // Unlike the other readers, this one prints nothing at all when there is no value.
    let line = |text: &str| {
        if text.is_empty() {
            String::new()
        } else {
            format!("{text}\n")
        }
    };
    let listed = sessions::list(Agent::OpenCode, &env);
    let got: String = listed
        .iter()
        .map(|s| {
            let secs = s
                .modified
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("epoch");
            format!(
                "opencode {} {} {} {}\n",
                s.project,
                s.id,
                s.id,
                secs.as_secs()
            )
        })
        .collect();
    assert_eq!(got, run("opencode_load_sessions"), "list");
    assert_eq!(listed.len(), 5, "the subagent session is not listed");

    let mut seen = (false, false, false);
    for s in &listed {
        let id = &s.id;
        let title = run(&format!("opencode_read_session_title '{id}'"));
        assert_eq!(
            line(&sessions::opencode::title(&env, id)),
            title,
            "title {id}"
        );
        seen.0 |= !title.trim().is_empty();
        let dir = run(&format!("opencode_read_project_directory '{id}'"));
        assert_eq!(
            line(&sessions::opencode::project_directory(&env, id)),
            dir,
            "dir {id}"
        );
        seen.1 |= !dir.trim().is_empty();
        for n in [1, 3, 50] {
            let want = run(&format!("opencode_read_latest_messages '{id}' {n}"));
            let got: String = sessions::opencode::latest_messages(&env, id, n)
                .iter()
                .map(|m| format!("{m}\n"))
                .collect();
            assert_eq!(got, want, "messages({n}) {id}");
            seen.2 |= !want.is_empty();
        }
    }
    assert_eq!(seen, (true, true, true), "fixtures exercise every reader");

    // Not a plain id: nothing is read, and nothing reaches the SQL.
    assert!(sessions::opencode::latest_messages(&env, "x' or 1=1 --", 3).is_empty());
    assert_eq!(sessions::opencode::title(&env, "x'"), "");
    // No database: no sessions.
    let none = Env::from_pairs([
        ("OPENCODE_DB", h.join("missing.db").into_os_string()),
        ("PATH", path.into()),
    ]);
    assert!(sessions::list(Agent::OpenCode, &none).is_empty());
}
