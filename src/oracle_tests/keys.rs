//! Compares `read_key` with the shell launcher's `read_key`. Skipped unless
//! `AGENT_DECK_SHELL_DIR` points at the shell launcher checkout.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::process::{Command, Stdio};

use super::common::shell_dir;
use crate::tui::keys::{ByteSource, Key, read_key};

/// Replays fixed bytes; running out is a timeout or the end of the input.
struct Replay(VecDeque<u8>);

impl ByteSource for Replay {
    fn read_byte(&mut self, _timeout: bool) -> io::Result<Option<u8>> {
        Ok(self.0.pop_front())
    }

    fn push_back(&mut self, byte: u8) {
        self.0.push_front(byte);
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Rust side, in the shell's format: each key as "[hex of the shell's $key]".
fn rust_keys(bytes: &[u8]) -> String {
    let mut source = Replay(bytes.iter().copied().collect());
    let mut out = String::new();
    while let Some(key) = read_key(&mut source).expect("read") {
        let text = match key {
            Key::Char(c) => c.to_string(),
            Key::Up => "up".into(),
            Key::Down => "down".into(),
            Key::Escape => "escape".into(),
            Key::Unknown | Key::Resize => String::new(),
        };
        out.push_str(&format!("[{}]", hex(text.as_bytes()).replace('-', "")));
    }
    out
}

const SCRIPT: &str = r#"
source "$1/lib/tui.zsh"
# zsh's read -k wants a terminal; make the sourced read_key read fd 0 instead.
read() { builtin read -u0 "$@"; }
run() {
  local line=""
  while read_key; do line+="[$(print -rn -- "$key" | od -An -v -tx1 | tr -d ' \n')]"; done
  print -r -- "$line"
}
while builtin read -r h; do
  if [[ $h == - ]]; then run </dev/null; else print -r -- "$h" | xxd -r -p | run; fi
done
"#;

fn cases() -> Vec<Vec<u8>> {
    let mut cases: Vec<Vec<u8>> = (0x01u8..0x7f).map(|b| vec![b]).collect();
    let fixed: &[&[u8]] = &[
        b"",
        b"\x1b",
        b"\x1b[A",
        b"\x1b[B",
        b"\x1b[C",
        b"\x1b[D",
        b"\x1bOA",
        b"\x1bOB",
        b"\x1bOC",
        b"\x1bOD",
        b"\x1b[3~",
        b"\x1b[1;5A",
        b"\x1b[1;5B",
        b"\x1bO",
        b"\x1b[",
        b"\x1b[1;5",
        b"\x1b[200~",
        b"\x1bx",
        b"\x1b\x1b",
        b"\x1b\x1b[A",
        b"\x1b[Aq",
        b"\x1b[A\x1b[Bx",
        b"\x1bOAq",
        b"\x1bOq",
        b"\x1bOAB",
        b"\x1b[3~x",
        b"\x1b[\x1b[A",
        "é".as_bytes(),
        "日本".as_bytes(),
        "😀a".as_bytes(),
        "\x1bé".as_bytes(),
        "\x1bOé".as_bytes(),
        "\x1b[é".as_bytes(),
        "\x1b[é~x".as_bytes(),
        b"\x03",
        b"\x03\x03a",
        b"\r\n \t",
        b"abc",
        b"a\x1b[Bb\x1bc\x1b[A\x1bOB\n",
        b"\x1b[A\x1b[A\x1b[B\x1b",
        b"\x7f\x08\x04\x1a",
    ];
    cases.extend(fixed.iter().map(|c| c.to_vec()));
    cases
}

#[test]
fn read_key_matches_shell() {
    let Some(root) = shell_dir() else {
        return;
    };
    let cases = cases();
    let mut child = Command::new("zsh")
        .arg("-c")
        .arg(SCRIPT)
        .arg("zsh")
        .arg(&root)
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("zsh runs");
    let input: String = cases.iter().map(|c| hex(c) + "\n").collect();
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write");
    let out = child.wait_with_output().expect("wait");
    let shell = String::from_utf8(out.stdout).expect("utf-8");
    let lines: Vec<&str> = shell.lines().collect();
    assert_eq!(lines.len(), cases.len(), "shell output: {shell:?}");

    let mut bad = Vec::new();
    for (case, want) in cases.iter().zip(&lines) {
        let got = rust_keys(case);
        if got != *want {
            bad.push(format!("input {case:02x?}: shell {want:?}, rust {got:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // The oracle must have produced real keys.
    assert!(lines.iter().filter(|l| !l.is_empty()).count() > 100);
    assert!(lines.contains(&"[7570]") && lines.contains(&"[657363617065]"));
}
