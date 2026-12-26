//! The `agents.conf` file: one agent per line.

use std::path::{Path, PathBuf};

use crate::env::Env;
use crate::error::{Error, Result};

/// The agents.conf that ships with agent-deck, used when there is no other.
pub const EMBEDDED_CONFIG: &str = include_str!("../../agents.conf");

/// One line of agents.conf: `Display name|binary[,alt-binary]|url[|description[|args hint]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentDef {
    /// The first field: the agent's name as the list shows it.
    pub name: String,
    /// The binaries to look for on PATH, in order.
    pub candidates: Vec<String>,
    /// Third field. Required so existing files still parse; nothing shows or opens it any more.
    pub url: String,
    /// Shown under the list for the selected row. Empty when the line has none.
    pub description: String,
    /// Shown when ctrl+e asks for arguments. Empty when the line has none.
    pub hint: String,
}

/// The agents of a config file, sorted, and how many lines were malformed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Sorted as the shell sorts the whole lines, ignoring case.
    pub agents: Vec<AgentDef>,
    /// Lines left out of `agents` for the wrong field count or an empty name, binary or url.
    pub skipped: usize,
}

/// Parse the text of an agents.conf. Blank lines and lines starting with `#` are
/// ignored; a line with fewer than three or more than five fields, or an empty
/// name, binary or url, is counted in `skipped`.
pub fn parse(text: &str) -> Config {
    let mut lines: Vec<&str> = text
        .split('\n')
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    // Stable, so lines equal ignoring case keep their file order.
    lines.sort_by_cached_key(|l| l.to_lowercase());

    let mut agents = Vec::new();
    let mut skipped = 0;
    for line in lines {
        let fields: Vec<&str> = line.split('|').collect();
        if !(3..=5).contains(&fields.len()) || fields[..3].iter().any(|f| f.is_empty()) {
            skipped += 1;
            continue;
        }
        agents.push(AgentDef {
            name: fields[0].to_string(),
            candidates: fields[1]
                .split(',')
                .filter(|c| !c.is_empty())
                .map(String::from)
                .collect(),
            url: fields[2].to_string(),
            description: fields.get(3).unwrap_or(&"").to_string(),
            hint: fields.get(4).unwrap_or(&"").to_string(),
        });
    }
    Config { agents, skipped }
}

/// Read the config. `path` is `--config`; without it the file is
/// `$XDG_CONFIG_HOME/agent-deck/agents.conf` (default `~/.config/agent-deck/`) when it
/// exists, else the embedded one. A `--config` file that cannot be read is an error.
pub(crate) fn load_config(path: Option<&Path>, env: &Env) -> Result<Config> {
    if let Some(path) = path {
        let text = std::fs::read_to_string(path).map_err(|_| {
            Error::Failed(format!(
                "agent-deck: cannot read agents file: {}",
                path.display()
            ))
        })?;
        return Ok(parse(&text));
    }
    let user_file = env
        .get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env.get("HOME").map(|h| Path::new(h).join(".config")))
        .map(|dir| dir.join("agent-deck/agents.conf"));
    let text = user_file.and_then(|f| std::fs::read_to_string(f).ok());
    Ok(parse(text.as_deref().unwrap_or(EMBEDDED_CONFIG)))
}

/// The first of `candidates` that is an executable on PATH.
pub fn installed_binary(env: &Env, candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .find(|c| env.find_executable(c).is_some())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn names(c: &Config) -> Vec<&str> {
        c.agents.iter().map(|a| a.name.as_str()).collect()
    }

    fn one(line: &str) -> Option<AgentDef> {
        parse(line).agents.into_iter().next()
    }

    #[test]
    fn three_fields_leave_description_and_hint_empty() {
        let a = one("A|a|http://a").unwrap();
        assert_eq!((a.name.as_str(), a.url.as_str()), ("A", "http://a"));
        assert_eq!((a.description.as_str(), a.hint.as_str()), ("", ""));
    }

    #[test]
    fn five_fields() {
        let a = one("A|a|u|desc|--hint x").unwrap();
        assert_eq!(
            (a.description.as_str(), a.hint.as_str()),
            ("desc", "--hint x")
        );
    }

    #[test]
    fn trailing_empty_fields_count_as_fields() {
        // zsh gives 4, 5 and 6 fields for these.
        assert_eq!(parse("a|b|c|").skipped, 0);
        assert_eq!(parse("a|b|c||").skipped, 0);
        assert_eq!(parse("a|b|c|||").skipped, 1);
        assert_eq!(parse("a|b|c|d||").skipped, 1);
        assert_eq!(parse("a|b|c|d|").skipped, 0);
    }

    #[test]
    fn empty_description_with_hint() {
        let a = one("a|b|c||hint").unwrap();
        assert_eq!((a.description.as_str(), a.hint.as_str()), ("", "hint"));
    }

    #[test]
    fn empty_name_binary_or_url_is_skipped() {
        for line in ["|b|c", "a||c", "a|b|", "||"] {
            let c = parse(line);
            assert_eq!((c.agents.len(), c.skipped), (0, 1), "{line}");
        }
    }

    #[test]
    fn too_few_or_too_many_fields_are_skipped() {
        for line in ["a", "a|b", "a|b|c|d|e|f"] {
            assert_eq!(parse(line).skipped, 1, "{line}");
        }
    }

    #[test]
    fn comments_and_blank_lines_are_ignored_not_skipped() {
        let c = parse("# a|b|c\n\n   \n\t\nA|a|u\n");
        assert_eq!((names(&c), c.skipped), (vec!["A"], 0));
    }

    #[test]
    fn indented_comment_is_a_line() {
        assert_eq!(names(&parse(" # a|b|c")), [" # a"]);
    }

    #[test]
    fn candidates_split_on_commas_dropping_empty_ones() {
        assert_eq!(one("A|x,y|u").unwrap().candidates, ["x", "y"]);
        assert_eq!(one("A|,x,,y,|u").unwrap().candidates, ["x", "y"]);
        assert!(one("A|,|u").unwrap().candidates.is_empty());
    }

    #[test]
    fn sorts_whole_lines_ignoring_case() {
        let c = parse("b|x|u\nB|x|u\nA b|x|u\na|x|u\na-b|x|u\na|y|u");
        let lines: Vec<_> = c
            .agents
            .iter()
            .map(|a| (a.name.as_str(), a.candidates[0].as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                ("A b", "x"),
                ("a-b", "x"),
                ("a", "x"),
                ("a", "y"),
                ("b", "x"),
                ("B", "x")
            ]
        );
    }

    #[test]
    fn no_trailing_newline_and_empty_text() {
        assert_eq!(parse("A|a|u").agents.len(), 1);
        assert_eq!(
            parse(""),
            Config {
                agents: vec![],
                skipped: 0
            }
        );
    }

    #[test]
    fn embedded_config_has_three_agents() {
        let c = parse(EMBEDDED_CONFIG);
        assert_eq!(names(&c), ["Claude Code", "OpenCode", "Pi"]);
        assert_eq!(c.skipped, 0);
        assert!(
            c.agents
                .iter()
                .all(|a| !a.hint.is_empty() && a.description.is_empty())
        );
    }

    #[test]
    fn lookup_order() {
        let dir = tempfile::tempdir().unwrap();
        let xdg = dir.path().join("xdg");
        let home = dir.path().join("home");
        std::fs::create_dir_all(xdg.join("agent-deck")).unwrap();
        std::fs::create_dir_all(home.join(".config/agent-deck")).unwrap();
        std::fs::write(xdg.join("agent-deck/agents.conf"), "X|x|u").unwrap();
        std::fs::write(home.join(".config/agent-deck/agents.conf"), "H|h|u").unwrap();
        let explicit = dir.path().join("my.conf");
        std::fs::write(&explicit, "E|e|u").unwrap();
        let env = Env::from_pairs([
            ("XDG_CONFIG_HOME", xdg.as_os_str()),
            ("HOME", home.as_os_str()),
        ]);

        assert_eq!(names(&load_config(Some(&explicit), &env).unwrap()), ["E"]);
        assert_eq!(names(&load_config(None, &env).unwrap()), ["X"]);
        let env = Env::from_pairs([("HOME", home.as_os_str())]);
        assert_eq!(names(&load_config(None, &env).unwrap()), ["H"]);
        let env = Env::from_pairs([("HOME", dir.path().join("none").as_os_str())]);
        assert_eq!(load_config(None, &env).unwrap().agents.len(), 3);
        assert_eq!(load_config(None, &Env::default()).unwrap().agents.len(), 3);
    }

    #[test]
    fn unreadable_config_file_is_an_error() {
        let path = Path::new("/nonexistent/agents.conf");
        let err = load_config(Some(path), &Env::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "agent-deck: cannot read agents file: /nonexistent/agents.conf"
        );
    }

    #[test]
    fn config_without_valid_agents_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("c");
        std::fs::write(&f, "bad\n").unwrap();
        let c = load_config(Some(&f), &Env::default()).unwrap();
        assert_eq!((c.agents.len(), c.skipped), (0, 1));
    }

    #[test]
    fn installed_binary_takes_first_executable_on_path() {
        let dir = tempfile::tempdir().unwrap();
        for (name, mode) in [("second", 0o755), ("plain", 0o644)] {
            let p = dir.path().join(name);
            std::fs::write(&p, "").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let env = Env::from_pairs([("PATH", dir.path().as_os_str())]);
        let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            installed_binary(&env, &list(&["first", "second"])).as_deref(),
            Some("second")
        );
        assert_eq!(installed_binary(&env, &list(&["plain", "first"])), None);
        assert_eq!(installed_binary(&env, &[]), None);
    }
}
