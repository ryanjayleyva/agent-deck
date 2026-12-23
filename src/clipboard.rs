//! Copy text with whichever clipboard tool this system has.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::env::Env;

/// Clipboard tools in the order they are tried, with their arguments.
const TOOLS: [(&str, &[&str]); 4] = [
    ("pbcopy", &[]),
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("xsel", &["--clipboard", "--input"]),
];

/// First executable called `name` in the `PATH` of `env`.
fn find_on_path(env: &Env, name: &str) -> Option<PathBuf> {
    let path = env.get("PATH")?;
    std::env::split_paths(path)
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.join(name))
        .find(|p| is_executable(p))
}

/// True for a regular file with an execute bit.
fn is_executable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Copy `text` (no trailing newline added) with the first tool found on `PATH`.
/// Returns true only when that tool ran and exited successfully.
pub fn copy(env: &Env, text: &str) -> bool {
    let Some((tool, args)) = TOOLS
        .iter()
        .find_map(|(name, args)| find_on_path(env, name).map(|p| (p, *args)))
    else {
        return false;
    };
    let Ok(mut child) = Command::new(tool).args(args).stdin(Stdio::piped()).spawn() else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_tool_on_path_copies_nothing() {
        assert!(!copy(&Env::from_pairs([("PATH", "/nonexistent")]), "x"));
        assert!(!copy(&Env::default(), "x"));
    }
}
