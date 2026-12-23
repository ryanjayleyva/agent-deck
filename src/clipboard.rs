//! Copy text with whichever clipboard tool this system has.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::env::Env;

/// Clipboard tools in the order they are tried, with their arguments.
const TOOLS: [(&str, &[&str]); 4] = [
    ("pbcopy", &[]),
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("xsel", &["--clipboard", "--input"]),
];

/// Copy `text` (no trailing newline added) with the first tool found on `PATH`.
/// Returns true only when that tool ran and exited successfully.
pub fn copy(env: &Env, text: &str) -> bool {
    let Some((tool, args)) = TOOLS
        .iter()
        .find_map(|(name, args)| env.find_executable(name).map(|p| (p, *args)))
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
    }
}
