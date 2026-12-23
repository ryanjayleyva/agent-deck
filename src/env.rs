//! A snapshot of the process environment, built once and passed around.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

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
    /// the usual system folders, as bash does. Empty entries are not searched.
    pub fn find_executable(&self, name: &str) -> Option<PathBuf> {
        let path = self
            .get("PATH")
            .unwrap_or(OsStr::new("/usr/local/bin:/usr/bin:/bin"));
        std::env::split_paths(path)
            .filter(|d| !d.as_os_str().is_empty())
            .map(|d| d.join(name))
            .find(|p| is_executable(p))
    }

    /// Value of `key`, or `None` when it is unset or empty.
    pub fn get(&self, key: &str) -> Option<&OsStr> {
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
}
