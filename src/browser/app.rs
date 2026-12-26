//! The `sessions` command: the keys, the clipboard and the loop around the frames.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::STANDARD};

use super::preview::PREVIEW_MESSAGES;
use super::render::{Details, Screen, render};
use super::{Browser, project_folder_for};
use crate::env::Env;
use crate::error::Result;
use crate::handoff::{AgentKind, handoff};
use crate::tui::keys::{Key, read_key};
use crate::tui::style::Style;
use crate::tui::term::{Terminal, draw};
use crate::{clipboard, opencode, sessions, text};

/// The agents with a section, in alphabetical order.
const AGENTS: [AgentKind; 3] = [AgentKind::Claude, AgentKind::OpenCode, AgentKind::Pi];

/// What the keys changed besides the selection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) previewing: bool,
    pub(crate) message: String,
    pub(crate) message_ok: bool,
    pub(crate) first_visible: usize,
}

/// What a key asks the loop to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    Quit,
    /// Copy the prompt for the selected session.
    Copy,
}

/// Act on a key: move the selection, toggle the preview, or ask for a copy or a quit.
/// The message is cleared first, as in the shell.
pub(crate) fn handle_key(browser: &mut Browser, state: &mut State, key: &Key) -> Action {
    state.message.clear();
    state.message_ok = false;
    match key {
        Key::Char('j') | Key::Down => browser.move_selection(1),
        Key::Char('k') | Key::Up => browser.move_selection(-1),
        Key::Char('g') => browser.select_first_listed(),
        Key::Char('G') => browser.select_last_listed(),
        Key::Char(' ') => state.previewing = !state.previewing,
        Key::Char('\n' | '\r') => return Action::Copy,
        Key::Escape if state.previewing => state.previewing = false,
        Key::Escape | Key::Char('q') => return Action::Quit,
        _ => {}
    }
    Action::None
}

/// The escape sequence that asks the terminal to set the clipboard to `text`.
pub(crate) fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", STANDARD.encode(text))
}

/// Every session of every agent, ordered, listed and selected. `cwd` decides which
/// project of each section comes first.
fn load(env: &Env, cwd: &str) -> Browser {
    let mut browser = Browser::new(AGENTS.to_vec());
    for agent in AGENTS {
        for s in sessions::list(agent, env) {
            let time = s
                .modified
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let reference = match agent {
                AgentKind::OpenCode => s.id.clone(),
                _ => s.path.to_string_lossy().into_owned(),
            };
            browser.add_session(agent, &s.project, &reference, &s.id, time);
        }
    }
    browser.order_projects(|agent| project_folder_for(agent, cwd));
    browser.build_view();
    browser.select_first_listed();
    browser
}

/// What was read from the sessions so far, kept between frames.
#[derive(Default)]
struct Cache {
    titles: HashMap<usize, String>,
    labels: HashMap<usize, String>,
    messages: HashMap<usize, Vec<String>>,
}

/// Reads titles, project directories and messages when a frame first needs them.
struct Reader<'a> {
    browser: &'a Browser,
    env: &'a Env,
    cache: &'a mut Cache,
}

impl Details for Reader<'_> {
    fn title(&mut self, session: usize) -> String {
        let Some(s) = self.browser.sessions.get(session) else {
            return String::new();
        };
        let env = self.env;
        self.cache
            .titles
            .entry(session)
            .or_insert_with(|| {
                let raw = match s.agent {
                    AgentKind::OpenCode => sessions::opencode::title(env, &s.reference),
                    agent => sessions::title(agent, Path::new(&s.reference)),
                };
                let one_line = text::scrub_control_chars(&raw);
                let words: Vec<&str> = one_line.split(' ').filter(|w| !w.is_empty()).collect();
                if words.is_empty() {
                    s.id.clone()
                } else {
                    words.join(" ")
                }
            })
            .clone()
    }

    fn project_label(&mut self, project: usize) -> String {
        let Some(p) = self.browser.projects.get(project) else {
            return String::new();
        };
        let newest = self.browser.sessions.get(p.newest_session);
        let env = self.env;
        self.cache
            .labels
            .entry(project)
            .or_insert_with(|| {
                let dir = match newest {
                    Some(s) if s.agent == AgentKind::OpenCode => {
                        sessions::opencode::project_directory(env, &s.reference)
                    }
                    Some(s) => sessions::project_directory(s.agent, Path::new(&s.reference)),
                    None => String::new(),
                };
                let dir = if dir.is_empty() { &p.folder } else { &dir };
                let dir = text::scrub_control_chars(dir);
                let home = env.get("HOME").and_then(|h| h.to_str()).unwrap_or("");
                match dir.strip_prefix(home) {
                    Some(rest)
                        if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) =>
                    {
                        format!("~{rest}")
                    }
                    _ => dir,
                }
            })
            .clone()
    }

    fn messages(&mut self, session: usize) -> Vec<String> {
        let Some(s) = self.browser.sessions.get(session) else {
            return Vec::new();
        };
        let env = self.env;
        self.cache
            .messages
            .entry(session)
            .or_insert_with(|| match s.agent {
                AgentKind::OpenCode => {
                    sessions::opencode::latest_messages(env, &s.reference, PREVIEW_MESSAGES)
                }
                agent => {
                    sessions::latest_messages(agent, Path::new(&s.reference), PREVIEW_MESSAGES)
                }
            })
            .clone()
    }
}

/// Copy the prompt for the selected session to the clipboard. Returns what to tell
/// the user and whether it went well.
fn copy_selected(browser: &Browser, env: &Env) -> (String, bool) {
    let Some(s) = browser.selected.and_then(|i| browser.sessions.get(i)) else {
        return (String::new(), false);
    };
    let built = match s.agent {
        AgentKind::OpenCode => opencode::export_session(env, &s.reference),
        _ => Ok(PathBuf::from(&s.reference)),
    }
    .and_then(|t| handoff(&[t.to_string_lossy().into_owned()], env));
    // `handoff` refuses a path with control characters, so the prompt is safe to send.
    let prompt = match built {
        Ok(h) if !h.prompt.is_empty() => h.prompt,
        Ok(_) => {
            return (
                "Could not build a prompt for this session.".to_string(),
                false,
            );
        }
        Err(e) => {
            let reason = text::scrub_control_chars(&e.to_string());
            return (format!("Could not build a prompt: {reason}"), false);
        }
    };
    let copied = clipboard::copy(env, &prompt);
    // Nothing to report if the terminal is gone; the next frame fails the same way.
    let _ = std::io::stdout().write_all(osc52(&prompt).as_bytes());
    // The terminal is asked to copy too, but whether it does cannot be seen.
    let message = if copied {
        "Copied to the clipboard"
    } else {
        "No clipboard tool worked, asked the terminal to copy"
    };
    (message.to_string(), true)
}

/// Run the browser on the terminal and return the exit code: 0 when you quit, 1 when
/// there are no sessions or you press Ctrl-C.
pub(crate) fn run(env: &Env) -> Result<i32> {
    let cwd = env.working_directory()?;
    let mut browser = load(env, &cwd);
    let style = Style::from_env(env);
    let mut terminal = Terminal::enter()?;
    if browser.sessions.is_empty() {
        let notice = format!(
            "No sessions found\n\n{}Press any key to close{}",
            style.dim, style.reset
        );
        draw(&notice)?;
        // A resize is not a key press.
        while read_key(&mut terminal)? == Some(Key::Resize) {}
        return Ok(1);
    }
    let mut state = State::default();
    let mut cache = Cache::default();
    loop {
        let (rows, columns) = terminal.size();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let screen = Screen {
            browser: &browser,
            style: &style,
            rows,
            columns,
            previewing: state.previewing,
            first_visible: state.first_visible,
            message: &state.message,
            message_ok: state.message_ok,
            now,
        };
        let mut reader = Reader {
            browser: &browser,
            env,
            cache: &mut cache,
        };
        let frame = render(&screen, &mut reader);
        state.first_visible = frame.first_visible;
        draw(&frame.text)?;

        let Some(key) = read_key(&mut terminal)? else {
            return Ok(i32::from(terminal.signaled()));
        };
        if key == Key::Resize {
            continue;
        }
        if key == Key::Char('\u{3}') {
            return Ok(1);
        }
        match handle_key(&mut browser, &mut state, &key) {
            Action::None => {}
            Action::Quit => return Ok(0),
            Action::Copy => {
                (state.message, state.message_ok) = copy_selected(&browser, env);
                std::io::stdout().flush()?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::Entry;

    fn browser() -> Browser {
        let mut b = Browser::new(vec![AgentKind::Claude]);
        b.add_session(AgentKind::Claude, "a", "r0", "i0", 2);
        b.add_session(AgentKind::Claude, "a", "r1", "i1", 1);
        b.order_projects(|_| String::new());
        b.build_view();
        b.select_first_listed();
        b
    }

    fn press(b: &mut Browser, s: &mut State, key: Key) -> Action {
        handle_key(b, s, &key)
    }

    #[test]
    fn keys_move_toggle_copy_and_quit() {
        let (mut b, mut s) = (browser(), State::default());
        assert_eq!(press(&mut b, &mut s, Key::Char('j')), Action::None);
        assert_eq!(b.selected, Some(1));
        press(&mut b, &mut s, Key::Up);
        assert_eq!(b.selected, Some(0));
        press(&mut b, &mut s, Key::Char('G'));
        assert_eq!(b.selected, Some(1));
        press(&mut b, &mut s, Key::Char('g'));
        assert_eq!(b.selected, Some(0));
        press(&mut b, &mut s, Key::Down);
        press(&mut b, &mut s, Key::Char('k'));
        assert_eq!(b.selected, Some(0));
        assert_eq!(press(&mut b, &mut s, Key::Char('\n')), Action::Copy);
        assert_eq!(press(&mut b, &mut s, Key::Char('\r')), Action::Copy);
        assert_eq!(press(&mut b, &mut s, Key::Char('q')), Action::Quit);
        assert_eq!(press(&mut b, &mut s, Key::Escape), Action::Quit);
        assert_eq!(press(&mut b, &mut s, Key::Char('x')), Action::None);
        assert_eq!(press(&mut b, &mut s, Key::Unknown), Action::None);
    }

    #[test]
    fn space_toggles_the_preview_and_escape_closes_it_first() {
        let (mut b, mut s) = (browser(), State::default());
        press(&mut b, &mut s, Key::Char(' '));
        assert!(s.previewing);
        assert_eq!(press(&mut b, &mut s, Key::Escape), Action::None);
        assert!(!s.previewing);
        press(&mut b, &mut s, Key::Char(' '));
        press(&mut b, &mut s, Key::Char(' '));
        assert!(!s.previewing);
    }

    #[test]
    fn every_key_resets_the_message() {
        let (mut b, mut s) = (browser(), State::default());
        s.message = "old".to_string();
        s.message_ok = true;
        press(&mut b, &mut s, Key::Char('x'));
        assert_eq!((s.message.as_str(), s.message_ok), ("", false));
    }

    #[test]
    fn osc52_wraps_base64_in_the_escape() {
        assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
        assert_eq!(osc52(""), "\x1b]52;c;\x07");
    }

    #[test]
    fn load_lists_sessions_with_the_current_project_first() {
        let home = std::env::temp_dir().join(format!("agent-deck-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (dir, file) in [("-x", "a.jsonl"), ("-y", "b.jsonl")] {
            let dir = home.join(".claude/projects").join(dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(file), "").unwrap();
        }
        std::fs::create_dir_all(home.join(".pi/agent/sessions/--y--")).unwrap();
        std::fs::write(home.join(".pi/agent/sessions/--y--/t_p.jsonl"), "").unwrap();
        let env = Env::from_pairs([("HOME", home.as_os_str())]);

        let b = load(&env, "/y");
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(b.sessions.len(), 3);
        let folders: Vec<&str> = b
            .project_order
            .iter()
            .map(|&p| b.projects[p].folder.as_str())
            .collect();
        assert_eq!(folders, ["-y", "-x", "--y--"]);
        assert_eq!(
            b.view
                .iter()
                .filter(|e| matches!(e, Entry::Section(_)))
                .count(),
            2
        );
        assert_eq!(b.selected.map(|s| b.sessions[s].id.as_str()), Some("b"));
    }

    #[test]
    fn copying_a_session_says_why_it_failed() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".claude/projects/-x");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a\x1b]0;x\x07b.jsonl"), "").unwrap();
        let env = Env::from_pairs([("HOME", home.path().as_os_str())]);
        let b = load(&env, "/x");
        assert_eq!(b.sessions.len(), 1);
        let (message, ok) = copy_selected(&b, &env);
        assert!(!ok);
        assert_eq!(
            message,
            "Could not build a prompt: agent-deck handoff: the transcript path has control characters in it"
        );
    }

    #[test]
    fn load_finds_nothing_in_an_empty_home() {
        let env = Env::from_pairs([("HOME", "/nonexistent")]);
        assert!(load(&env, "/").sessions.is_empty());
    }
}
