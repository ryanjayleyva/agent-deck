//! `agent-deck handoff`: build the prompt that points a new agent at an old session.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::env::Env;
use crate::error::{Error, Result};
use crate::naming::{claude_folder_name, pi_folder_name};
use crate::opencode;

/// Usage text, printed for bad arguments and for `--help` (no trailing newline).
pub(crate) const HANDOFF_USAGE: &str = r"Print a prompt that points a new agent at a previous Claude Code, OpenCode
or Pi session, and copy it to the clipboard.

Usage: agent-deck handoff [--agent claude|opencode|pi] [session-id | transcript-file]

--agent says whose sessions an id or the current directory is looked up in. It
is Claude Code by default, and it makes no difference for a transcript file.

Paste the prompt into any agent that can read files and it picks up the task
from the earlier conversation. `agent-deck sessions` does the same from a
list of sessions.

Nothing is copied out of the session: the prompt only holds the path to its
transcript on this machine, and the transcript can contain anything that was
shown in that session, such as tokens. Check it before you point an agent you
don't trust at it. OpenCode keeps no transcript file, so for it a copy of the
session is written to the cache folder by `agent-deck export`.

A transcript file, which is one ending in .jsonl, is used as it is, with its
path made absolute. Without an argument, it uses the first of these:
  1. $CLAUDE_CODE_SESSION_ID, which is set inside a Claude Code session (Pi
     and OpenCode set nothing like it, so with them this is skipped)
  2. the most recently active session in the current directory

Exit statuses:
  1  no session found for that id or this directory, or bad arguments";

/// The finished prompt, ready to print and copy.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Handoff {
    /// `Read <path> for context on the previous task.`
    pub(crate) prompt: String,
}

/// Whose sessions an id or the current directory is looked up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    /// Claude Code.
    Claude,
    /// OpenCode.
    OpenCode,
    /// Pi.
    Pi,
}

impl AgentKind {
    /// Name used in the "no session" messages.
    fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::Pi => "Pi",
        }
    }
}

/// Fail with the usage text.
fn usage<T>() -> Result<T> {
    Err(Error::Usage(HANDOFF_USAGE.to_string()))
}

/// Fail with a plain `agent-deck handoff: ...` message.
fn failed<T>(msg: String) -> Result<T> {
    Err(Error::Failed(msg))
}

/// Split the arguments into the agent and the optional session argument.
/// `--agent` is only recognized as the first argument, as in the shell.
fn parse_args(args: &[String]) -> Result<(AgentKind, Option<&str>)> {
    let mut agent = AgentKind::Claude;
    let mut rest = args;
    if rest.first().map(String::as_str) == Some("--agent") {
        agent = match rest.get(1).map(String::as_str) {
            Some("claude") => AgentKind::Claude,
            Some("opencode") => AgentKind::OpenCode,
            Some("pi") => AgentKind::Pi,
            _ => return usage(),
        };
        rest = &rest[2..];
    }
    if rest.len() > 1 || rest.first().is_some_and(|a| a.starts_with('-')) {
        return usage();
    }
    Ok((agent, rest.first().map(String::as_str)))
}

/// Folder holding the sessions of `agent`. `None` when it hangs off `HOME` and `HOME` is
/// not set, so a relative path never makes the current directory look like a session folder.
pub(crate) fn projects_dir(agent: AgentKind, env: &Env) -> Option<PathBuf> {
    let home = || env.get("HOME").map(Path::new);
    match (agent, env.get("CLAUDE_CONFIG_DIR")) {
        (AgentKind::Pi, _) => home().map(|h| h.join(".pi/agent/sessions")),
        (_, Some(dir)) => Some(Path::new(dir).join("projects")),
        _ => home().map(|h| h.join(".claude/projects")),
    }
}

/// Entries of `dir` whose names pass `keep`, sorted by name. Dotfiles are
/// skipped, like a shell glob. A missing folder gives nothing.
pub(crate) fn sorted_entries(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = read
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('.') && keep(&name)
        })
        .map(|e| e.path())
        .collect();
    paths.sort();
    paths
}

/// Transcript of a session id, searched in every project folder.
/// Pi puts a timestamp and an underscore before the id in the file name.
fn transcript_for_id(projects: &Path, id: &str) -> Option<PathBuf> {
    let dirs = sorted_entries(projects, |_| true);
    let exact = format!("{id}.jsonl");
    let suffix = format!("_{id}.jsonl");
    let exact_hits = dirs.iter().map(|d| d.join(&exact));
    let suffix_hits = dirs
        .iter()
        .flat_map(|d| sorted_entries(d, |n| n.ends_with(&suffix)).into_iter());
    exact_hits.chain(suffix_hits).find(|p| p.is_file())
}

/// Most recently modified `*.jsonl` in a project folder. Ties keep the first
/// by name, because the comparison is strictly "newer than".
fn newest_in(project: &Path) -> Option<PathBuf> {
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for path in sorted_entries(project, |n| n.ends_with(".jsonl")) {
        let Ok(mtime) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
            continue;
        };
        if path.is_file() && newest.as_ref().is_none_or(|(t, _)| mtime > *t) {
            newest = Some((mtime, path));
        }
    }
    newest.map(|(_, p)| p)
}

/// Absolute path of an existing transcript file, symlinks in its folder resolved.
fn absolute(file: &Path) -> Result<PathBuf> {
    let dir = match file.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = file.file_name().unwrap_or(OsStr::new(""));
    Ok(std::fs::canonicalize(dir)?.join(name))
}

/// Working directory as typed: `$PWD`, else the process directory.
fn logical_cwd(env: &Env) -> PathBuf {
    env.get("PWD")
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
}

/// Folder name of `dir` in `agent`'s sessions folder.
fn folder_for(agent: AgentKind, dir: &Path) -> String {
    let dir = dir.to_string_lossy();
    match agent {
        AgentKind::Pi => pi_folder_name(&dir),
        _ => claude_folder_name(&dir),
    }
}

/// Export an OpenCode session to a transcript. Without an id, the newest
/// session of the current directory as typed, then of its real path; only the
/// second failure is reported.
fn opencode_transcript(arg: &str, env: &Env) -> Result<PathBuf> {
    if !arg.is_empty() {
        return opencode::export_session(env, arg);
    }
    let cwd = logical_cwd(env);
    let physical = std::env::current_dir().and_then(std::fs::canonicalize);
    let physical = physical.as_deref().unwrap_or(&cwd);
    opencode::export_directory(env, &cwd.to_string_lossy())
        .or_else(|_| opencode::export_directory(env, &physical.to_string_lossy()))
}

/// Find the transcript to point the agent at, or say why there is none.
fn find_transcript(agent: AgentKind, arg: &str, env: &Env) -> Result<PathBuf> {
    if agent == AgentKind::OpenCode && !arg.ends_with(".jsonl") {
        return opencode_transcript(arg, env);
    }
    if arg.ends_with(".jsonl") && Path::new(arg).is_file() {
        return absolute(Path::new(arg));
    }
    let Some(projects) = projects_dir(agent, env) else {
        return failed("agent-deck handoff: HOME is not set".to_string());
    };
    if !arg.is_empty() {
        if arg.contains('/') {
            return failed(format!("agent-deck handoff: not a session id: {arg}"));
        }
        return transcript_for_id(&projects, arg).map_or_else(
            || {
                failed(format!(
                    "agent-deck handoff: no {} session with id {arg}",
                    agent.name()
                ))
            },
            Ok,
        );
    }
    let cwd = logical_cwd(env);
    let physical = std::env::current_dir().and_then(std::fs::canonicalize);
    let candidates = std::iter::once(cwd.clone()).chain(physical.ok());
    candidates
        .filter_map(|d| newest_in(&projects.join(folder_for(agent, &d))))
        .next()
        .map_or_else(
            || {
                failed(format!(
                    "agent-deck handoff: no {} session found for {}",
                    agent.name(),
                    cwd.display()
                ))
            },
            Ok,
        )
}

/// The prompt for a transcript path, quoted when the path has whitespace.
fn prompt_for(transcript: &Path) -> String {
    let path = transcript.to_string_lossy();
    // Same set as bash's [[:space:]].
    let spaced = path.chars().any(|c| c.is_ascii_whitespace() || c == '\x0b');
    let reference = if spaced {
        format!("\"{path}\"")
    } else {
        path.into_owned()
    };
    format!("Read {reference} for context on the previous task.")
}

/// Run `agent-deck handoff`; `args` are the words after the subcommand.
pub(crate) fn handoff(args: &[String], env: &Env) -> Result<Handoff> {
    let (agent, arg) = parse_args(args)?;
    // The shell tests `-z`, so an empty argument falls back like a missing one.
    let arg = match arg.filter(|a| !a.is_empty()) {
        Some(a) => a,
        None if agent == AgentKind::Claude => env
            .get("CLAUDE_CODE_SESSION_ID")
            .and_then(OsStr::to_str)
            .unwrap_or(""),
        None => "",
    };
    let transcript = find_transcript(agent, arg, env)?;
    let prompt = prompt_for(&transcript);
    // Decided difference from the shell: the prompt is printed and copied, and control
    // characters in a file name could drive the terminal or hide text.
    if crate::text::scrub_control_chars(&prompt) != prompt {
        return failed(
            "agent-deck handoff: the transcript path has control characters in it".to_string(),
        );
    }
    Ok(Handoff { prompt })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    /// A fresh temp folder, removed on drop.
    struct Tmp(PathBuf);

    impl Tmp {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("agent-deck-handoff-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, rel: &str, age_secs: u64) -> PathBuf {
            let path = self.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let f = std::fs::File::create(&path).unwrap();
            let t = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000 - age_secs);
            f.set_modified(t).unwrap();
            path
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn empty_argument_falls_back_to_the_session_id() {
        let tmp = Tmp::new("empty-arg");
        let want = tmp.file("home/.claude/projects/-w/abc.jsonl", 0);
        let env = Env::from_pairs([
            ("HOME", tmp.0.join("home").into_os_string()),
            ("CLAUDE_CODE_SESSION_ID", "abc".into()),
        ]);
        let got = handoff(&args(&[""]), &env).unwrap();
        assert_eq!(
            got.prompt,
            format!("Read {} for context on the previous task.", want.display())
        );
    }

    #[test]
    fn bad_arguments_give_usage() {
        for bad in [
            &["--agent"][..],
            &["--agent", "codex"],
            &["a", "b"],
            &["-x"],
            &["--agent", "pi", "a", "b"],
            &["a", "--agent", "pi"],
        ] {
            let err = handoff(&args(bad), &Env::default()).unwrap_err();
            assert!(matches!(err, Error::Usage(_)), "{bad:?}");
        }
    }

    #[test]
    fn usage_text_starts_and_ends_like_the_header() {
        assert!(HANDOFF_USAGE.starts_with("Print a prompt that points"));
        assert!(HANDOFF_USAGE.ends_with("bad arguments"));
    }

    #[test]
    fn prompt_quotes_whitespace_paths() {
        assert_eq!(
            prompt_for(Path::new("/a b/c.jsonl")),
            "Read \"/a b/c.jsonl\" for context on the previous task."
        );
        assert_eq!(
            prompt_for(Path::new("/a/c.jsonl")),
            "Read /a/c.jsonl for context on the previous task."
        );
    }

    #[test]
    fn newest_is_strict_and_first_wins_ties() {
        let t = Tmp::new("newest");
        t.file("p/a.jsonl", 10);
        let b = t.file("p/b.jsonl", 5);
        t.file("p/c.jsonl", 5);
        t.file("p/.hidden.jsonl", 0);
        t.file("p/d.txt", 0);
        assert_eq!(newest_in(&t.0.join("p")), Some(b));
        assert_eq!(newest_in(&t.0.join("missing")), None);
    }

    #[test]
    fn id_lookup_handles_pi_prefix_and_order() {
        let t = Tmp::new("id");
        let plain = t.file("p1/abc.jsonl", 0);
        let pi = t.file("p2/2025_abc.jsonl", 0);
        assert_eq!(transcript_for_id(&t.0, "abc"), Some(plain.clone()));
        std::fs::remove_file(&plain).unwrap();
        assert_eq!(transcript_for_id(&t.0, "abc"), Some(pi));
        assert_eq!(transcript_for_id(&t.0, "nope"), None);
    }

    #[test]
    fn find_by_directory_uses_pwd_and_reports_misses() {
        let t = Tmp::new("cwd");
        let home = t.0.join("home");
        let want = t.file("home/.claude/projects/-work-app/s.jsonl", 0);
        let env = Env::from_pairs([("HOME", home.as_os_str()), ("PWD", OsStr::new("/work/app"))]);
        let got = handoff(&[], &env).unwrap();
        assert_eq!(
            got,
            Handoff {
                prompt: prompt_for(&want)
            }
        );
        let env = Env::from_pairs([("HOME", home.as_os_str()), ("PWD", OsStr::new("/x"))]);
        let err = handoff(&[], &env).unwrap_err();
        assert_eq!(
            err.to_string(),
            "agent-deck handoff: no Claude Code session found for /x"
        );
    }

    #[test]
    fn without_home_the_current_directory_is_never_searched() {
        let env = Env::default();
        assert_eq!(projects_dir(AgentKind::Claude, &env), None);
        assert_eq!(projects_dir(AgentKind::Pi, &env), None);
        assert_eq!(
            handoff(&args(&["zz"]), &env).unwrap_err().to_string(),
            "agent-deck handoff: HOME is not set"
        );
        // A config folder needs no HOME.
        let env = Env::from_pairs([("CLAUDE_CONFIG_DIR", "/c")]);
        assert_eq!(
            projects_dir(AgentKind::Claude, &env),
            Some(PathBuf::from("/c/projects"))
        );
    }

    #[test]
    fn a_transcript_path_with_control_characters_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("a\x1b]0;x\x07b.jsonl");
        std::fs::write(&bad, "").unwrap();
        let err = handoff(&args(&[bad.to_str().unwrap()]), &Env::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "agent-deck handoff: the transcript path has control characters in it"
        );
    }

    #[test]
    fn id_errors_and_opencode() {
        let env = Env::from_pairs([("HOME", "/nonexistent")]);
        let e = |a: &[&str]| handoff(&args(a), &env).unwrap_err().to_string();
        assert_eq!(e(&["a/b"]), "agent-deck handoff: not a session id: a/b");
        assert_eq!(
            e(&["zz"]),
            "agent-deck handoff: no Claude Code session with id zz"
        );
        assert_eq!(
            e(&["--agent", "pi", "zz"]),
            "agent-deck handoff: no Pi session with id zz"
        );
        assert!(e(&["--agent", "opencode", "zz"]).starts_with("agent-deck export: "));
    }

    #[test]
    fn jsonl_file_argument_is_made_absolute() {
        let t = Tmp::new("file");
        let f = t.file("x.jsonl", 0);
        let got = handoff(
            &args(&["--agent", "opencode", f.to_str().unwrap()]),
            &Env::default(),
        );
        let canon = std::fs::canonicalize(&f).unwrap();
        assert_eq!(got.unwrap().prompt, prompt_for(&canon));
    }
}
