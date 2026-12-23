//! `agent-deck handoff`: build the prompt that points a new agent at an old session.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::env::Env;
use crate::error::{Error, Result};
use crate::naming::{claude_folder_name, pi_folder_name};

/// Usage text, the header comment of the shell script (no trailing newline).
pub const HANDOFF_USAGE: &str = r"Print a prompt that points a new agent at a previous Claude Code, OpenCode
or Pi session, and copy it to the clipboard.

Usage: handoff [--agent claude|opencode|pi] [session-id | transcript-file]

--agent says whose sessions an id or the current directory is looked up in. It
is Claude Code by default, and it makes no difference for a transcript file.

Paste the prompt into any agent that can read files and it picks up the task
from the earlier conversation. session-browser, next to this file, does the
same from a list of sessions.

Nothing is copied out of the session: the prompt only holds the path to its
transcript on this machine, and the transcript can contain anything that was
shown in that session, such as tokens. Check it before you point an agent you
don't trust at it. OpenCode keeps no transcript file, so for it a copy of the
session is written to the cache folder by opencode-export, next to this file.

A transcript file, which is one ending in .jsonl, is used as it is, with its
path made absolute. Without an argument, it uses the first of these:
  1. $CLAUDE_CODE_SESSION_ID, which is set inside a Claude Code session (Pi
     and OpenCode set nothing like it, so with them this is skipped)
  2. the most recently active session in the current directory

Exit statuses:
  1  no session found for that id or this directory, or bad arguments";

/// The finished prompt, ready to print and copy.
#[derive(Debug, PartialEq, Eq)]
pub struct Handoff {
    /// `Read <path> for context on the previous task.`
    pub prompt: String,
}

/// Whose sessions an id or the current directory is looked up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Agent {
    Claude,
    OpenCode,
    Pi,
}

impl Agent {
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

/// Fail with a plain `handoff: ...` message.
fn failed<T>(msg: String) -> Result<T> {
    Err(Error::Failed(msg))
}

/// Split the arguments into the agent and the optional session argument.
/// `--agent` is only recognized as the first argument, as in the shell.
fn parse_args(args: &[String]) -> Result<(Agent, Option<&str>)> {
    let mut agent = Agent::Claude;
    let mut rest = args;
    if rest.first().map(String::as_str) == Some("--agent") {
        agent = match rest.get(1).map(String::as_str) {
            Some("claude") => Agent::Claude,
            Some("opencode") => Agent::OpenCode,
            Some("pi") => Agent::Pi,
            _ => return usage(),
        };
        rest = &rest[2..];
    }
    if rest.len() > 1 || rest.first().is_some_and(|a| a.starts_with('-')) {
        return usage();
    }
    Ok((agent, rest.first().map(String::as_str)))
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
    fn usage_text_starts_and_ends_like_the_header() {
        assert!(HANDOFF_USAGE.starts_with("Print a prompt that points"));
        assert!(HANDOFF_USAGE.ends_with("bad arguments"));
    }
}
