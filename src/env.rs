//! A snapshot of the process environment, built once and passed around.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};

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

    /// Value of `key`, or `None` when it is unset or empty.
    pub fn get(&self, key: &str) -> Option<&OsStr> {
        self.vars
            .get(OsStr::new(key))
            .map(OsString::as_os_str)
            .filter(|v| !v.is_empty())
    }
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
}
