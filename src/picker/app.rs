//! The `pick` command: the keys, launching an agent and the loop around the frames.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::menu::{DOCS, Menu, MenuEvent, MenuRow};
use super::model::Agent;
use super::render::{Screen, render};
use super::{Picker, installed_binary, load_config, read_last, remember};
use crate::env::Env;
use crate::error::{Error, Result};
use crate::install;
use crate::open_url::open_url;
use crate::text::scrub_control_chars;
use crate::tui::keys::{Key, read_key};
use crate::tui::style::Style;
use crate::tui::term::Terminal;
use crate::words::{MAX_LINE, split};

/// What the keys changed besides the picker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub message: String,
    pub first_visible: usize,
    /// The install menu while it is open.
    pub menu: Option<Menu>,
}

/// Opens a web page; true when it did. `run` passes the real one, tests a fake.
type Opener<'a> = &'a dyn Fn(&str) -> bool;

/// What a key asks the loop to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    /// Launch the selected agent.
    Launch,
    /// Ask for arguments, then launch the selected agent with them (ctrl+e).
    LaunchWithArguments,
}

/// Act on a key while browsing or filtering. The message is cleared first.
pub fn handle_key(picker: &mut Picker, state: &mut State, key: &Key) -> Action {
    state.message.clear();
    if picker.filtering {
        match key {
            Key::Up | Key::Char('\u{10}') => picker.move_selection(-1),
            Key::Down | Key::Char('\u{e}') => picker.move_selection(1),
            Key::Escape => picker.stop_filter(),
            Key::Char('\n' | '\r') => return Action::Launch,
            Key::Char('\u{5}') => return Action::LaunchWithArguments,
            Key::Char('\u{7f}' | '\u{8}') => picker.delete_filter_character(),
            Key::Char(c) if !c.is_control() => picker.append_to_filter(*c),
            _ => {}
        }
        return Action::None;
    }
    match key {
        Key::Char('j') | Key::Down => picker.move_selection(1),
        Key::Char('k') | Key::Up => picker.move_selection(-1),
        Key::Char('?' | '\t') => picker.toggle_missing(),
        Key::Char(c @ '1'..='9') => {
            let n = c.to_digit(10).and_then(|d| u8::try_from(d).ok());
            if let Some(i) = n.and_then(|n| picker.agent_for_shortcut(n)) {
                picker.selected = Some(i);
                return Action::Launch;
            }
        }
        Key::Char('\n' | '\r') => return Action::Launch,
        Key::Char('\u{5}') => return Action::LaunchWithArguments,
        Key::Char('/') => picker.start_filter(),
        Key::Char(c) if c.is_alphabetic() => {
            picker.start_filter();
            picker.append_to_filter(*c);
        }
        _ => {}
    }
    Action::None
}

/// The `--config` path, or none. Anything else is a usage error.
fn parse_args(args: &[String]) -> Result<Option<PathBuf>> {
    match args {
        [] => Ok(None),
        [flag, path] if flag == "--config" => Ok(Some(PathBuf::from(path))),
        _ => Err(Error::Usage(
            "usage: agent-deck pick [--config <path>]".to_string(),
        )),
    }
}

/// Where the agents came from, for messages.
fn config_source(path: Option<&Path>, env: &Env) -> String {
    if let Some(path) = path {
        return path.display().to_string();
    }
    let user_file = env
        .get("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env.get("HOME").map(|h| Path::new(h).join(".config")))
        .map(|dir| dir.join("agent-deck/agents.conf"))
        .filter(|f| std::fs::read_to_string(f).is_ok());
    user_file.map_or_else(
        || "the built-in agents.conf".to_string(),
        |f| f.display().to_string(),
    )
}

/// What launching needs besides the picker: the environment, the one agents are looked up
/// in, the login shell's PATH for the agent, and the launch directory.
#[derive(Clone, Copy)]
struct LaunchContext<'a> {
    env: &'a Env,
    search: &'a Env,
    login_path: Option<&'a OsStr>,
    cwd: &'a str,
    open: Opener<'a>,
}

/// Replace the process with the selected agent, started with `cwd` as its `PWD`.
/// Returns without launching when nothing is selected or the agent is not installed
/// (the latter sets the message to show).
fn launch(
    picker: &Picker,
    state: &mut State,
    terminal: &mut Terminal,
    ctx: &LaunchContext,
    arguments: &[String],
) -> Result<()> {
    let LaunchContext {
        env,
        search,
        login_path,
        cwd,
        open,
    } = *ctx;
    let Some(agent) = picker.selected.and_then(|i| picker.agents.get(i)) else {
        return Ok(());
    };
    // The path found now is the one that runs, whatever PATH holds when exec looks again.
    let Some((binary, path)) = agent
        .binary
        .as_ref()
        .and_then(|b| search.find_executable(b).map(|p| (b, p)))
    else {
        begin_install(agent, search, open, state);
        return Ok(());
    };
    remember(env, &agent.def.name);
    terminal.restore();
    print!("\x1b[?25h\x1b[2J\x1b[H");
    std::io::stdout().flush()?;
    let mut command = Command::new(path);
    command.arg0(binary).args(arguments).env("PWD", cwd);
    // The agent gets the PATH it was found with, as the shell launcher exported it.
    if let Some(login_path) = login_path {
        command.env("PATH", login_path);
    }
    let err = command.exec();
    Err(Error::Failed(format!(
        "agent-deck: cannot run {binary}: {err}"
    )))
}

/// Open the install menu for a missing agent: the ways to install its first binary, then
/// its install page. With nothing to offer the page is opened right away.
fn begin_install(agent: &Agent, search: &Env, open: Opener, state: &mut State) {
    let name = &agent.def.name;
    let url = &agent.def.url;
    let primary = agent.def.candidates.first().map_or("", String::as_str);
    match install::options(primary, search) {
        Ok(methods) if !methods.is_empty() => state.menu = Some(Menu::new(name, methods, url)),
        _ => {
            let opened = open(url);
            state.message = if opened {
                format!("{name} is not installed. Opened {url} in your browser.")
            } else {
                format!("{name} is not installed. Install: {url}")
            };
        }
    }
}

/// Run the highlighted row of the open menu. The docs row opens the page and closes the menu;
/// an installer leaves the menu open (see [`run_method`]).
fn run_choice(state: &mut State, open: Opener) {
    let Some(row) = state.menu.as_ref().and_then(Menu::current).cloned() else {
        state.menu = None;
        return;
    };
    if row.method == DOCS {
        // The docs row holds the agent's install page.
        let url = &row.command;
        state.menu = None;
        state.message = if open(url) {
            format!("Opened {url} in your browser.")
        } else {
            format!("Install: {url}")
        };
    } else {
        state.message = run_method(&row);
    }
}

/// Run an installer from the menu: `brew install ...` or `curl ... | bash`.
// Later slice: replace this body with the real run (the command is `row.command`, run in the
// terminal with its own output, then the list is reloaded). Until then nothing is spawned and
// the menu stays open.
fn run_method(row: &MenuRow) -> String {
    format!(
        "Running installers comes in a later version. Run it yourself: {}",
        row.command
    )
}

/// The text shown before reading typed arguments. All of it comes from agents.conf and is
/// written raw, so it is scrubbed like the list.
fn arguments_prompt(name: &str, hint: &str, binary: &str, style: &Style) -> String {
    let binary = scrub_control_chars(binary);
    let hint = if hint.is_empty() {
        format!("run {binary} --help to see the options")
    } else {
        scrub_control_chars(hint)
    };
    let (dim, reset) = (style.dim, style.reset);
    format!(
        "\n{dim}Hint: {hint}{reset}\nArguments for {} (empty to cancel): ",
        scrub_control_chars(name)
    )
}

/// Ask for arguments to the selected agent (ctrl+e). `None` means launch nothing: the
/// line was empty, the input ended, or the line could not be split (a message is set).
/// A missing agent has nothing to take arguments, so it is left to [`launch`].
fn ask_arguments(
    picker: &Picker,
    state: &mut State,
    terminal: &mut Terminal,
    style: &Style,
) -> Result<Option<Vec<String>>> {
    let Some(agent) = picker.selected.and_then(|i| picker.agents.get(i)) else {
        return Ok(None);
    };
    let Some(binary) = &agent.binary else {
        return Ok(Some(Vec::new()));
    };
    let prompt = arguments_prompt(&agent.def.name, &agent.def.hint, binary, style);
    let Some(line) = terminal.read_line(&prompt, MAX_LINE)? else {
        return Ok(None);
    };
    if line.trim().is_empty() {
        return Ok(None);
    }
    match split(&line) {
        Ok(words) => Ok(Some(words)),
        Err(e) => {
            state.message = e.to_string();
            Ok(None)
        }
    }
}

/// Run the picker: `args` are the arguments after `pick` (`--config <path>`).
/// Returns the exit code. Launching an agent replaces the process, so it only
/// returns for an error or when the input ends.
pub fn run(args: &[String], env: &Env) -> Result<i32> {
    let path = parse_args(args)?;
    let config = load_config(path.as_deref(), env)?;
    let source = config_source(path.as_deref(), env);
    if config.agents.is_empty() {
        return Err(Error::Failed(format!(
            "agent-deck: no valid agents in {source}"
        )));
    }
    // The user's own shell knows PATH entries a popup does not inherit (see `login_path`).
    // Only agent lookups and the exec'd agent use it, so it never changes this process.
    // The test fixtures have no zsh on PATH and no SHELL, so they never start a shell.
    let login_path: Option<OsString> = crate::login_path::login_path(env);
    let search = login_path
        .as_ref()
        .map_or_else(|| env.clone(), |p| Env::from_pairs([("PATH", p)]));
    let mut picker = Picker::new(config.agents, |def| {
        installed_binary(&search, &def.candidates)
    });
    if let Some(name) = read_last(env) {
        picker.select_last_used(&name);
    }
    let mut state = State::default();
    if config.skipped > 0 {
        state.message = format!("Skipped {} malformed line(s) in {source}", config.skipped);
    }
    let cwd = env.working_directory()?;
    let home = env.get("HOME").and_then(|h| h.to_str());
    let truecolor = matches!(
        env.get("COLORTERM").and_then(|c| c.to_str()),
        Some("truecolor" | "24bit")
    );
    let style = Style::from_env(env);
    let mut terminal = Terminal::enter()?;
    loop {
        let (rows, columns) = terminal.size();
        let screen = Screen {
            picker: &picker,
            style: &style,
            rows,
            columns,
            cwd: &cwd,
            home,
            truecolor,
            message: &state.message,
            first_visible: state.first_visible,
            menu: state.menu.as_ref(),
        };
        let frame = render(&screen);
        state.first_visible = frame.first_visible;
        let mut out = std::io::stdout().lock();
        out.write_all(frame.text.as_bytes())?;
        out.flush()?;
        drop(out);

        let Some(key) = read_key(&mut terminal)? else {
            return Ok(i32::from(terminal.signaled()));
        };
        if key == Key::Resize {
            continue;
        }
        if key == Key::Char('\u{3}') {
            return Ok(1);
        }
        if let Some(menu) = state.menu.as_mut() {
            state.message.clear();
            match menu.handle_key(&key) {
                MenuEvent::None => {}
                MenuEvent::Cancel => state.menu = None,
                MenuEvent::Run => {
                    run_choice(&mut state, &open_url);
                }
            }
            continue;
        }
        let arguments = match handle_key(&mut picker, &mut state, &key) {
            Action::None => continue,
            Action::Launch => Vec::new(),
            Action::LaunchWithArguments => {
                match ask_arguments(&picker, &mut state, &mut terminal, &style)? {
                    Some(words) => words,
                    None if terminal.signaled() => return Ok(1),
                    None => continue,
                }
            }
        };
        let ctx = LaunchContext {
            env,
            search: &search,
            login_path: login_path.as_deref(),
            cwd: &cwd,
            open: &open_url,
        };
        launch(&picker, &mut state, &mut terminal, &ctx, &arguments)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picker::parse;

    fn picker() -> Picker {
        let config = parse("Alpha|a|u|d|h\nBeta|b|u|d|h\nGamma|g|u|d|h\n");
        Picker::new(config.agents, |def| {
            (def.name != "Gamma").then(|| def.name.to_lowercase())
        })
    }

    fn press(p: &mut Picker, s: &mut State, key: Key) -> Action {
        handle_key(p, s, &key)
    }

    #[test]
    fn browse_keys_move_launch_and_start_filtering() {
        let (mut p, mut s) = (picker(), State::default());
        assert_eq!(press(&mut p, &mut s, Key::Char('j')), Action::None);
        assert_eq!(p.selected, Some(1));
        press(&mut p, &mut s, Key::Up);
        assert_eq!(p.selected, Some(0));
        assert_eq!(press(&mut p, &mut s, Key::Char('\n')), Action::Launch);
        assert_eq!(press(&mut p, &mut s, Key::Char('2')), Action::Launch);
        assert_eq!(p.selected, Some(1));
        assert_eq!(press(&mut p, &mut s, Key::Char('9')), Action::None);
        assert_eq!(
            press(&mut p, &mut s, Key::Char('\u{5}')),
            Action::LaunchWithArguments
        );
        press(&mut p, &mut s, Key::Char('?'));
        assert!(p.show_missing);
        press(&mut p, &mut s, Key::Char('/'));
        assert!(p.filtering && p.filter.is_empty());
    }

    #[test]
    fn a_letter_starts_a_filter() {
        let (mut p, mut s) = (picker(), State::default());
        press(&mut p, &mut s, Key::Char('b'));
        assert!(p.filtering);
        assert_eq!(p.filter, "b");
        assert_eq!(p.selected, Some(1));
    }

    #[test]
    fn filter_keys_edit_move_launch_and_stop() {
        let (mut p, mut s) = (picker(), State::default());
        press(&mut p, &mut s, Key::Char('/'));
        press(&mut p, &mut s, Key::Char('1'));
        press(&mut p, &mut s, Key::Char('j'));
        assert_eq!(p.filter, "1j");
        press(&mut p, &mut s, Key::Char('\u{7f}'));
        press(&mut p, &mut s, Key::Char('\u{8}'));
        assert_eq!(p.filter, "");
        assert_eq!(press(&mut p, &mut s, Key::Char('\r')), Action::Launch);
        assert_eq!(
            press(&mut p, &mut s, Key::Char('\u{5}')),
            Action::LaunchWithArguments
        );
        assert_eq!(p.filter, "");
        press(&mut p, &mut s, Key::Char('\u{e}'));
        assert_eq!(p.selected, Some(1));
        press(&mut p, &mut s, Key::Char('\u{10}'));
        assert_eq!(p.selected, Some(0));
        press(&mut p, &mut s, Key::Char('\u{8}'));
        assert!(!p.filtering);
        press(&mut p, &mut s, Key::Char('/'));
        press(&mut p, &mut s, Key::Escape);
        assert!(!p.filtering);
    }

    #[test]
    fn every_key_clears_the_message() {
        let (mut p, mut s) = (picker(), State::default());
        s.message = "old".to_string();
        press(&mut p, &mut s, Key::Unknown);
        assert_eq!(s.message, "");
    }

    #[test]
    fn arguments_are_nothing_or_a_config_path() {
        let args = |l: &[&str]| l.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&args(&[])).unwrap(), None);
        assert_eq!(
            parse_args(&args(&["--config", "x"])).unwrap(),
            Some(PathBuf::from("x"))
        );
        for bad in [&["--config"][..], &["x"], &["--config", "x", "y"]] {
            let err = parse_args(&args(bad)).unwrap_err();
            assert_eq!(err.to_string(), "usage: agent-deck pick [--config <path>]");
        }
    }

    #[test]
    fn the_source_is_the_path_or_the_built_in_file() {
        let env = Env::from_pairs([("HOME", "/nonexistent")]);
        assert_eq!(config_source(Some(Path::new("/c")), &env), "/c");
        assert_eq!(config_source(None, &env), "the built-in agents.conf");
    }

    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;

    /// An agent that is not installed, whose first binary is `binary`.
    fn missing(binary: &str) -> Agent {
        let line = format!("Claude Code|{binary}|https://c.example|d\n");
        let def = parse(&line).agents.remove(0);
        Picker::new(vec![def], |_| None).agents.remove(0)
    }

    /// A PATH holding a `brew` that is not run, or nothing.
    fn search(brew: bool) -> (tempfile::TempDir, Env) {
        let dir = tempfile::tempdir().unwrap();
        if brew {
            let p = dir.path().join("brew");
            std::fs::write(&p, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let env = Env::from_pairs([("PATH", dir.path().as_os_str())]);
        (dir, env)
    }

    /// An opener that records the URLs and answers `opens`.
    fn fake(opens: bool, seen: &RefCell<Vec<String>>) -> impl Fn(&str) -> bool + '_ {
        move |url| {
            seen.borrow_mut().push(url.to_string());
            opens
        }
    }

    fn menu_rows(state: &State) -> Vec<(&'static str, &str)> {
        let menu = state.menu.as_ref().unwrap();
        menu.rows
            .iter()
            .map(|r| (r.method, r.command.as_str()))
            .collect()
    }

    #[test]
    fn a_known_agent_opens_the_menu_without_opening_a_page() {
        let (_dir, env) = search(true);
        let (seen, mut state) = (RefCell::default(), State::default());
        begin_install(&missing("claude"), &env, &fake(true, &seen), &mut state);
        assert_eq!(
            menu_rows(&state),
            [
                ("brew", "brew install --cask claude-code"),
                ("curl", "curl -fsSL https://claude.ai/install.sh | bash"),
                ("docs", "https://c.example"),
            ]
        );
        assert_eq!(state.menu.as_ref().unwrap().agent, "Claude Code");
        assert_eq!(state.menu.as_ref().unwrap().choice, 0);
        assert!(seen.borrow().is_empty() && state.message.is_empty());
    }

    #[test]
    fn without_brew_the_menu_has_curl_and_docs() {
        let (_dir, env) = search(false);
        let (seen, mut state) = (RefCell::default(), State::default());
        begin_install(&missing("pi"), &env, &fake(true, &seen), &mut state);
        let methods: Vec<_> = menu_rows(&state).iter().map(|r| r.0).collect();
        assert_eq!(methods, ["curl", "docs"]);
    }

    #[test]
    fn an_unknown_agent_opens_its_page_at_once() {
        let (_dir, env) = search(true);
        let (seen, mut state) = (RefCell::default(), State::default());
        begin_install(&missing("zz-nope"), &env, &fake(true, &seen), &mut state);
        assert_eq!(state.menu, None);
        assert_eq!(*seen.borrow(), ["https://c.example"]);
        assert_eq!(
            state.message,
            "Claude Code is not installed. Opened https://c.example in your browser."
        );
        let mut state = State::default();
        begin_install(&missing("zz-nope"), &env, &fake(false, &seen), &mut state);
        assert_eq!(
            state.message,
            "Claude Code is not installed. Install: https://c.example"
        );
    }

    fn open_menu(brew: bool, seen: &RefCell<Vec<String>>, opens: bool) -> State {
        let (_dir, env) = search(brew);
        let mut state = State::default();
        begin_install(&missing("claude"), &env, &fake(opens, seen), &mut state);
        state
    }

    #[test]
    fn the_docs_row_opens_the_page_and_closes_the_menu() {
        let seen = RefCell::default();
        let mut state = open_menu(false, &seen, true);
        state.menu.as_mut().unwrap().handle_key(&Key::Char('j'));
        run_choice(&mut state, &fake(true, &seen));
        assert_eq!(*seen.borrow(), ["https://c.example"]);
        assert_eq!(state.message, "Opened https://c.example in your browser.");
        assert_eq!(state.menu, None);

        let mut state = open_menu(false, &seen, false);
        state.menu.as_mut().unwrap().handle_key(&Key::Char('j'));
        run_choice(&mut state, &fake(false, &seen));
        assert_eq!(state.message, "Install: https://c.example");
        assert_eq!(state.menu, None);
    }

    #[test]
    fn an_installer_row_runs_nothing_and_keeps_the_menu() {
        let seen = RefCell::default();
        let mut state = open_menu(true, &seen, true);
        let before = state.menu.clone();
        run_choice(&mut state, &fake(true, &seen));
        let command = &before.as_ref().and_then(Menu::current).unwrap().command;
        assert_eq!(
            state.message,
            format!("Running installers comes in a later version. Run it yourself: {command}")
        );
        assert_eq!(state.menu, before);
        assert!(seen.borrow().is_empty());
    }

    #[test]
    fn the_arguments_prompt_cannot_carry_escapes_from_agents_conf() {
        let style = Style::new(false);
        let prompt = arguments_prompt("X\x1b[2J", "h\x1b]0;t\x07", "b\x1b", &style);
        // Only the style's own codes may remain.
        let text = prompt.replace(style.dim, "").replace(style.reset, "");
        assert!(
            !text.contains('\x1b') && !text.contains('\x07'),
            "{prompt:?}"
        );
        assert!(prompt.contains("Arguments for X"));
        let plain = arguments_prompt("A", "", "bin", &style);
        assert!(plain.contains("Hint: run bin --help to see the options"));
    }
}
