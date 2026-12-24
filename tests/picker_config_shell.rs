//! Compares the picker config parser with the shell launcher's `load_agents`.
//! Skipped unless `AGENT_DECK_SHELL_DIR` points at the agent-deck-shell checkout.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_deck::env::Env;
use agent_deck::picker::{EMBEDDED_CONFIG, installed_binary, parse};

fn shell_root() -> Option<PathBuf> {
    std::env::var_os("AGENT_DECK_SHELL_DIR").map(PathBuf::from)
}

/// Binaries that exist (executable) in the stub PATH folder.
const STUBS: [&str; 6] = ["alpha", "beta", "gamma", "claude", "pi", "日本"];

fn cases() -> Vec<(&'static str, String)> {
    let long = format!("A|alpha|u|{}|h\nB|beta|u\n", "x".repeat(20000));
    let ten: String = (0..12)
        .map(|i| format!("Agent {i:02}|alpha|u{i}\n"))
        .collect();
    let cases: Vec<(&str, &str)> = vec![
        ("shipped", EMBEDDED_CONFIG),
        ("empty", ""),
        ("only comments", "# one\n# two\n   # three\n"),
        ("blank and spaces", "\n   \n\t\nA|alpha|u\n  \n"),
        ("comments", "# c\nA|alpha|u|d|h\n#B|beta|u\n"),
        ("crlf", "A|alpha|u|d|h\r\nB|beta|u\r\n\r\n"),
        ("no final newline", "A|alpha|u"),
        ("2 fields", "A|alpha\nB|beta|u\n"),
        ("3 fields", "A|alpha|u\n"),
        ("4 fields", "A|alpha|u|d\n"),
        ("5 fields", "A|alpha|u|d|h\n"),
        ("6 fields", "A|alpha|u|d|h|x\nB|beta|u\n"),
        ("1 field", "A\nB|beta|u\n"),
        ("empty name", "|alpha|u|d\nB|beta|u\n"),
        ("empty binary", "A||u|d\nB|beta|u\n"),
        ("empty url", "A|alpha||d\nB|beta|u\n"),
        ("empty desc", "A|alpha|u||h\n"),
        ("empty hint", "A|alpha|u|d|\n"),
        ("trailing bar 3", "A|alpha|u|\n"),
        ("trailing bar 4", "A|alpha|u|d|\n"),
        ("trailing double bar", "A|alpha|u||\n"),
        ("trailing double bar 3", "A|alpha|u||||\n"),
        ("trailing triple", "A|alpha|u|||\n"),
        ("leading bar", "|alpha|u\n"),
        ("only bars", "|||\n||||\n|\n"),
        ("a|b|c|", "a|b|c|\n"),
        ("a|b|c||", "a|b|c||\n"),
        ("a||c", "a||c\n"),
        ("|b|c", "|b|c\n"),
        (
            "candidates",
            "A|nope,beta|u\nB|nope,also|u\nC|alpha,beta|u\n",
        ),
        (
            "candidate commas",
            "A|,beta|u\nB|beta,|u\nC|,,|u\nD|nope,,gamma|u\n",
        ),
        ("missing first candidate", "A|nope,alpha|u\n"),
        // not compared: zsh counts non-executable files and directories on PATH as commands
        ("spaces around", "A | alpha | u | d | h \n  B|beta|u\n"),
        ("duplicates", "A|alpha|u\nA|alpha|u\nA|beta|v\n"),
        (
            "case",
            "b|beta|u\nB|beta|u\na|alpha|u\nA|alpha|v\nC|gamma|u\nc|gamma|w\n",
        ),
        // not compared: zsh sorts punctuation by locale collation, see report
        (
            "non-ascii",
            "Ecran|alpha|u|déjà vu\nzed|beta|u\nea|beta|u\nfoo|日本|u|日本語の説明|ヒント\nb|pi|ü\n",
        ),
        ("long line", &long),
        ("nine plus", &ten),
        ("hash inside", "A|alpha|u#x|d#y\n #B|alpha|u\n"),
        ("tabs", "A|alpha|u|d\t|h\n\tB|beta|u\n"),
    ];
    cases.into_iter().map(|(l, t)| (l, t.to_owned())).collect()
}

fn zsh(script: &str, path: &Path) -> String {
    let out = Command::new("zsh")
        .args(["-c", script])
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .env("STUB_PATH", path)
        .output()
        .expect("zsh runs");
    assert!(out.status.success(), "zsh failed: {:?}", out.stderr);
    String::from_utf8(out.stdout).expect("utf-8")
}

fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// What the shell produced, as `name|candidates|url|desc|hint|bin|shortcut` records plus the message.
fn shell_result(root: &str, conf: &Path, stub: &Path) -> (Vec<Vec<String>>, String) {
    let script = format!(
        "eval \"$(awk '/^load_agents\\(\\) \\{{$/ {{p=1}} p {{print}} p && $0==\"}}\" {{exit}}' {root}/bin/agent-picker)\"; \
         agents_file={conf}; message=''; \
         agent_names=() agent_urls=() agent_descriptions=() agent_hints=() agent_bins=() agent_candidates=() agent_shortcuts=(); \
         typeset -A agent_for_shortcut; \
         PATH=$STUB_PATH; rehash; load_agents; \
         for (( i=1; i<=${{#agent_names}}; i++ )); do \
           print -rn -- \"$agent_names[i]\"$'\\x1f'\"$agent_candidates[i]\"$'\\x1f'\"$agent_urls[i]\"$'\\x1f'\"$agent_descriptions[i]\"$'\\x1f'\"$agent_hints[i]\"$'\\x1f'\"$agent_bins[i]\"$'\\x1f'\"$agent_shortcuts[i]\"$'\\x1e'; \
         done; \
         print -rn -- $'\\x1d'\"$message\"",
        conf = q(&conf.display().to_string())
    );
    let out = zsh(&script, stub);
    let (records, message) = out.split_once('\x1d').expect("separator");
    let rows = records
        .split('\x1e')
        .filter(|r| !r.is_empty())
        .map(|r| r.split('\x1f').map(str::to_owned).collect())
        .collect();
    (rows, message.to_owned())
}

#[test]
fn parse_matches_the_shell_load_agents() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let tmp = tempfile::tempdir().expect("tmp");
    let stub = tmp.path().join("bin");
    fs::create_dir(&stub).expect("stub dir");
    fs::create_dir(stub.join("adir")).expect("dir");
    fs::write(stub.join("noexec"), "").expect("noexec");
    let mut names: Vec<String> = STUBS.iter().map(|s| s.to_string()).collect();
    // every first-choice binary of the shipped conf is installed for that case
    for a in parse(EMBEDDED_CONFIG).agents {
        names.extend(a.candidates.first().cloned());
    }
    for n in &names {
        let f = stub.join(n);
        fs::write(&f, "#!/bin/sh\n").expect("stub");
        fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let env = Env::from_pairs([("PATH", stub.as_os_str().to_owned())]);
    let conf_path = tmp.path().join("agents.conf");

    for (label, text) in &cases() {
        fs::write(&conf_path, text).expect("conf");
        let (rows, message) = shell_result(&root, &conf_path, &stub);
        let config = parse(text);
        let ctx = format!("case {label:?}: {text:?}");

        let mut shortcut = 0;
        let rust: Vec<Vec<String>> = config
            .agents
            .iter()
            .map(|a| {
                let bin = installed_binary(&env, &a.candidates).unwrap_or_default();
                let key = if !bin.is_empty() && shortcut < 9 {
                    shortcut += 1;
                    shortcut.to_string()
                } else {
                    String::new()
                };
                vec![
                    a.name.clone(),
                    a.candidates.join(","),
                    a.url.clone(),
                    a.description.clone(),
                    a.hint.clone(),
                    bin,
                    key,
                ]
            })
            .collect();
        // the shell keeps the raw field; zsh's ${(s:,:)} drops empty candidates, as Rust does
        let rows: Vec<Vec<String>> = rows
            .into_iter()
            .map(|mut r| {
                r[1] = r[1]
                    .split(',')
                    .filter(|c| !c.is_empty())
                    .collect::<Vec<_>>()
                    .join(",");
                r
            })
            .collect();
        assert_eq!(rust, rows, "{ctx}");

        let expected = if config.skipped == 0 {
            String::new()
        } else {
            format!(
                "Skipped {} malformed line(s) in {}",
                config.skipped,
                conf_path.display()
            )
        };
        assert_eq!(expected, message, "{ctx}");
    }

    // the oracle must not be empty for the shipped conf
    fs::write(&conf_path, EMBEDDED_CONFIG).expect("conf");
    let (rows, message) = shell_result(&root, &conf_path, &stub);
    assert!(rows.len() >= 3, "shell parsed {} agents", rows.len());
    assert!(rows.iter().any(|r| !r[5].is_empty()), "no installed agent");
    assert!(message.is_empty());
    fs::write(&conf_path, "x\n").expect("conf");
    let (rows, message) = shell_result(&root, &conf_path, &stub);
    assert!(
        rows.is_empty() && message.starts_with("Skipped 1 "),
        "{message}"
    );
}
