//! The ways to install an agent on macOS: what `install.sh <binary> --options` lists.

use crate::env::Env;

/// A way to get an agent: the two installers, or its install page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Brew,
    Curl,
    /// The agent's install page. [`options`] never returns it; the install menu adds it.
    Docs,
}

/// One way to install an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Method {
    pub way: Way,
    /// The command shown to the user, such as `brew install --cask claude-code`.
    pub command: String,
}

/// Why no options can be listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionsError {
    /// The binary is not in the table (the shell exits 1).
    UnknownAgent(String),
}

impl std::fmt::Display for OptionsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownAgent(binary) => write!(f, "mac.sh: unknown agent: {binary}"),
        }
    }
}

impl std::error::Error for OptionsError {}

/// Homebrew package (`cask:` prefix for a cask) and installer URL, per binary. Every row has
/// both, so the shell's exit 2 (no automated install) cannot happen with this table.
fn sources(binary: &str) -> Option<(&'static str, &'static str)> {
    match binary {
        "claude" => Some(("cask:claude-code", "https://claude.ai/install.sh")),
        "opencode" => Some(("opencode", "https://opencode.ai/install")),
        "pi" => Some(("pi-coding-agent", "https://pi.dev/install.sh")),
        _ => None,
    }
}

/// The install methods for `binary`, brew first. Brew counts only when it is on `PATH`; curl is
/// always listed, as in the shell, which never checks for it.
pub fn options(binary: &str, env: &Env) -> Result<Vec<Method>, OptionsError> {
    let (package, url) =
        sources(binary).ok_or_else(|| OptionsError::UnknownAgent(binary.to_string()))?;
    let mut methods = Vec::new();
    if env.find_executable("brew").is_some() {
        let command = match package.strip_prefix("cask:") {
            Some(cask) => format!("brew install --cask {cask}"),
            None => format!("brew install {package}"),
        };
        methods.push(Method {
            way: Way::Brew,
            command,
        });
    }
    methods.push(Method {
        way: Way::Curl,
        command: format!("curl -fsSL {url} | bash"),
    });
    Ok(methods)
}

/// A `PATH` of just `dir`, with a stub `brew` in it when `brew` is true. For tests.
#[cfg(test)]
pub(crate) fn env_with_brew(dir: &tempfile::TempDir, brew: bool) -> Env {
    use std::os::unix::fs::PermissionsExt;
    if brew {
        let p = dir.path().join("brew");
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    Env::from_pairs([("PATH", dir.path().as_os_str())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_with_brew_lists_cask_then_curl() {
        let dir = tempfile::tempdir().unwrap();
        let got = options("claude", &env_with_brew(&dir, true)).unwrap();
        let lines: Vec<_> = got.iter().map(|m| (m.way, m.command.as_str())).collect();
        assert_eq!(
            lines,
            [
                (Way::Brew, "brew install --cask claude-code"),
                (Way::Curl, "curl -fsSL https://claude.ai/install.sh | bash"),
            ]
        );
    }

    #[test]
    fn without_brew_only_curl() {
        let dir = tempfile::tempdir().unwrap();
        let got = options("pi", &env_with_brew(&dir, false)).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].way, Way::Curl);
    }

    #[test]
    fn plain_package_is_not_a_cask() {
        let dir = tempfile::tempdir().unwrap();
        let got = options("opencode", &env_with_brew(&dir, true)).unwrap();
        assert_eq!(got[0].command, "brew install opencode");
    }

    #[test]
    fn unknown_agent_is_an_error() {
        let err = options("nope", &Env::default()).unwrap_err();
        assert_eq!(err, OptionsError::UnknownAgent("nope".into()));
    }
}
