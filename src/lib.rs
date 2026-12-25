//! agent-deck: hand off your work between coding agents.

pub mod browser;
pub mod clipboard;
pub mod env;
pub mod error;
mod fsutil;
pub mod handoff;
pub mod install;
pub mod login_path;
pub mod naming;
pub mod open_url;
pub mod opencode;
pub mod picker;
pub mod sessions;
pub mod text;
pub mod tui;
pub mod words;

pub use env::Env;
pub use error::{Error, Result};
pub use handoff::Handoff;

/// Subcommands, in the order they are listed in the usage text.
pub const SUBCOMMANDS: [&str; 5] = ["pick", "sessions", "handoff", "export", "install"];

/// Usage text printed when the command line is wrong.
pub const USAGE: &str = "usage: agent-deck <pick|sessions|handoff|export|install> [args]";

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

/// Run one subcommand. `pick`, `sessions`, `handoff` and `export` are real; the rest are stubs
/// until their slice lands. The caller prints and copies the output.
pub fn run(args: &[String], env: &Env) -> Result<Output> {
    match args.first().map(String::as_str) {
        Some("handoff") => {
            let prompt = handoff::handoff(&args[1..], env)?.prompt;
            Ok(Output {
                stdout: prompt.clone(),
                clipboard: Some(prompt),
                exit_code: 0,
            })
        }
        Some("export") => Ok(Output {
            stdout: opencode::export(&args[1..], env)?.display().to_string(),
            clipboard: None,
            exit_code: 0,
        }),
        Some("sessions") => Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: browser::run(env)?,
        }),
        Some("pick") => Ok(Output {
            stdout: String::new(),
            clipboard: None,
            exit_code: picker::run(&args[1..], env)?,
        }),
        Some(cmd) if SUBCOMMANDS.contains(&cmd) => Err(Error::Failed(format!(
            "agent-deck: {cmd} is not implemented yet"
        ))),
        _ => Err(Error::Usage(USAGE.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn run_without_args_prints_usage() {
        let err = run(&[], &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), USAGE);
    }

    #[test]
    fn run_unknown_command_prints_usage() {
        let err = run(&args(&["bogus"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), USAGE);
    }

    #[test]
    fn run_pick_rejects_unknown_arguments() {
        let err = run(&args(&["pick", "x"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), "usage: agent-deck pick [--config <path>]");
    }
}
