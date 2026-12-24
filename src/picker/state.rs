//! The agent launched last time, remembered between runs.

use std::fs;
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

/// The remembered agent name, `None` when there is none or it cannot be read.
pub fn read_last(env: &Env) -> Option<String> {
    let text = fs::read_to_string(state_file(env)).ok()?;
    let name = text.trim_end_matches('\n');
    (!name.is_empty()).then(|| name.to_string())
}

/// Remember the agent being launched. A failed write is ignored.
pub fn remember(env: &Env, name: &str) {
    let file = state_file(env);
    let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) else {
        return;
    };
    let _ = fs::create_dir_all(dir);
    let _ = fs::write(&file, format!("{name}\n"));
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
