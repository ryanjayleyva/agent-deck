//! agent-deck: hand off your work between coding agents.

pub mod clipboard;
pub mod env;
pub mod error;
pub mod handoff;
pub mod naming;

pub use env::Env;
pub use error::{Error, Result};
pub use handoff::Handoff;

/// Subcommands, in the order they are listed in the usage text.
pub const SUBCOMMANDS: [&str; 5] = ["pick", "sessions", "handoff", "export", "install"];

/// Usage text printed when the command line is wrong.
pub const USAGE: &str = "usage: agent-deck <pick|sessions|handoff|export|install> [args]";

/// Run one subcommand. Every subcommand is a stub until its slice lands.
pub fn run(args: &[String], _env: &Env) -> Result<()> {
    match args.first().map(String::as_str) {
        Some(cmd) if SUBCOMMANDS.contains(&cmd) => Err(Error::Usage(format!(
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
    fn run_known_command_reports_not_implemented() {
        let err = run(&args(&["handoff"]), &Env::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "agent-deck: handoff is not implemented yet"
        );
    }
}
