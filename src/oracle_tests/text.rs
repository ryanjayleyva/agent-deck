//! Compares the text helpers with the shell launcher's. Skipped unless
//! `AGENT_DECK_SHELL_DIR` points at a checkout of the shell launcher.

use std::fs;
use std::process::Command;

use crate::text::{display_width, fit_width, format_age, scrub_control_chars};

const NOW: u64 = 1_800_000_000;

/// Texts where unicode-width and macOS zsh disagree on the width. They are
/// asserted to still differ, so a change on either side is noticed.
const KNOWN_DIFFERENT: &[&str] = &[
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{1f44d}\u{1f3fd}",
    "\u{1f1fa}\u{1f1f8}",
    "\u{1f1ef}\u{1f1f5}x",
    "c1\u{85}x\u{9f}",
];

fn fixtures() -> Vec<String> {
    let mut f: Vec<String> = [
        "",
        " ",
        "a",
        "hello world",
        "agent-deck",
        "x".repeat(40).as_str(),
        "caf\u{e9}",
        "na\u{ef}ve r\u{e9}sum\u{e9}",
        "\u{c5}ngstr\u{f6}m",
        "e\u{301}",
        "a\u{300}\u{301}b",
        "n\u{303}",
        "\u{4e2d}\u{6587}",
        "\u{65e5}\u{672c}\u{8a9e}abc",
        "a\u{4e2d}b",
        "\u{d55c}\u{ae00}",
        "\u{ff21}\u{ff22}",
        "\u{1f600}",
        "hi \u{1f600}!",
        "\u{1f680}\u{1f525}\u{2728}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\u{1f1fa}\u{1f1f8}",
        "\u{1f1ef}\u{1f1f5}x",
        "\u{1f44d}\u{1f3fd}",
        "a\tb",
        "\t",
        "del\u{7f}x",
        "c1\u{85}x\u{9f}",
        "esc\u{1b}[31mred\u{1b}[0m",
        "cr\rx",
        "\u{1}\u{2}\u{3}",
        "\u{2026}",
        "\u{2014}\u{201c}q\u{201d}",
        "\u{200b}z",
        "\u{a0}nb",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    f.sort();
    f.dedup();
    f
}

/// Seconds ago at every format_age boundary, one below, at and one above.
fn ages() -> Vec<u64> {
    let mut v = vec![0, 1];
    for edge in [60u64, 3600, 86_400, 604_800, 31_536_000] {
        v.extend([edge - 1, edge, edge + 1, edge * 2 - 1, edge * 2, edge * 5]);
    }
    v.extend([31_536_000 * 50, 1_700_000_000]);
    v
}

fn shell(root: &str, name: &str, input: &str, body: &str) -> Vec<String> {
    // lib tests have no CARGO_TARGET_TMPDIR, so use a throwaway folder
    let tmp = tempfile::tempdir().expect("tmp");
    let file = tmp.path().join(format!("text_{name}.txt"));
    fs::write(&file, input).expect("write cases");
    let script = format!(
        "eval \"$(awk '/^(fit_width|format_age)\\(\\) \\{{/{{p=1}} p{{print}} p&&/^}}$/{{p=0}}' {root}/bin/session-browser | sed 's/EPOCHSECONDS/NOW/')\"; \
         NOW={NOW}; {body}",
    );
    let out = Command::new("zsh")
        .args(["-c", &script])
        .stdin(fs::File::open(&file).expect("open cases"))
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).expect("utf-8");
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    lines.pop(); // after the last newline
    lines
}

fn root() -> Option<String> {
    super::common::shell_dir().map(|p| p.to_string_lossy().into_owned())
}

#[test]
fn width_fit_and_scrub_match_shell() {
    let Some(root) = root() else { return };
    let texts = fixtures();
    let input: String = texts.iter().map(|t| format!("{t}\n")).collect();
    // Per text: its width, a scrubbed copy, then fit_width for widths 0..=12.
    let got = shell(
        &root,
        "main",
        &input,
        "while IFS= read -r text; do print -r -- ${(m)#text}; print -r -- \"[${text//[[:cntrl:]]/ }]\"; \
         for w in {0..12}; do fit_width \"$text\" $w; print -r -- \"[$REPLY]\"; done; done",
    );
    assert_eq!(got.len(), texts.len() * 15, "oracle printed every case");

    let mut known_seen = 0;
    for (text, lines) in texts.iter().zip(got.chunks(15)) {
        assert!(!lines[1].is_empty(), "scrub oracle is wrapped in brackets");
        let width: usize = lines[0].parse().expect("width number");
        if KNOWN_DIFFERENT.contains(&text.as_str()) {
            assert_ne!(display_width(text), width, "{text:?} now agrees with zsh");
            known_seen += 1;
            continue;
        }
        assert_eq!(display_width(text), width, "display_width of {text:?}");
        assert_eq!(
            format!("[{}]", scrub_control_chars(text)),
            lines[1],
            "scrub of {text:?}"
        );
        for w in 0..=12usize {
            assert_eq!(
                format!("[{}]", fit_width(text, w)),
                lines[2 + w],
                "fit_width of {text:?} to {w}"
            );
        }
    }
    assert_eq!(known_seen, KNOWN_DIFFERENT.len());
    assert!(texts.iter().any(|t| display_width(t) >= 6), "wide fixtures");
}

#[test]
fn age_matches_shell() {
    let Some(root) = root() else { return };
    let ages = ages();
    let mut input = String::new();
    for s in &ages {
        input.push_str(&format!("{}\n", NOW - s));
    }
    // A time in the future.
    for s in [1u64, 59, 100_000] {
        input.push_str(&format!("{}\n", NOW + s));
    }
    let got = shell(
        &root,
        "age",
        &input,
        "while read -r then; do format_age $then; print -r -- \"[$REPLY]\"; done",
    );
    assert_eq!(got.len(), ages.len() + 3);
    let thens: Vec<u64> = ages
        .iter()
        .map(|s| NOW - s)
        .chain([NOW + 1, NOW + 59, NOW + 100_000])
        .collect();
    for (line, then) in got.iter().zip(thens) {
        assert!(line.len() > 2, "oracle printed an age for {then}");
        assert_eq!(*line, format!("[{}]", format_age(NOW, then)), "then={then}");
    }
    assert!(got.iter().any(|l| l == "[now]") && got.iter().any(|l| l.ends_with("y]")));
}
