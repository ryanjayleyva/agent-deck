//! Helpers shared by the integration tests.

use std::path::PathBuf;

/// The checkout of the shell launcher that the `*_shell` tests compare against.
///
/// Locally the tests skip, with a visible `SKIPPED` line, when `AGENT_DECK_SHELL_DIR`
/// is not set. When `CI` is set a missing or broken checkout fails the test instead,
/// so a green CI run always means the comparison really ran. Every successful call
/// prints a `shell-oracle:` line that the workflow counts.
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
