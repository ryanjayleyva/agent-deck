//! agent-deck: hand off your work between coding agents.

pub mod clipboard;
pub mod env;
pub mod error;
pub mod handoff;
pub mod naming;
pub mod opencode;
pub mod sessions;

pub use env::Env;
pub use error::{Error, Result};
pub use handoff::Handoff;

/// Subcommands, in the order they are listed in the usage text.
pub const SUBCOMMANDS: [&str; 5] = ["pick", "sessions", "handoff", "export", "install"];

/// Usage text printed when the command line is wrong.
pub const USAGE: &str = "usage: agent-deck <pick|sessions|handoff|export|install> [args]";

/// Run one subcommand. Only `handoff` is real; the rest are stubs until their
/// slice lands. The caller prints and copies the returned prompt.
pub fn run(args: &[String], env: &Env) -> Result<Handoff> {
    match args.first().map(String::as_str) {
        Some("handoff") => handoff::handoff(&args[1..], env),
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
    fn run_known_command_reports_not_implemented() {
        let err = run(&args(&["pick"]), &Env::default()).unwrap_err();
        assert_eq!(err.to_string(), "agent-deck: pick is not implemented yet");
    }
}
