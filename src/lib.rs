//! agent-deck: hand off your work between coding agents.

mod browser;
pub mod clipboard;
mod env;
mod error;
mod fsutil;
mod handoff;
mod login_path;
pub mod naming;
pub(crate) mod opencode;
mod picker;
mod sessions;
mod text;
pub mod tui;
mod words;

#[cfg(test)]
mod oracle_tests;

pub use env::Env;
pub use error::{Error, Result};

/// A subcommand's handler. It gets the arguments after the subcommand's name.
type Handler = fn(&[String], &Env) -> Result<Output>;

/// Usage text of `agent-deck sessions`.
const SESSIONS_USAGE: &str = "usage: agent-deck sessions";

/// The subcommands, in the order the usage text lists them, each with the text its
/// `--help` prints. `run` dispatches from this table and `usage` is built from it, so a
/// subcommand is added in one place.
const COMMANDS: [(&str, &str, Handler); 4] = [
    ("pick", picker::PICK_USAGE, |args, env| {
        Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: picker::run(args, env)?,
        })
    }),
    ("sessions", SESSIONS_USAGE, |args, env| {
        if !args.is_empty() {
            return Err(Error::Usage(SESSIONS_USAGE.to_string()));
        }
        Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: browser::run(env)?,
        })
    }),
    ("handoff", handoff::HANDOFF_USAGE, |args, env| {
        let prompt = handoff::handoff(args, env)?.prompt;
        Ok(Output {
            stdout: prompt.clone(),
            clipboard: Some(prompt),
            exit_code: 0,
        })
    }),
    ("export", opencode::EXPORT_USAGE, |args, env| {
        Ok(Output {
            stdout: opencode::export(args, env)?.display().to_string(),
            clipboard: None,
            exit_code: 0,
        })
    }),
];

/// Usage text printed when the command line is wrong.
fn usage() -> String {
    let names: Vec<&str> = COMMANDS.iter().map(|(name, ..)| *name).collect();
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

/// Whether `arg` asks for help.
fn is_help(arg: &str) -> bool {
    matches!(arg, "-h" | "--help")
}

/// Text that goes to standard output and ends the run with exit code 0.
fn printed(text: String) -> Result<Output> {
    Ok(Output {
        stdout: text,
        clipboard: None,
        exit_code: 0,
    })
}

/// Run one subcommand from `COMMANDS`; any other first argument is a usage error.
/// `-h` or `--help` alone, or after a subcommand's name, prints usage and exits 0;
/// `-V` or `--version` alone prints the version and exits 0.
/// The caller prints and copies the output.
pub fn run(args: &[String], env: &Env) -> Result<Output> {
    let Some((name, rest)) = args.split_first() else {
        return Err(Error::Usage(usage()));
    };
    if is_help(name) && rest.is_empty() {
        return printed(format!(
            "{}\n\nRun `agent-deck <command> --help` for the usage of a command.",
            usage()
        ));
    }
    if matches!(name.as_str(), "-V" | "--version") && rest.is_empty() {
        return printed(format!("agent-deck {}", env!("CARGO_PKG_VERSION")));
    }
    match COMMANDS.iter().find(|(command, ..)| command == name) {
        Some((_, text, _)) if matches!(rest, [flag] if is_help(flag)) => {
            printed((*text).to_string())
        }
        Some((.., handler)) => handler(rest, env),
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
    fn version_prints_the_cargo_version_and_exits_zero() {
        for flag in ["-V", "--version"] {
            let out = run(&args(&[flag]), &Env::default()).unwrap();
            assert_eq!(out.exit_code, 0);
            assert!(out.stdout.starts_with("agent-deck "), "{}", out.stdout);
            assert!(
                out.stdout.ends_with(env!("CARGO_PKG_VERSION")),
                "{}",
                out.stdout
            );
        }
        assert!(run(&args(&["--version", "x"]), &Env::default()).is_err());
    }

    #[test]
    fn help_prints_usage_and_exits_zero() {
        for flag in ["-h", "--help"] {
            let out = run(&args(&[flag]), &Env::default()).unwrap();
            assert_eq!(out.exit_code, 0);
            assert!(out.stdout.starts_with(&usage()), "{}", out.stdout);
            assert_eq!(out.clipboard, None);
            for (name, text, _) in COMMANDS {
                let out = run(&args(&[name, flag]), &Env::default()).unwrap();
                assert_eq!((out.stdout.as_str(), out.exit_code), (text, 0), "{name}");
            }
        }
        // Help is only a request when it stands alone, so nothing else is run by mistake.
        assert!(run(&args(&["--help", "x"]), &Env::default()).is_err());
        assert_eq!(
            run(&args(&["export", "--help", "x"]), &Env::default())
                .unwrap_err()
                .to_string(),
            opencode::EXPORT_USAGE
        );
    }

    #[test]
    fn sessions_takes_no_arguments() {
        let err = run(&args(&["sessions", "x"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), SESSIONS_USAGE);
    }

    #[test]
    fn install_is_an_unknown_command() {
        let err = run(&args(&["install", "claude"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), usage());
        assert!(!COMMANDS.iter().any(|(name, ..)| *name == "install"));
    }

    #[test]
    fn run_pick_rejects_unknown_arguments() {
        let err = run(&args(&["pick", "x"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), "usage: agent-deck pick [--config <path>]");
    }
}
