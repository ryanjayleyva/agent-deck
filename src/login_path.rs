//! The PATH of the user's own interactive login shell, so agents installed through
//! `~/.zshrc` or `~/.bashrc` exports are found when the popup was started with a bare PATH.
//! The shell is asked once, with a time limit and a cap on how much of its output is read.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::env::Env;

/// How long the shell may take before it is killed and the current PATH is kept.
const TIMEOUT: Duration = Duration::from_secs(3);
/// How much of the shell's output is read.
const CAP: usize = 64 * 1024;
/// How long the reader gets to copy the last output after the shell has exited. It ends
/// at once when the pipe closes, so this is only paid when a background process keeps the
/// pipe open, and it is long enough to survive a machine that is busy.
const DRAIN: Duration = Duration::from_secs(1);

/// The markers around the PATH in the shell's output, so noise from a startup file is skipped.
/// They keep the shell launcher's names, because the comparison tests feed both the same output.
const START: &[u8] = b"__REX_PATH__";
const END: &[u8] = b"__REX_END__";

/// The PATH `$SHELL` (else the `zsh` on PATH) reports, or `None` to keep the current one.
/// The shell runs with this process's environment; `env` only picks the shell.
pub fn login_path(env: &Env) -> Option<OsString> {
    login_path_within(env, TIMEOUT)
}

fn login_path_within(env: &Env, timeout: Duration) -> Option<OsString> {
    let shell = pick_shell(env)?;
    let before = if shell.file_name().is_some_and(|n| n == "bash") {
        r#"[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"; "#
    } else {
        ""
    };
    let script = format!(r#"{before}printf "\n__REX_PATH__%s__REX_END__\n" "$PATH""#);
    let mut child = Command::new(shell)
        .args(["-lic", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    // The reader keeps what it has read where this thread can see it, so a valid answer
    // is not lost when a startup file leaves a background process holding the pipe open.
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (done, finished) = mpsc::channel();
    let sink = Arc::clone(&seen);
    // shortcut: a grandchild that keeps the pipe open keeps this thread alive until it exits.
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut chunk) {
            let Ok(mut all) = sink.lock() else { break };
            let room = CAP.saturating_sub(all.len());
            if n == 0 || room == 0 {
                break;
            }
            all.extend_from_slice(&chunk[..n.min(room)]);
        }
        let _ = done.send(());
    });
    // Wait for the shell to exit, but not past the limit. Kill and reap on every path, so a
    // hung shell is gone and leaves no zombie. The exit status is not looked at, as the
    // script's pipeline did not look at it either.
    let deadline = Instant::now() + timeout;
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
    // The shell is gone, so what it wrote is in the pipe; give the reader a moment to copy it.
    let _ = finished.recv_timeout(DRAIN);
    let out = seen.lock().ok()?;
    parse(&out)
}

/// `$SHELL` when it is an absolute path to an executable file, else `zsh` on PATH.
fn pick_shell(env: &Env) -> Option<PathBuf> {
    env.get("SHELL")
        .map(PathBuf::from)
        .filter(|s| {
            s.is_absolute()
                && std::fs::metadata(s)
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .or_else(|| env.find_executable("zsh"))
}

/// The last non-empty `__REX_PATH__...__REX_END__` line.
fn parse(out: &[u8]) -> Option<OsString> {
    let line = out
        .split(|&b| b == b'\n')
        .rev()
        .find_map(|l| l.strip_prefix(START)?.strip_suffix(END))?;
    (!line.is_empty()).then(|| OsString::from_vec(line.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::time::Instant;

    fn stub(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    /// Ask with the real limit, which a busy machine running many tests at once can need.
    fn ask(shell: &Path) -> Option<OsString> {
        ask_within(shell, TIMEOUT)
    }

    fn ask_within(shell: &Path, timeout: Duration) -> Option<OsString> {
        let env = Env::from_pairs([
            ("SHELL", shell.as_os_str()),
            ("PATH", "/nonexistent".as_ref()),
        ]);
        login_path_within(&env, timeout)
    }

    fn marker(path: &str) -> String {
        format!("printf '\\n__REX_PATH__%s__REX_END__\\n' '{path}'")
    }

    #[test]
    fn the_marker_between_noise_is_found() {
        let d = tempfile::tempdir().unwrap();
        let s = stub(
            d.path(),
            "sh1",
            &format!("echo noise\n{}\necho after", marker("/a:/b")),
        );
        assert_eq!(ask(&s), Some("/a:/b".into()));
    }

    #[test]
    fn the_last_marker_wins() {
        let d = tempfile::tempdir().unwrap();
        let s = stub(
            d.path(),
            "sh1",
            &format!("{}\n{}", marker("/first"), marker("/second")),
        );
        assert_eq!(ask(&s), Some("/second".into()));
    }

    #[test]
    fn empty_missing_and_failing_keep_the_current_path() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(ask(&stub(d.path(), "e", &marker(""))), None);
        assert_eq!(ask(&stub(d.path(), "n", "echo nothing")), None);
        assert_eq!(ask(&stub(d.path(), "f", "exit 1")), None);
        // A marker followed by a failure still counts, as in the script.
        assert_eq!(
            ask(&stub(d.path(), "g", &format!("{}\nexit 1", marker("/x")))),
            Some("/x".into())
        );
    }

    #[test]
    fn a_shell_that_hangs_is_killed_at_the_limit() {
        let d = tempfile::tempdir().unwrap();
        let pid = d.path().join("pid");
        let s = stub(
            d.path(),
            "h",
            &format!("echo $$ > {}\nexec sleep 30", pid.display()),
        );
        let start = Instant::now();
        assert_eq!(ask_within(&s, Duration::from_millis(500)), None);
        // Far below the 30 s the shell would sleep; the bound allows for a loaded machine.
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        let pid = std::fs::read_to_string(&pid).unwrap();
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!alive.success(), "the shell is still running");
    }

    #[test]
    fn a_background_process_holding_the_pipe_does_not_lose_the_answer() {
        let d = tempfile::tempdir().unwrap();
        // The way a daemon started from ~/.zshrc keeps the shell's output open.
        let s = stub(d.path(), "bg", &format!("sleep 20 &\n{}", marker("/kept")));
        let start = Instant::now();
        assert_eq!(ask(&s), Some("/kept".into()));
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{:?}",
            start.elapsed()
        );
    }

    #[test]
    fn a_relative_or_non_executable_shell_is_ignored() {
        let d = tempfile::tempdir().unwrap();
        let plain = d.path().join("plain");
        std::fs::write(&plain, "#!/bin/sh\n").unwrap();
        // A relative path to a real executable (tests run in the crate root) is still ignored.
        for shell in [
            plain.as_os_str(),
            ".githooks/pre-commit".as_ref(),
            d.path().as_os_str(),
        ] {
            let env = Env::from_pairs([("SHELL", shell), ("PATH", "/nonexistent".as_ref())]);
            assert_eq!(pick_shell(&env), None, "{shell:?}");
        }
        // The fallback is the zsh on PATH.
        let z = stub(d.path(), "zsh", "");
        let env = Env::from_pairs([("SHELL", "sh"), ("PATH", d.path().to_str().unwrap())]);
        assert_eq!(pick_shell(&env), Some(z));
    }

    #[test]
    fn a_shell_called_bash_sources_bashrc_first() {
        let d = tempfile::tempdir().unwrap();
        let b = stub(
            d.path(),
            "bash",
            "printf '%s' \"$2\" > \"$(dirname \"$0\")/arg\"",
        );
        ask(&b);
        let arg = std::fs::read_to_string(d.path().join("arg")).unwrap();
        assert!(
            arg.starts_with(r#"[ -f "$HOME/.bashrc" ] && . "$HOME/.bashrc"; printf"#),
            "{arg}"
        );
        let o = stub(
            d.path(),
            "other",
            "printf '%s' \"$2\" > \"$(dirname \"$0\")/arg2\"",
        );
        ask(&o);
        assert!(
            std::fs::read_to_string(d.path().join("arg2"))
                .unwrap()
                .starts_with("printf")
        );
    }

    #[test]
    fn output_past_the_cap_is_not_read() {
        let d = tempfile::tempdir().unwrap();
        // The marker sits after more than the cap, so it is never seen.
        let body = format!("head -c 200000 /dev/zero | tr '\\0' x\n{}", marker("/late"));
        assert_eq!(ask(&stub(d.path(), "big", &body)), None);
        let s = stub(d.path(), "y", "exec yes aaaaaaaaaaaaaaaaaaaa");
        let start = Instant::now();
        assert_eq!(ask_within(&s, Duration::from_millis(500)), None);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
