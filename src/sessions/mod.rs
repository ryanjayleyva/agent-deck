//! Listing sessions and reading a title, a directory and the latest messages.

mod claude;
mod lines;
pub mod opencode;
mod pi;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::env::Env;
use crate::handoff::{Agent, projects_dir, sorted_entries};

/// One session file of an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Whose session it is.
    pub(crate) agent: Agent,
    /// Name of the project folder the file sits in.
    pub project: String,
    /// The session's transcript file.
    pub path: PathBuf,
    /// The session id, with control characters shown as spaces.
    pub id: String,
    /// When the file was last written.
    pub modified: SystemTime,
}

/// The id in a file name: Claude's is the whole name, Pi's follows the timestamp.
fn session_id(agent: Agent, file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let id = match (agent, stem.split_once('_')) {
        (Agent::Pi, Some((_, id))) => id,
        _ => &stem,
    };
    id.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The sessions of `agent`, newest first. A missing folder gives none. An
/// OpenCode session has no file: its `path` is empty, and the readers in
/// [`opencode`] take its id.
pub fn list(agent: Agent, env: &Env) -> Vec<Session> {
    if agent == Agent::OpenCode {
        return opencode::list(env);
    }
    let mut found = Vec::new();
    for dir in sorted_entries(&projects_dir(agent, env), |_| true) {
        if !dir.is_dir() {
            continue;
        }
        let project = dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for path in sorted_entries(&dir, |n| n.ends_with(".jsonl")) {
            // Plain files only: a symlink or a folder is not a session.
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if meta.is_file() {
                let id = session_id(agent, &path);
                found.push(Session {
                    agent,
                    project: project.clone(),
                    path,
                    id,
                    modified,
                });
            }
        }
    }
    found.sort_by_key(|s| std::cmp::Reverse(s.modified));
    found
}

/// The session's title: the one the agent gave it, else your first message.
/// Empty when it has neither.
pub fn title(agent: Agent, path: &Path) -> String {
    match agent {
        Agent::Claude => claude::title(path),
        Agent::Pi => pi::title(path),
        Agent::OpenCode => String::new(),
    }
}

/// The directory the session ran in, as written in the file. Empty when unknown.
pub fn project_directory(agent: Agent, path: &Path) -> String {
    match agent {
        Agent::Claude => claude::project_directory(path),
        Agent::Pi => pi::project_directory(path),
        Agent::OpenCode => String::new(),
    }
}

/// The last `count` messages as `you: ...` and `ai: ...` lines.
pub fn latest_messages(agent: Agent, path: &Path, count: usize) -> Vec<String> {
    match agent {
        Agent::Claude => claude::latest_messages(path, count),
        Agent::Pi => pi::latest_messages(path, count),
        Agent::OpenCode => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_id_follows_the_timestamp_for_pi_only() {
        let file = Path::new("p/2024-01-01_abc_def.jsonl");
        assert_eq!(session_id(Agent::Pi, file), "abc_def");
        assert_eq!(session_id(Agent::Claude, file), "2024-01-01_abc_def");
        assert_eq!(session_id(Agent::Pi, Path::new("p/plain.jsonl")), "plain");
        assert_eq!(session_id(Agent::Claude, Path::new("p/a\tb.jsonl")), "a b");
    }
}
