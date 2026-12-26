//! The agent launched last time, remembered between runs.

use std::fs;
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use crate::env::Env;

/// `$XDG_STATE_HOME/agent-deck/last`, with `~/.local/state` as the default base.
/// With neither variable set it is an empty path, which nothing reads or writes.
pub fn state_file(env: &Env) -> PathBuf {
    let base = match (env.get("XDG_STATE_HOME"), env.get("HOME")) {
        (Some(xdg), _) => PathBuf::from(xdg),
        (None, Some(home)) => Path::new(home).join(".local/state"),
        (None, None) => return PathBuf::new(),
    };
    base.join("agent-deck/last")
}

/// The longest state file that is believed; an agent name is far shorter.
const MAX_STATE_BYTES: u64 = 1024;

/// The remembered agent name, `None` when there is none, it cannot be read, or the file is
/// too long or not text.
pub fn read_last(env: &Env) -> Option<String> {
    let mut text = String::new();
    // Opening a pipe would wait for a writer, which would hang the start of the picker.
    let path = state_file(env);
    if !fs::metadata(&path).ok()?.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let read = file.take(MAX_STATE_BYTES + 1).read_to_string(&mut text);
    if read.ok()? as u64 > MAX_STATE_BYTES {
        return None;
    }
    let name = text.trim_end_matches('\n');
    (!name.is_empty()).then(|| name.to_string())
}

/// Remember the agent being launched. A failed write is ignored. The file is replaced in one
/// step and never written through a link.
pub fn remember(env: &Env, name: &str) {
    let file = state_file(env);
    let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) else {
        return;
    };
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir);
    let _ = crate::fsutil::write_private(&file, format!("{name}\n").as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("agent-deck-state-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn xdg(dir: &Path) -> Env {
        Env::from_pairs([("XDG_STATE_HOME", dir.as_os_str())])
    }

    #[test]
    fn default_path_comes_from_home() {
        let env = Env::from_pairs([("HOME", "/home/me")]);
        assert_eq!(
            state_file(&env),
            Path::new("/home/me/.local/state/agent-deck/last")
        );
    }

    #[test]
    fn xdg_state_home_wins_over_home() {
        let env = Env::from_pairs([("XDG_STATE_HOME", "/x"), ("HOME", "/home/me")]);
        assert_eq!(state_file(&env), Path::new("/x/agent-deck/last"));
    }

    #[test]
    fn no_home_means_nothing_is_read_or_written() {
        let env = Env::default();
        assert_eq!(state_file(&env), PathBuf::new());
        remember(&env, "claude");
        assert_eq!(read_last(&env), None);
    }

    #[test]
    fn round_trip_creates_the_folder() {
        let dir = temp_dir("round");
        let env = xdg(&dir.join("missing"));
        remember(&env, "claude");
        assert_eq!(read_last(&env), Some("claude".to_string()));
        assert_eq!(fs::read_to_string(state_file(&env)).unwrap(), "claude\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_reads_none() {
        let dir = temp_dir("none");
        assert_eq!(read_last(&xdg(&dir)), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn empty_and_newline_only_files_read_none() {
        let dir = temp_dir("empty");
        let env = xdg(&dir);
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        fs::write(state_file(&env), "").unwrap();
        assert_eq!(read_last(&env), None);
        fs::write(state_file(&env), "\n\n").unwrap();
        assert_eq!(read_last(&env), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn trailing_newlines_are_removed() {
        let dir = temp_dir("trail");
        let env = xdg(&dir);
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        fs::write(state_file(&env), "codex\n\n\n").unwrap();
        assert_eq!(read_last(&env), Some("codex".to_string()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn name_with_spaces_round_trips() {
        let dir = temp_dir("spaces");
        let env = xdg(&dir);
        remember(&env, "my agent  x");
        assert_eq!(read_last(&env), Some("my agent  x".to_string()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_text_or_far_too_long_reads_none() {
        let dir = temp_dir("bad");
        let env = xdg(&dir);
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        fs::write(state_file(&env), [0xff, 0xfe, b'x', b'\n']).unwrap();
        assert_eq!(read_last(&env), None);
        fs::write(state_file(&env), "x".repeat(5000)).unwrap();
        assert_eq!(read_last(&env), None);
        fs::write(state_file(&env), "x".repeat(1024)).unwrap();
        assert_eq!(read_last(&env), Some("x".repeat(1024)));
        // A folder where the file should be is not a file to read.
        fs::remove_file(state_file(&env)).unwrap();
        fs::create_dir(state_file(&env)).unwrap();
        assert_eq!(read_last(&env), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_pipe_in_place_of_the_file_reads_none_without_waiting() {
        let dir = temp_dir("pipe");
        let env = xdg(&dir);
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        let made = std::process::Command::new("/usr/bin/mkfifo")
            .arg(state_file(&env))
            .status()
            .unwrap();
        assert!(made.success());
        assert_eq!(read_last(&env), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remembering_replaces_a_link_and_keeps_its_target() {
        let dir = temp_dir("link");
        let env = xdg(&dir);
        let target = dir.join("precious");
        fs::write(&target, "keep me").unwrap();
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        std::os::unix::fs::symlink(&target, state_file(&env)).unwrap();
        remember(&env, "claude");
        assert_eq!(fs::read_to_string(&target).unwrap(), "keep me");
        assert_eq!(read_last(&env), Some("claude".to_string()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_state_is_private_and_a_crashed_write_does_not_matter() {
        let dir = temp_dir("private");
        let env = xdg(&dir);
        fs::create_dir_all(dir.join("agent-deck")).unwrap();
        // What a run that died while writing leaves behind.
        fs::write(
            dir.join(format!("agent-deck/.last.{}.tmp", std::process::id())),
            "cla",
        )
        .unwrap();
        remember(&env, "claude");
        assert_eq!(read_last(&env), Some("claude".to_string()));
        let mode = fs::metadata(state_file(&env)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unwritable_folder_is_ignored() {
        let dir = temp_dir("ro");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        let env = xdg(&dir.join("sub"));
        remember(&env, "claude");
        assert_eq!(read_last(&env), None);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
}
