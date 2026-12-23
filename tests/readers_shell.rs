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
