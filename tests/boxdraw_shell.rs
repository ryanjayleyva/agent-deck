//! Compares `box_rule`, `Style::key_hint` and the style constants with the shell
//! launcher. Skipped unless `AGENT_DECK_SHELL_DIR` points at a checkout of it.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use agent_deck::tui::boxdraw::box_rule;
use agent_deck::tui::style::Style;

/// The color setup of bin/session-browser, copied.
const COLORS: &str = "bold=$'\\033[1m'; dim=$'\\033[2m'; invert=$'\\033[7m'; reset=$'\\033[0m'
if [[ -n ${NO_COLOR-} ]]; then
  accent=\"\" green=\"\" yellow=\"\"
  selected_style=$invert
else
  accent=$'\\033[34m'; green=$'\\033[32m'; yellow=$'\\033[33m'
  selected_style=$'\\033[44m\\033[30m'
fi
border=$dim
";

/// Run `body` in zsh with `box_rule` and `key_hint` defined; cases come on stdin.
fn shell(root: &str, color: bool, name: &str, input: &str, body: &str) -> Vec<String> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join(format!("boxdraw_{name}.txt"));
    fs::write(&file, input).expect("write cases");
    let script = format!(
        "eval \"$(awk '/^box_rule\\(\\) \\{{/{{p=1}} p{{print}} p&&/^}}$/{{exit}}' {root}/bin/session-browser)\"; \
         eval \"$(awk '/^key_hint\\(\\) \\{{/{{p=1}} p{{print}} p&&/^}}$/{{exit}}' {root}/lib/tui.zsh)\"; \
         {COLORS}{body}",
    );
    let mut command = Command::new("zsh");
    command
        .args(["-c", &script])
        .stdin(fs::File::open(&file).expect("open cases"))
        .env_clear()
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin")
        .env("LC_ALL", "en_US.UTF-8");
    if !color {
        command.env("NO_COLOR", "1");
    }
    let out = command.output().expect("zsh runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn cases() -> Vec<(usize, char, char, String, String)> {
    let corners = [('╭', '╮'), ('├', '┤'), ('╰', '╯')];
    let mut cases = Vec::new();
    for inner in [1usize, 4, 5, 9, 10, 11, 20, 80, 200] {
        let mut titles: Vec<String> = [
            "",
            "a",
            "Preview",
            "proj (12)",
            "日本語のタイトル",
            "🙂🙂 emoji 🙂",
            "é",
        ]
        .map(str::to_owned)
        .to_vec();
        for n in [
            inner.saturating_sub(5),
            inner.saturating_sub(4),
            inner.saturating_sub(3),
            inner,
            inner + 1,
            inner + 30,
        ] {
            titles.push("x".repeat(n));
            titles.push("日".repeat(n / 2));
            titles.push("🙂".repeat(n / 2));
            titles.push(format!("{}日", "y".repeat(n.saturating_sub(1))));
        }
        let mut notes: Vec<String> = ["", "▲ 3 more", "▼ 12 more", "n", "日本"]
            .map(str::to_owned)
            .to_vec();
        for n in [
            inner.saturating_sub(4),
            inner.saturating_sub(3),
            inner.saturating_sub(2),
            inner,
            inner + 5,
        ] {
            notes.push("n".repeat(n));
        }
        for (i, title) in titles.iter().enumerate() {
            for (j, note) in notes.iter().enumerate() {
                let (l, r) = corners[(i + j) % 3];
                cases.push((inner, l, r, title.clone(), note.clone()));
            }
        }
    }
    cases
}

fn check_rules(color: bool) {
    let Some(root) = std::env::var_os("AGENT_DECK_SHELL_DIR") else {
        return;
    };
    let root = root.to_str().expect("utf-8 path");
    let cases = cases();
    let mut input = String::new();
    for (inner, l, r, title, note) in &cases {
        writeln!(input, "{inner}|{l}{r}|{title}|{note}").unwrap();
    }
    let got = shell(
        root,
        color,
        if color { "rule_color" } else { "rule_plain" },
        &input,
        "while IFS='|' read -r box_inner lr title note; do box_rule ${lr[1]} ${lr[2]} \"$title\" \"$note\"; done",
    );
    assert_eq!(got.len(), cases.len(), "oracle printed every case");
    assert!(cases.len() > 1500, "enough cases: {}", cases.len());
    assert!(
        got.iter().all(|l| l.contains('─') || l.contains('…')),
        "meaningful oracle"
    );
    let style = Style::new(color);
    for (line, (inner, l, r, title, note)) in got.iter().zip(&cases) {
        assert_eq!(
            *line,
            box_rule(&style, *inner, *l, *r, title, note),
            "inner={inner} left={l} right={r} title={title:?} note={note:?} color={color}"
        );
    }
}

#[test]
fn box_rule_matches_shell_with_color() {
    check_rules(true);
}

#[test]
fn box_rule_matches_shell_without_color() {
    check_rules(false);
}

fn check_style(color: bool) {
    let Some(root) = std::env::var_os("AGENT_DECK_SHELL_DIR") else {
        return;
    };
    let root = root.to_str().expect("utf-8 path");
    let hints = [
        ("enter", "copy"),
        ("q", "quit"),
        ("↑↓", "move"),
        ("", ""),
        ("日", "🙂 x"),
    ];
    let mut input = String::new();
    for (k, t) in hints {
        writeln!(input, "{k}|{t}").unwrap();
    }
    let got = shell(
        root,
        color,
        if color { "style_color" } else { "style_plain" },
        &input,
        "print -r -- \"[$bold][$dim][$invert][$accent][$green][$yellow][$selected_style][$reset]\"; \
         while IFS='|' read -r k t; do key_hint \"$k\" \"$t\"; print; done",
    );
    assert_eq!(got.len(), 1 + hints.len());
    let s = Style::new(color);
    let consts = format!(
        "[{}][{}][{}][{}][{}][{}][{}][{}]",
        s.bold, s.dim, s.invert, s.accent, s.green, s.yellow, s.selected, s.reset
    );
    assert_eq!(got[0], consts, "color={color}");
    assert!(got[0].contains("\u{1b}[1m"), "meaningful oracle");
    for (line, (k, t)) in got[1..].iter().zip(hints) {
        assert_eq!(
            *line,
            s.key_hint(k, t),
            "key={k:?} text={t:?} color={color}"
        );
    }
}

#[test]
fn style_matches_shell_with_color() {
    check_style(true);
}

#[test]
fn style_matches_shell_without_color() {
    check_style(false);
}
