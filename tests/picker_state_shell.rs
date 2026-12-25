//! Compares the picker's remembered agent (`read_last`, `remember`,
//! `Picker::select_last_used`) with the shell's `select_last_used` and `remember_agent`.
//! Skipped unless `AGENT_DECK_SHELL_DIR` points at the shell launcher checkout.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use agent_deck::env::Env;
use agent_deck::picker::{AgentDef, Picker, read_last, remember, state_file};

fn shell_root() -> Option<PathBuf> {
    common::shell_dir()
}

/// Single-quote `s` for zsh.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn zsh(script: &str) -> String {
    let out = Command::new("zsh")
        .args(["-c", script])
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    assert!(out.status.success(), "zsh failed: {:?}", out.stderr);
    String::from_utf8(out.stdout).expect("utf-8")
}

/// Define the function `name` from the picker script.
fn extract(root: &str, function: &str) -> String {
    format!(
        "eval \"$(awk '/^{function}\\(\\) \\{{$/ {{p=1}} p {{print}} p && $0==\"}}\" {{exit}}' {root}/bin/agent-picker)\"; "
    )
}

/// An env whose state file lives under `home` (no XDG_STATE_HOME).
fn env_in(home: &Path) -> Env {
    Env::from_pairs([("HOME", home)])
}

// Sorted. Alpha and Delta are not installed; the others are.
const NAMES: [&str; 5] = ["Alpha", "Beta", "Delta", "Gamma", "Ünï Agent"];
const INSTALLED: [bool; 5] = [false, true, false, true, true];

#[derive(Clone, Copy, Debug)]
enum Mode {
    /// Some installed, the not installed group collapsed.
    Collapsed,
    /// Some installed, the not installed group expanded.
    Expanded,
    /// Nothing installed, so the missing group is open.
    NoneInstalled,
}

fn rust_picker(mode: Mode) -> Picker {
    let defs = NAMES
        .iter()
        .map(|n| AgentDef {
            name: n.to_string(),
            candidates: vec![n.to_lowercase()],
            url: "u".into(),
            description: String::new(),
            hint: String::new(),
        })
        .collect();
    let on = !matches!(mode, Mode::NoneInstalled);
    let mut p = Picker::new(defs, |d| {
        let i = NAMES.iter().position(|n| *n == d.name)?;
        (on && INSTALLED[i]).then(|| d.candidates[0].clone())
    });
    if matches!(mode, Mode::Expanded) {
        p.toggle_missing();
    }
    p
}

/// "last_used selected" from the shell (agent-deck keeps no `last_used`, see `selected_of`), 0 for none, after reading `file`.
fn shell_select(root: &str, mode: Mode, file: &Path) -> String {
    let on = !matches!(mode, Mode::NoneInstalled);
    let names: Vec<String> = NAMES.iter().map(|n| q(n)).collect();
    let bins: Vec<String> = NAMES
        .iter()
        .zip(INSTALLED)
        .map(|(n, i)| {
            if on && i {
                q(&n.to_lowercase())
            } else {
                "''".into()
            }
        })
        .collect();
    let mut s = String::new();
    for f in [
        "select_last_used",
        "count_groups",
        "agent_matches_filter",
        "select_first_listed",
        "build_view",
    ] {
        s.push_str(&extract(root, f));
    }
    s.push_str(&format!(
        "agent_names=({}); agent_bins=({}); agent_count=${{#agent_names}}; \
         installed_count=0; missing_count=0; show_missing={}; selected=1; last_used=0; \
         filter_query=''; view=(); state_file={}; \
         count_groups; build_view; select_first_listed; select_last_used; \
         print -r -- \"$last_used $selected\"",
        names.join(" "),
        bins.join(" "),
        u8::from(matches!(mode, Mode::Expanded)),
        q(&file.display().to_string()),
    ));
    zsh(&s).trim_end_matches('\n').to_string()
}

/// The part of `shell_select` agent-deck has: what is selected.
fn selected_of(shell: &str) -> &str {
    shell.split(' ').nth(1).unwrap_or("")
}

fn rust_select(mode: Mode, env: &Env) -> String {
    let mut p = rust_picker(mode);
    if let Some(name) = read_last(env) {
        p.select_last_used(&name);
    }
    let n = |o: Option<usize>| o.map_or(0, |i| i + 1);
    n(p.selected).to_string()
}

/// What the shell's `$(<file)` gives, as "N" or "R:value".
fn shell_read(file: &Path) -> String {
    zsh(&format!(
        "state_file={}; [[ -r $state_file ]] || {{ print -rn N; exit }}; \
         last=$(<$state_file); [[ -n $last ]] || {{ print -rn N; exit }}; print -rn -- \"R:$last\"",
        q(&file.display().to_string()),
    ))
}

/// None means the file does not exist.
const CONTENTS: &[Option<&str>] = &[
    None,
    Some(""),
    Some("\n"),
    Some("\n\n\n"),
    Some("Beta\n"),
    Some("Beta"),
    Some("Beta\n\n\n"),
    Some("Beta\nGamma\n"),
    Some("Gamma\nBeta\n"),
    Some("\nBeta\n"),
    Some("Beta \n"),
    Some(" Beta\n"),
    Some("beta\n"),
    Some("Be\n"),
    Some("Beta Beta\n"),
    Some("Beta\r\n"),
    Some("Nope\n"),
    Some("Alpha\n"),
    Some("Delta\n"),
    Some("Gamma\n"),
    Some("Ünï Agent\n"),
    Some("Ünï Agent\nBeta\n"),
    Some("Gamma\n\n\nBeta\n\n"),
];

fn write_state(env: &Env, content: Option<&str>) -> PathBuf {
    let file = state_file(env);
    if let Some(c) = content {
        std::fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
        std::fs::write(&file, c).expect("write");
    }
    file
}

#[test]
fn state_file_path_matches_the_shell_expression() {
    let Some(root) = shell_root() else { return };
    let _ = root;
    for (xdg, want) in [
        (Some("/x/state"), "/x/state/agent-deck/last"),
        (None, "/h/.local/state/agent-deck/last"),
        (Some(""), "/h/.local/state/agent-deck/last"),
    ] {
        let mut pairs = vec![("HOME", "/h")];
        if let Some(x) = xdg {
            pairs.push(("XDG_STATE_HOME", x));
        }
        let rust = state_file(&Env::from_pairs(pairs)).display().to_string();
        let shell = zsh(&format!(
            "HOME=/h; XDG_STATE_HOME={}; print -rn -- ${{XDG_STATE_HOME:-$HOME/.local/state}}/agent-deck/last",
            q(xdg.unwrap_or(""))
        ));
        assert_eq!(rust, shell, "{xdg:?}");
        assert_eq!(rust, want);
    }
}

#[test]
fn read_last_matches_the_shell() {
    let Some(root) = shell_root() else { return };
    let _ = root;
    let mut readable = 0;
    for content in CONTENTS {
        let tmp = tempfile::tempdir().expect("tmp");
        let env = env_in(tmp.path());
        let file = write_state(&env, *content);
        let want = shell_read(&file);
        let got = read_last(&env).map_or("N".to_string(), |s| format!("R:{s}"));
        assert_eq!(got, want, "content {content:?}");
        readable += usize::from(want.starts_with("R:"));
    }
    // The oracle really read some files.
    assert!(readable >= 10, "{readable}");
    // A directory where the file should be.
    let tmp = tempfile::tempdir().expect("tmp");
    let env = env_in(tmp.path());
    std::fs::create_dir_all(state_file(&env)).expect("mkdir");
    assert_eq!(read_last(&env), None);
    assert_eq!(shell_read(&state_file(&env)), "N");
}

#[test]
fn select_last_used_matches_the_shell() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let mut preselected = 0;
    for mode in [Mode::Collapsed, Mode::Expanded, Mode::NoneInstalled] {
        for content in CONTENTS {
            let tmp = tempfile::tempdir().expect("tmp");
            let env = env_in(tmp.path());
            let file = write_state(&env, *content);
            let want = shell_select(&root, mode, &file);
            assert!(want.split(' ').count() == 2, "oracle {want:?}");
            assert_eq!(
                rust_select(mode, &env),
                selected_of(&want),
                "{mode:?} content {content:?}"
            );
            preselected += usize::from(!want.starts_with("0 "));
        }
    }
    assert!(preselected >= 10, "{preselected}");
}

/// The shell compares with `==` inside `[[ ]]`, where the right side is a pattern.
/// Rust compares names exactly. A hand-edited state file can therefore differ.
#[test]
fn select_last_used_with_glob_characters_matches_the_shell() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    for content in ["Be?a\n", "B*\n", "*\n", "[AB]eta\n", "Gam*\n"] {
        for mode in [Mode::Collapsed, Mode::Expanded] {
            let tmp = tempfile::tempdir().expect("tmp");
            let env = env_in(tmp.path());
            let file = write_state(&env, Some(content));
            assert_eq!(
                rust_select(mode, &env),
                selected_of(&shell_select(&root, mode, &file)),
                "{mode:?} content {content:?}"
            );
        }
    }
}

#[test]
fn remember_writes_the_bytes_the_shell_writes() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let names = [
        "Beta",
        "",
        "a b",
        "-n",
        "-e foo",
        "Ünï Agent",
        "two\nlines",
        "back\\slash",
        "tab\there",
        "it's \"quoted\" $HOME `x`",
        "trailing space ",
    ];
    for before in [
        None,
        Some("a much longer previous name\nsecond line\n"),
        Some("x"),
    ] {
        for name in names {
            let rust_tmp = tempfile::tempdir().expect("tmp");
            let shell_tmp = tempfile::tempdir().expect("tmp");
            let rust_env = env_in(rust_tmp.path());
            let shell_env = env_in(shell_tmp.path());
            if let Some(b) = before {
                write_state(&rust_env, Some(b));
                write_state(&shell_env, Some(b));
            }
            remember(&rust_env, name);
            zsh(&format!(
                "{}state_file={}; remember_agent {}",
                extract(&root, "remember_agent"),
                q(&state_file(&shell_env).display().to_string()),
                q(name),
            ));
            let want = std::fs::read(state_file(&shell_env)).expect("shell wrote the file");
            assert!(want.ends_with(b"\n"), "oracle {want:?}");
            let got = std::fs::read(state_file(&rust_env)).expect("rust wrote the file");
            assert_eq!(got, want, "name {name:?} before {before:?}");
        }
    }
}

#[test]
fn remember_ignores_a_failed_write_like_the_shell() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let tmp = tempfile::tempdir().expect("tmp");
    // HOME is a regular file, so the folder cannot be created.
    let home = tmp.path().join("file");
    std::fs::write(&home, "x").expect("write");
    let env = env_in(&home);
    remember(&env, "Beta");
    assert_eq!(read_last(&env), None);
    // The shell returns 0 as well, which zsh() asserts.
    zsh(&format!(
        "{}state_file={}; remember_agent Beta; print ok",
        extract(&root, "remember_agent"),
        q(&state_file(&env).display().to_string()),
    ));
}

#[test]
fn remember_then_select_round_trips_like_the_shell() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    for mode in [Mode::Collapsed, Mode::Expanded] {
        for name in NAMES {
            let tmp = tempfile::tempdir().expect("tmp");
            let env = env_in(tmp.path());
            remember(&env, name);
            let want = shell_select(&root, mode, &state_file(&env));
            assert_eq!(
                rust_select(mode, &env),
                selected_of(&want),
                "{mode:?} {name}"
            );
        }
    }
    // Gamma is installed, so the shell does preselect it.
    let tmp = tempfile::tempdir().expect("tmp");
    let env = env_in(tmp.path());
    remember(&env, "Gamma");
    assert_eq!(
        shell_select(&root, Mode::Collapsed, &state_file(&env)),
        "4 4"
    );
}
