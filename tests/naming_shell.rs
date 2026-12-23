//! Compares `naming` with the shell launcher. Skipped unless `AGENT_DECK_SHELL_DIR`
//! points at a checkout of the `shell-final` tag.

use std::path::Path;
use std::process::Command;

use agent_deck::naming::{claude_folder_name, pi_folder_name};

const INPUTS: &[&str] = &[
    "/Users/me/my.app",
    "/Users/me/my app",
    "/",
    "/Users/me/",
    "/Users/me//double",
    "/Users/me/r\u{e9}sum\u{e9}",
    "/Users/me/日本語",
    "/Users/me/emoji\u{1F600}dir",
    "/Users/me/e\u{301}x",
    "/Users/me/.hidden/dir",
    "/Users/me/with-dash_and_underscore",
    "relative/path",
    "C:\\Users\\me\\proj",
    "\\\\server\\share\\x",
    "/tmp/a:b",
    "//lead",
    ":x",
    "noslash",
];

/// Run `func` from `file` in zsh and return its output without the trailing newline.
fn shell(root: &Path, file: &str, func: &str, dir: &str) -> String {
    let script = format!("source {}/{file}; {func} \"$1\"", root.display());
    let out = Command::new("zsh")
        .args(["-c", &script, "_", dir])
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    assert!(out.status.success(), "{func} failed for {dir:?}");
    let text = String::from_utf8(out.stdout).expect("utf-8 output");
    text.strip_suffix('\n').unwrap_or(&text).to_string()
}

#[test]
fn folder_names_match_the_shell_launcher() {
    let Some(root) = std::env::var_os("AGENT_DECK_SHELL_DIR") else {
        return;
    };
    let root = Path::new(&root);
    for dir in INPUTS {
        assert_eq!(
            claude_folder_name(dir),
            shell(
                root,
                "sessions/claude.zsh",
                "claude_project_folder_for",
                dir
            ),
            "claude {dir:?}"
        );
        assert_eq!(
            pi_folder_name(dir),
            shell(root, "sessions/pi.zsh", "pi_project_folder_for", dir),
            "pi {dir:?}"
        );
    }
}
