//! The binary must exit with a plain failure, not a panic, when the reader of its stderr
//! has gone away.

use std::process::Command;

#[test]
fn a_closed_stderr_pipe_is_not_a_panic() {
    // `bogus` makes the binary print its usage to stderr, which here is a pipe whose reader
    // exits at once. bash reports the binary's own status through PIPESTATUS.
    let out = Command::new("/bin/bash")
        .arg("-c")
        .arg(r#""$BIN" bogus 2>&1 >/dev/null | true; exit "${PIPESTATUS[0]}""#)
        .env("BIN", env!("CARGO_BIN_EXE_agent-deck"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}
