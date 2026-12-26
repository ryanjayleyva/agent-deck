//! `agent-deck export`: write an OpenCode session as a `.jsonl` transcript.
//!
//! OpenCode keeps sessions in a SQLite database. The database is read through
//! the `sqlite3` command line tool (read-only) and never written.

use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::env::Env;
use crate::error::{Error, Result};

/// Usage text, printed for bad arguments and for `--help` (no trailing newline).
pub(crate) const EXPORT_USAGE: &str = r#"Write an OpenCode session as a .jsonl transcript and print its path, so
`agent-deck handoff` and `agent-deck sessions` can point another agent at it.
OpenCode keeps sessions in a SQLite database, not in files an agent can be told
to read.

Usage: agent-deck export SESSION-ID
       agent-deck export --directory DIRECTORY

--directory picks the most recently updated top-level session (not a
subagent's) that was started in DIRECTORY.

The transcript goes to ${XDG_CACHE_HOME:-$HOME/.cache}/agent-deck/opencode/<id>.jsonl
and is rewritten on every call. The first line describes the session:
  {"type":"session","id":...,"directory":...,"title":...}
then each user or assistant message that has text, oldest first:
  {"type":"message","role":"user"|"assistant","text":"..."}
An assistant message's text is its text parts in order. Reasoning and tool
parts are left out.

The database is ${OPENCODE_DB:-${XDG_DATA_HOME:-$HOME/.local/share}/opencode/opencode.db}.
It is opened read-only and never written. Needs sqlite3.

The transcript can contain anything that was shown in the session, such as
tokens, so the folder is private to you (mode 700) and the file too (600).

Exit statuses:
  1  missing database or sqlite3, no such session, or bad arguments"#;

/// First line of a transcript.
#[derive(Serialize)]
struct SessionLine<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    id: &'a str,
    directory: Option<&'a str>,
    title: Option<&'a str>,
}

/// One message line of a transcript.
#[derive(Serialize)]
struct MessageLine<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    role: &'a str,
    text: &'a Value,
}

/// Fail with `agent-deck export: <msg>`.
fn fail<T>(msg: &str) -> Result<T> {
    Err(Error::Failed(format!("agent-deck export: {msg}")))
}

/// `$<xdg>` when set, else `$HOME/<under_home>`; `None` with neither, so that a missing
/// HOME never turns into a path relative to the current directory.
fn base_dir(env: &Env, xdg: &str, under_home: &str) -> Option<PathBuf> {
    match (env.get(xdg), env.get("HOME")) {
        (Some(dir), _) => Some(PathBuf::from(dir)),
        (None, Some(home)) => Some(Path::new(home).join(under_home)),
        (None, None) => None,
    }
}

/// Path of the OpenCode database, `None` when it depends on a HOME that is not set.
pub(crate) fn database_path(env: &Env) -> Option<PathBuf> {
    if let Some(db) = env.get("OPENCODE_DB") {
        return Some(PathBuf::from(db));
    }
    base_dir(env, "XDG_DATA_HOME", ".local/share").map(|b| b.join("opencode/opencode.db"))
}

/// Folder the transcripts are written to, `None` when it depends on a HOME that is not set.
pub(crate) fn cache_dir(env: &Env) -> Option<PathBuf> {
    base_dir(env, "XDG_CACHE_HOME", ".cache").map(|b| b.join("agent-deck/opencode"))
}

/// A SQL string literal: quotes doubled.
fn sql_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Whether `id` is safe for SQL and a file name: `^[A-Za-z0-9_-]+$`.
pub(crate) fn is_session_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// How long `sqlite3` may run, and how much of its output is kept. The screen asks for
/// titles while it draws, so a wedged or huge database must not freeze or fill memory.
const QUERY_TIMEOUT: Duration = Duration::from_secs(5);
const QUERY_OUTPUT_CAP: u64 = 64 << 20;

/// `command.output()` with a deadline and a cap on each stream. A command that runs past
/// the deadline is killed and gives an error. Output past the cap is dropped.
fn output_within(command: &mut Command, timeout: Duration, cap: u64) -> std::io::Result<Output> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    fn drain(mut pipe: impl Read + Send + 'static, cap: u64) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let _ = pipe.by_ref().take(cap).read_to_end(&mut kept);
            // Keep reading so the child never blocks on a full pipe.
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
            kept
        })
    }
    let stdout = child.stdout.take().map(|p| drain(p, cap));
    let stderr = child.stderr.take().map(|p| drain(p, cap));
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "sqlite3 took too long",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let join = |h: Option<std::thread::JoinHandle<Vec<u8>>>| {
        h.and_then(|h| h.join().ok()).unwrap_or_default()
    };
    Ok(Output {
        status,
        stdout: join(stdout),
        stderr: join(stderr),
    })
}

/// Run `sql` read-only against the OpenCode database and return its rows.
pub(crate) fn query(env: &Env, sql: &str) -> Result<Vec<Value>> {
    let Some(sqlite3) = env.find_executable("sqlite3") else {
        return fail("sqlite3 is not installed");
    };
    let Some(mut database) = database_path(env) else {
        return fail("HOME is not set");
    };
    // A relative path starting with "-" would be read as an option.
    if database.as_os_str().as_bytes().first() == Some(&b'-') {
        database = Path::new(".").join(database);
    }
    let out = output_within(
        Command::new(sqlite3)
            .args([OsStr::new("-readonly"), OsStr::new("-json")])
            .arg(database)
            .arg(sql)
            .stdin(Stdio::null()),
        QUERY_TIMEOUT,
        QUERY_OUTPUT_CAP,
    )
    .map_err(|e| Error::Failed(format!("agent-deck export: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let reason = stderr.trim_end();
        return if reason.is_empty() {
            fail("sqlite3 failed")
        } else {
            Err(Error::Failed(reason.to_string()))
        };
    }
    // No rows is no output at all, not "[]".
    if out.stdout.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    // sqlite3 writes a lone surrogate escape as invalid UTF-8, which jq turns into
    // U+FFFD, so decode lossily. shortcut: jq makes one U+FFFD per bad sequence and
    // this makes one per bad byte, so the replacement can be longer; upgrade if it matters.
    match serde_json::from_str(&String::from_utf8_lossy(&out.stdout)) {
        Ok(Value::Array(rows)) => Ok(rows),
        _ => fail("unreadable answer from sqlite3"),
    }
}

/// Check that sqlite3 and the database are there.
fn check_ready(env: &Env) -> Result<()> {
    if env.find_executable("sqlite3").is_none() {
        return fail("sqlite3 is not installed");
    }
    if cache_dir(env).is_none() {
        return fail("HOME is not set");
    }
    let Some(db) = database_path(env) else {
        return fail("HOME is not set");
    };
    if !db.is_file() {
        return fail(&format!("no OpenCode database at {}", db.display()));
    }
    Ok(())
}

/// One compact JSON line. Like `jq -c`, DEL is written as an escape.
fn json_line(value: &impl Serialize) -> Result<String> {
    let line = serde_json::to_string(value).map_err(|e| Error::Failed(e.to_string()))?;
    Ok(line.replace('\x7f', "\\u007f"))
}

/// The transcript text: session line, then the messages that have text.
fn transcript(session: &Value, messages: &[Value]) -> Result<String> {
    let id = session
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let text_of = |key: &str| session.get(key).and_then(Value::as_str);
    let mut out = json_line(&SessionLine {
        kind: "session",
        id,
        directory: text_of("directory"),
        title: text_of("title"),
    })?;
    out.push('\n');
    for row in messages {
        let role = row.get("role").and_then(Value::as_str);
        // A damaged row, a null or an empty text is skipped; a number is kept, as jq does.
        let text = row.get("text").filter(|t| match t {
            Value::String(s) => !s.is_empty(),
            other => other.is_number(),
        });
        if let (Some(role), Some(text)) = (role, text) {
            out.push_str(&json_line(&MessageLine {
                kind: "message",
                role,
                text,
            })?);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Create the private cache folder (mode 700, whatever the umask) and
/// return its real path.
fn private_dir(dir: &Path) -> Result<PathBuf> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(std::fs::canonicalize(dir)?)
}

/// Look the session up and write its transcript.
fn write_session(env: &Env, id: &str) -> Result<PathBuf> {
    if !is_session_id(id) {
        return fail(&format!("not a session id: {id}"));
    }
    let quoted = sql_quote(id);
    let rows = query(
        env,
        &format!("select id, directory, title from session_v2 where id = {quoted}"),
    )?;
    let Some(session) = rows.first() else {
        return fail(&format!("no OpenCode session with id {id}"));
    };
    // An assistant message has no text of its own, so join its text parts.
    let messages = query(
        env,
        &format!(
            "select m.type as role,
  case m.type
    when 'user' then json_extract(m.data, '$.text')
    else (select group_concat(json_extract(data, '$.text'), '')
      from (select data from session_part
        where message_id = m.id and type = 'text' order by ordinal))
  end as text
  from session_message m
  where m.session_id = {quoted} and m.type in ('user', 'assistant')
  order by m.seq"
        ),
    )?;
    let content = transcript(session, &messages)?;
    let Some(dir) = cache_dir(env) else {
        return fail("HOME is not set");
    };
    let file = private_dir(&dir)?.join(format!("{id}.jsonl"));
    crate::fsutil::write_private(&file, content.as_bytes())?;
    Ok(file)
}

/// Export the session `id`; returns the path of the transcript.
pub(crate) fn export_session(env: &Env, id: &str) -> Result<PathBuf> {
    check_ready(env)?;
    write_session(env, id)
}

/// Export the newest top-level session started in `directory`.
pub(crate) fn export_directory(env: &Env, directory: &str) -> Result<PathBuf> {
    check_ready(env)?;
    let rows = query(
        env,
        &format!(
            "select id from session_v2
    where parent_id is null and directory = {}
    order by time_updated desc limit 1",
            sql_quote(directory)
        ),
    )?;
    let id = rows
        .first()
        .and_then(|r| r.get("id"))
        .and_then(Value::as_str);
    match id {
        Some(id) if !id.is_empty() => write_session(env, id),
        _ => fail(&format!("no OpenCode session found for {directory}")),
    }
}

/// Run `agent-deck export`; `args` are the words after the subcommand.
pub(crate) fn export(args: &[String], env: &Env) -> Result<PathBuf> {
    match args {
        [flag, dir] if flag == "--directory" => export_directory(env, dir),
        [id] if !id.starts_with('-') => export_session(env, id),
        _ => Err(Error::Usage(EXPORT_USAGE.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quotes_are_doubled() {
        assert_eq!(sql_quote("it's"), "'it''s'");
    }

    #[test]
    fn session_ids_are_plain() {
        assert!(is_session_id("ses_A-1"));
        for bad in ["", "a b", "a/b", "a'b", "a\n"] {
            assert!(!is_session_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn transcript_keeps_key_order_nulls_and_drops_empty() {
        let session = json!({"id": "s", "directory": null, "title": "T\u{7f}"});
        let rows = [
            json!({"role": "user", "text": "hi \"x\""}),
            json!({"role": "assistant", "text": null}),
            json!({"role": "assistant", "text": ""}),
            json!({"role": 3, "text": "bad"}),
            json!({"role": "user", "text": 42}),
            json!({"role": "user", "text": 0}),
            json!({"role": "user", "text": true}),
        ];
        assert_eq!(
            transcript(&session, &rows).unwrap(),
            "{\"type\":\"session\",\"id\":\"s\",\"directory\":null,\"title\":\"T\\u007f\"}\n\
             {\"type\":\"message\",\"role\":\"user\",\"text\":\"hi \\\"x\\\"\"}\n\
             {\"type\":\"message\",\"role\":\"user\",\"text\":42}\n\
             {\"type\":\"message\",\"role\":\"user\",\"text\":0}\n"
        );
    }

    #[test]
    fn paths_follow_the_environment() {
        let env = Env::from_pairs([("HOME", "/h"), ("XDG_CACHE_HOME", "")]);
        assert_eq!(
            cache_dir(&env).as_deref(),
            Some(Path::new("/h/.cache/agent-deck/opencode"))
        );
        assert_eq!(
            database_path(&env).as_deref(),
            Some(Path::new("/h/.local/share/opencode/opencode.db"))
        );
        let env = Env::from_pairs([("OPENCODE_DB", "/x.db"), ("XDG_CACHE_HOME", "/c")]);
        assert_eq!(database_path(&env).as_deref(), Some(Path::new("/x.db")));
        assert_eq!(
            cache_dir(&env).as_deref(),
            Some(Path::new("/c/agent-deck/opencode"))
        );
    }

    #[test]
    fn a_command_that_runs_too_long_is_killed() {
        let start = Instant::now();
        let err = output_within(
            Command::new("/bin/sh").args(["-c", "exec sleep 120"]),
            Duration::from_millis(200),
            1024,
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn output_past_the_cap_is_dropped_and_the_command_still_finishes() {
        let out = output_within(
            Command::new("/bin/sh").args(["-c", "head -c 200000 /dev/zero"]),
            Duration::from_secs(30),
            10,
        )
        .unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout.len(), 10);
    }

    #[test]
    fn without_home_no_path_is_made_up() {
        let env = Env::default();
        assert_eq!(database_path(&env), None);
        assert_eq!(cache_dir(&env), None);
        // A set database or cache variable still works on its own.
        let env = Env::from_pairs([("OPENCODE_DB", "/x.db")]);
        assert!(database_path(&env).is_some() && cache_dir(&env).is_none());
        let env = Env::from_pairs([("XDG_DATA_HOME", "/d"), ("XDG_CACHE_HOME", "/c")]);
        assert!(database_path(&env).is_some() && cache_dir(&env).is_some());
    }

    #[test]
    fn query_without_a_database_path_is_an_error_not_a_relative_file() {
        let tmp = tempfile::tempdir().unwrap();
        let sqlite = tmp.path().join("sqlite3");
        std::fs::write(&sqlite, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&sqlite, std::fs::Permissions::from_mode(0o755)).unwrap();
        let env = Env::from_pairs([("PATH", tmp.path().as_os_str())]);
        let err = query(&env, "select 1").unwrap_err().to_string();
        assert_eq!(err, "agent-deck export: HOME is not set");
    }

    #[test]
    fn a_database_name_starting_with_a_dash_is_not_an_option() {
        // The stub prints its arguments, so what sqlite3 would receive can be checked.
        let tmp = tempfile::tempdir().unwrap();
        let sqlite = tmp.path().join("sqlite3");
        std::fs::write(&sqlite, "#!/bin/sh\nprintf '[{\"db\":\"%s\"}]' \"$3\"\n").unwrap();
        std::fs::set_permissions(&sqlite, std::fs::Permissions::from_mode(0o755)).unwrap();
        let env = Env::from_pairs([
            ("PATH", tmp.path().as_os_str()),
            ("OPENCODE_DB", std::ffi::OsStr::new("-foo.db")),
        ]);
        let rows = query(&env, "select 1").unwrap();
        assert_eq!(rows[0]["db"], "./-foo.db");
    }

    #[test]
    fn files_are_private_and_rewritten() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = private_dir(&tmp.path().join("a/b")).unwrap();
        let mode = |p: &Path| p.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        let file = dir.join("x.jsonl");
        std::fs::write(&file, "long old content").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        crate::fsutil::write_private(&file, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(mode(&file), 0o600);
    }

    #[test]
    fn missing_home_is_reported() {
        let env = Env::from_pairs([("PATH", "/usr/bin:/bin")]);
        let err = check_ready(&env).unwrap_err().to_string();
        assert_eq!(err, "agent-deck export: HOME is not set");
    }

    #[test]
    fn bad_arguments_give_usage() {
        for bad in [&[][..], &["-x"], &["--directory"], &["a", "b"]] {
            let args: Vec<String> = bad.iter().map(|s| (*s).to_string()).collect();
            assert!(matches!(
                export(&args, &Env::default()),
                Err(Error::Usage(_))
            ));
        }
    }

    #[test]
    fn missing_sqlite3_and_database_are_reported_in_order() {
        let env = Env::from_pairs([("PATH", "/nonexistent")]);
        let e = export_session(&env, "x").unwrap_err().to_string();
        assert_eq!(e, "agent-deck export: sqlite3 is not installed");
    }
}
