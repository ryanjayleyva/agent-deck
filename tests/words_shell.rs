//! Compares `words::split` with the shell launcher's `${(z)extra}` then `${(@Q)words}`.
//! Skipped unless `AGENT_DECK_SHELL_DIR` points at the shell launcher checkout.
//! Unterminated quotes are not compared: the shell launches with the quote kept in the
//! word, `split` refuses (see its docs), and shell operators are a documented shortcut.

mod common;

use std::process::Command;

use agent_deck::words::split;

/// The shell's expansion, as in `launch_with_arguments`, one word per NUL.
fn shell_split(line: &str) -> Vec<String> {
    let script = r#"extra=$1; words=(${(z)extra}); if (( $#words )); then print -rN -- "${(@Q)words[@]}"; fi"#;
    let out = Command::new("zsh")
        .args(["-c", script, "zsh", line])
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    assert!(out.status.success(), "zsh failed: {:?}", out.stderr);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    text.split_terminator('\0').map(str::to_string).collect()
}

#[test]
fn split_matches_the_shell() {
    if common::shell_dir().is_none() {
        return;
    }
    let cases = [
        "",
        "   ",
        "a",
        "  a   b\tc  ",
        "--resume",
        "--name 'a b' \"c d\" e\\ f",
        "'' \"\"",
        "''",
        "a''b \"a\"'b'c",
        "'a\\b' 'a\\\\b'",
        r#""a\"b\\c\$d\`e\nf\qg""#,
        r#""a\\" b"#,
        r#"a\'b \"c \\d"#,
        r"a\ ",
        r"a\",
        r"\",
        "$HOME `x` ~ *.rs",
        "--model=\"x y\" -p'z w'",
        "héllo 'wörld ü' \"ñ\"",
        "a #notacomment",
    ];
    for line in cases {
        assert_eq!(
            split(line).unwrap_or_else(|e| panic!("{line:?}: {e}")),
            shell_split(line),
            "line {line:?}"
        );
    }
}
