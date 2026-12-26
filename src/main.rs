//! The `agent-deck` command line.

use std::io::Write;
use std::process::ExitCode;

use agent_deck::{Env, clipboard};

fn main() -> ExitCode {
    // shortcut: non-UTF-8 arguments are converted lossily, not byte for byte; upgrade
    // when the library takes OsString.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let env = Env::from_process();
    match agent_deck::run(&args, &env) {
        Ok(out) => {
            // `sessions` draws its own screen and prints nothing more.
            if !out.stdout.is_empty() && writeln!(std::io::stdout(), "{}", out.stdout).is_err() {
                return ExitCode::FAILURE;
            }
            if let Some(text) = &out.clipboard
                && clipboard::copy(&env, text)
            {
                let _ = writeln!(std::io::stderr(), "(copied to the clipboard)");
            }
            ExitCode::from(u8::try_from(out.exit_code).unwrap_or(1))
        }
        Err(err) => {
            let _ = writeln!(std::io::stderr(), "{err}");
            ExitCode::FAILURE
        }
    }
}
