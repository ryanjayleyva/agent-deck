//! The `pick` command: the keys, launching an agent and the loop around the frames.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::config::load_config;
use super::render::{Screen, render};
use super::{Picker, installed_binary, read_last, remember};
use crate::env::Env;
use crate::error::{Error, Result};
use crate::text::scrub_control_chars;
use crate::tui::keys::{Key, read_key};
use crate::tui::style::Style;
use crate::tui::term::{Terminal, draw};
use crate::words::{MAX_LINE, split};

/// What the keys changed besides the picker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) message: String,
    pub(crate) first_visible: usize,
}

/// What a key asks the loop to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    /// Launch the selected agent.
    Launch,
    /// Ask for arguments, then launch the selected agent with them (ctrl+e).
    LaunchWithArguments,
}

/// Whether the selected agent is installed. Enter and ctrl+e do nothing on one that is not.
fn can_launch(picker: &Picker) -> bool {
    picker.selected_agent().is_some_and(|a| a.binary.is_some())
}

/// Act on a key while browsing or filtering. The message is cleared first.
pub(crate) fn handle_key(picker: &mut Picker, state: &mut State, key: &Key) -> Action {
    state.message.clear();
    if picker.filtering {
        match key {
            Key::Up | Key::Char('\u{10}') => picker.move_selection(-1),
            Key::Down | Key::Char('\u{e}') => picker.move_selection(1),
            Key::Escape => picker.stop_filter(),
            Key::Char('\n' | '\r') if can_launch(picker) => return Action::Launch,
            Key::Char('\u{5}') if can_launch(picker) => return Action::LaunchWithArguments,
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
        Key::Char('\n' | '\r') if can_launch(picker) => return Action::Launch,
        Key::Char('\u{5}') if can_launch(picker) => return Action::LaunchWithArguments,
        Key::Char('/') => picker.start_filter(),
        Key::Char(c) if c.is_alphabetic() => {
            picker.start_filter();
            picker.append_to_filter(*c);
        }
        _ => {}
    }
    Action::None
}

/// Usage text of `agent-deck pick`.
pub(crate) const PICK_USAGE: &str = "usage: agent-deck pick [--config <path>]";

/// The `--config` path, or none. Anything else is a usage error.
fn parse_args(args: &[String]) -> Result<Option<PathBuf>> {
    match args {
        [] => Ok(None),
        [flag, path] if flag == "--config" => Ok(Some(PathBuf::from(path))),
        _ => Err(Error::Usage(PICK_USAGE.to_string())),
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
}

/// Replace the process with the selected agent, started with `cwd` as its `PWD`.
/// Returns without launching when nothing is selected or the agent is not installed (it
/// may have been removed since the list was built, which sets a message).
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
    } = *ctx;
    let Some(agent) = picker.selected_agent() else {
        return Ok(());
    };
    // The path found now is the one that runs, whatever PATH holds when exec looks again.
    let Some((binary, path)) = agent
        .binary
        .as_ref()
        .and_then(|b| search.find_executable(b).map(|p| (b, p)))
    else {
        // It was installed when the list was built and is gone now.
        state.message = format!("{} is no longer installed", agent.def.name);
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
/// A missing agent is never asked ([`handle_key`] does not offer it).
fn ask_arguments(
    picker: &Picker,
    state: &mut State,
    terminal: &mut Terminal,
    style: &Style,
) -> Result<Option<Vec<String>>> {
    let Some(agent) = picker.selected_agent() else {
        return Ok(None);
    };
    let Some(binary) = &agent.binary else {
        return Ok(None);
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
pub(crate) fn run(args: &[String], env: &Env) -> Result<i32> {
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
        };
        let frame = render(&screen);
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

    #[test]
    fn a_missing_agent_cannot_be_launched_by_enter_or_ctrl_e() {
        for filtering in [false, true] {
            let (mut p, mut s) = (picker(), State::default());
            p.toggle_missing();
            p.selected = Some(2);
            assert!(p.selected_agent().is_some_and(|a| a.binary.is_none()));
            if filtering {
                press(&mut p, &mut s, Key::Char('/'));
            }
            let before = (p.selected, p.filter.clone(), p.filtering, p.show_missing);
            for key in ['\n', '\r', '\u{5}'] {
                assert_eq!(press(&mut p, &mut s, Key::Char(key)), Action::None);
            }
            assert_eq!(
                before,
                (p.selected, p.filter.clone(), p.filtering, p.show_missing)
            );
            assert_eq!(s, State::default());
        }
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
