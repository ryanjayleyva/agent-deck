//! Copy text with `pbcopy`, the macOS clipboard tool.

use std::io::Write;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::env::Env;

/// How long a tool may take before it is stopped. A tool that hangs must not freeze the
/// screen, which is in raw mode while it runs.
const TIMEOUT: Duration = Duration::from_secs(3);

/// Copy `text` (no trailing newline added) with the `pbcopy` found on `PATH`.
/// Returns true only when it ran and exited successfully in time. Its output is
/// discarded so it cannot draw on the screen.
///
/// shortcut: the text is written before the wait starts, so a tool that never reads and
/// a text over the pipe size (64 KiB) would block; the prompts are far shorter.
pub fn copy(env: &Env, text: &str) -> bool {
    let Some(tool) = env.find_executable("pbcopy") else {
        return false;
    };
    let Ok(mut child) = Command::new(tool)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success() && wrote,
            Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `pbcopy` made of `script` in a folder that is the whole `PATH`.
    fn tool(script: &str) -> (tempfile::TempDir, Env) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pbcopy");
        std::fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let env = Env::from_pairs([("PATH", dir.path().as_os_str())]);
        (dir, env)
    }

    #[test]
    fn a_tool_that_succeeds_gets_the_text_exactly() {
        let (dir, env) = tool("cat > \"$(dirname \"$0\")/got\"");
        assert!(copy(&env, "a\nb"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("got")).unwrap(),
            "a\nb"
        );
    }

    #[test]
    fn a_tool_that_fails_is_reported() {
        let (_dir, env) = tool("cat > /dev/null; echo oops >&2; exit 3");
        assert!(!copy(&env, "x"));
    }

    #[test]
    fn a_tool_that_hangs_is_stopped_after_the_timeout() {
        let (_dir, env) = tool("cat > /dev/null; exec sleep 120");
        let start = Instant::now();
        assert!(!copy(&env, "x"));
        // Spawning can stall for seconds while the oracle tests start shells in other threads,
        // so the bound only has to show that the 120 s sleep was not waited out.
        assert!(start.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn only_pbcopy_is_tried() {
        let (dir, _) = tool("exit 0");
        std::fs::rename(dir.path().join("pbcopy"), dir.path().join("xclip")).unwrap();
        let env = Env::from_pairs([("PATH", dir.path().as_os_str())]);
        assert!(!copy(&env, "x"));
    }

    #[test]
    fn no_tool_on_path_copies_nothing() {
        assert!(!copy(&Env::from_pairs([("PATH", "/nonexistent")]), "x"));
    }
}
