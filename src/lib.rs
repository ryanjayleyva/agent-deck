//! agent-deck: hand off your work between coding agents.

pub mod browser;
pub mod clipboard;
pub mod env;
pub mod error;
mod fsutil;
pub mod handoff;
pub mod login_path;
pub mod naming;
pub(crate) mod opencode;
pub mod picker;
pub mod sessions;
pub mod text;
pub mod tui;
pub mod words;

#[cfg(test)]
mod oracle_tests;

pub use env::Env;
pub use error::{Error, Result};

/// A subcommand's handler. It gets the arguments after the subcommand's name.
type Handler = fn(&[String], &Env) -> Result<Output>;

/// The subcommands, in the order the usage text lists them. `run` dispatches from this
/// table and `usage` is built from it, so a subcommand is added in one place.
const COMMANDS: [(&str, Handler); 4] = [
    ("pick", |args, env| {
        Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: picker::run(args, env)?,
        })
    }),
    ("sessions", |_, env| {
        Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: browser::run(env)?,
        })
    }),
    ("handoff", |args, env| {
        let prompt = handoff::handoff(args, env)?.prompt;
        Ok(Output {
            stdout: prompt.clone(),
            clipboard: Some(prompt),
            exit_code: 0,
        })
    }),
    ("export", |args, env| {
        Ok(Output {
            stdout: opencode::export(args, env)?.display().to_string(),
            clipboard: None,
            exit_code: 0,
        })
    }),
];

/// Usage text printed when the command line is wrong.
fn usage() -> String {
    let names: Vec<&str> = COMMANDS.iter().map(|(name, _)| *name).collect();
    format!("usage: agent-deck <{}> [args]", names.join("|"))
}

/// What a subcommand wants done: print `stdout`, and copy `clipboard` if set.
#[derive(Debug, PartialEq, Eq)]
pub struct Output {
    /// Text for standard output, without the trailing newline.
    pub stdout: String,
    /// Text for the clipboard, if any.
    pub clipboard: Option<String>,
    /// The process exit code.
    pub exit_code: i32,
}

/// Run one subcommand from `COMMANDS`; any other first argument is a usage error.
/// The caller prints and copies the output.
pub fn run(args: &[String], env: &Env) -> Result<Output> {
    let Some((name, rest)) = args.split_first() else {
        return Err(Error::Usage(usage()));
    };
    match COMMANDS.iter().find(|(command, _)| command == name) {
        Some((_, handler)) => handler(rest, env),
        None => Err(Error::Usage(usage())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn the_usage_text_lists_every_subcommand() {
        assert_eq!(
            usage(),
            "usage: agent-deck <pick|sessions|handoff|export> [args]"
        );
    }

    #[test]
    fn run_without_args_prints_usage() {
        let err = run(&[], &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), usage());
    }

    #[test]
    fn run_unknown_command_prints_usage() {
        let err = run(&args(&["bogus"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), usage());
    }

    #[test]
    fn install_is_an_unknown_command() {
        let err = run(&args(&["install", "claude"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), usage());
        assert!(!COMMANDS.iter().any(|(name, _)| *name == "install"));
    }

    #[test]
    fn run_pick_rejects_unknown_arguments() {
        let err = run(&args(&["pick", "x"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), "usage: agent-deck pick [--config <path>]");
    }
}
