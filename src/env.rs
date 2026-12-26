//! A snapshot of the process environment, built once and passed around.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Environment variables as seen at startup. An empty value counts as unset.
#[derive(Debug, Default, Clone)]
pub struct Env {
    vars: HashMap<OsString, OsString>,
}

impl Env {
    /// Snapshot the current process environment.
    pub fn from_process() -> Self {
        Self {
            vars: std::env::vars_os().collect(),
        }
    }

    /// Build an environment from pairs, for tests.
    pub fn from_pairs<K, V>(pairs: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<OsString>,
        V: Into<OsString>,
    {
        Self {
            vars: pairs
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        }
    }

    /// First executable file called `name` on `PATH`. With no `PATH` at all it looks in
    /// the usual system folders, as bash does. Only absolute entries are searched, so a
    /// `.` or `bin` in `PATH` cannot make a file in the current directory run, and a
    /// `name` with a `/` is never a command name.
    pub(crate) fn find_executable(&self, name: &str) -> Option<PathBuf> {
        if name.contains('/') {
            return None;
        }
        let path = self
            .get("PATH")
            .unwrap_or(OsStr::new("/usr/local/bin:/usr/bin:/bin"));
        std::env::split_paths(path)
            .filter(|d| d.is_absolute())
            .map(|d| d.join(name))
            .find(|p| is_executable(p))
    }

    /// The current directory as the user sees it. `$PWD` is used only when it is the same
    /// directory as the real one, so a stale value from the caller is never shown or passed
    /// on (zsh does the same at startup).
    pub(crate) fn working_directory(&self) -> Result<String> {
        use std::os::unix::fs::MetadataExt;
        let real = std::env::current_dir().map_err(|e| {
            Error::Failed(format!(
                "agent-deck: cannot read the current directory: {e}"
            ))
        })?;
        let same = |p: &str| {
            let (a, b) = (std::fs::metadata(p), std::fs::metadata(&real));
            matches!((a, b), (Ok(a), Ok(b)) if (a.dev(), a.ino()) == (b.dev(), b.ino()))
        };
        Ok(match self.get("PWD").and_then(|p| p.to_str()) {
            Some(pwd) if Path::new(pwd).is_absolute() && same(pwd) => pwd.to_string(),
            _ => real.to_string_lossy().into_owned(),
        })
    }

    /// Value of `key`, or `None` when it is unset or empty.
    pub(crate) fn get(&self, key: &str) -> Option<&OsStr> {
        self.vars
            .get(OsStr::new(key))
            .map(OsString::as_os_str)
            .filter(|v| !v.is_empty())
    }
}

/// True for a regular file with an execute bit.
fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_returns_set_value() {
        let env = Env::from_pairs([("HOME", "/home/me")]);
        assert_eq!(env.get("HOME"), Some(OsStr::new("/home/me")));
    }

    #[test]
    fn get_treats_empty_as_unset() {
        let env = Env::from_pairs([("XDG_CACHE_HOME", "")]);
        assert_eq!(env.get("XDG_CACHE_HOME"), None);
    }

    #[test]
    fn get_returns_none_when_missing() {
        assert_eq!(Env::default().get("HOME"), None);
    }

    #[test]
    fn find_executable_uses_system_folders_only_without_a_path() {
        assert!(Env::default().find_executable("sh").is_some());
        let set = Env::from_pairs([("PATH", "/nonexistent:")]);
        assert_eq!(set.find_executable("sh"), None);
    }

    #[test]
    fn find_executable_ignores_relative_entries_and_names_with_a_slash() {
        let relative = Env::from_pairs([("PATH", ".:bin:/nonexistent")]);
        assert_eq!(relative.find_executable("sh"), None);
        let usual = Env::from_pairs([("PATH", "/bin")]);
        assert!(usual.find_executable("sh").is_some());
        assert_eq!(usual.find_executable("/bin/sh"), None);
        assert_eq!(usual.find_executable("../bin/sh"), None);
    }

    #[test]
    fn pwd_is_used_only_when_it_is_the_real_current_directory() {
        let real = std::env::current_dir().unwrap();
        // A second name for the same directory is kept, as a shell keeps it.
        let tmp = tempfile::tempdir().unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let env = Env::from_pairs([("PWD", link.as_os_str())]);
        assert_eq!(env.working_directory().unwrap(), link.to_string_lossy());
        // A stale, missing, empty or different PWD is replaced by the real directory.
        for pwd in [Some("/no/such/place"), Some("/"), Some(""), Some("."), None] {
            let env = Env::from_pairs(pwd.map(|p| ("PWD", p)));
            assert_eq!(
                env.working_directory().unwrap(),
                real.to_string_lossy(),
                "PWD {pwd:?}"
            );
        }
    }
}
