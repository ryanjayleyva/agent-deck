//! Helpers shared by the integration tests.

use portable_pty::{PtyPair, PtySize, native_pty_system};
use std::path::PathBuf;
use std::time::Duration;

/// The checkout of the shell launcher that the `*_shell` tests compare against.
///
/// Locally the tests skip, with a visible `SKIPPED` line, when `AGENT_DECK_SHELL_DIR`
/// is not set. When `CI` is set a missing or broken checkout fails the test instead,
/// so a green CI run always means the comparison really ran. Every successful call
/// prints a `shell-oracle:` line that the workflow counts.
#[allow(dead_code)] // the pty-only tests do not compare with the shell
pub fn shell_dir() -> Option<PathBuf> {
    let Some(dir) = std::env::var_os("AGENT_DECK_SHELL_DIR").map(PathBuf::from) else {
        assert!(
            std::env::var_os("CI").is_none(),
            "AGENT_DECK_SHELL_DIR is not set in CI, so the shell comparison would be skipped"
        );
        eprintln!("SKIPPED: AGENT_DECK_SHELL_DIR is not set, nothing compared with the shell");
        return None;
    };
    assert!(
        dir.join("bin/agent-picker").is_file(),
        "AGENT_DECK_SHELL_DIR={} is not a checkout of the shell launcher",
        dir.display()
    );
    eprintln!("shell-oracle: {}", dir.display());
    Some(dir)
}

/// Open a pty, trying again a few times.
///
/// The frames tests open many ptys at once, and a busy macOS runner now and then
/// refuses one with a short-lived error. Only the opening is retried; what the
/// tests compare is untouched, and a pty that never opens still fails the test.
#[allow(dead_code)] // only the frames tests open ptys through this
pub fn open_pty(size: PtySize) -> PtyPair {
    let mut last = None;
    for _ in 0..20 {
        match native_pty_system().openpty(size) {
            Ok(pair) => return pair,
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    panic!("could not open a pty after 20 tries: {last:?}");
}

/// The shell's error prefixes (`handoff: ` at the start of a line, `opencode-export: `) and its
/// cache folder (`/rex-agent-launcher/opencode`) as agent-deck says them. Decided differences:
/// the shell's script names mean nothing now.
#[allow(dead_code)] // only the shell comparison tests use it
pub fn shell_messages_as_ours(s: &str) -> String {
    s.split_inclusive('\n')
        .map(|line| match line.strip_prefix("handoff: ") {
            Some(rest) => format!("agent-deck handoff: {rest}"),
            None => line.to_string(),
        })
        .collect::<String>()
        .replace("opencode-export: ", "agent-deck export: ")
        .replace("/rex-agent-launcher/opencode", "/agent-deck/opencode")
}
