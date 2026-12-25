//! Compares `plan_window` with the shell launcher's `plan_list_window`. Skipped
//! unless `AGENT_DECK_SHELL_DIR` points at a checkout of the shell launcher.

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use agent_deck::browser::{Entry, plan_window};
use agent_deck::handoff::AgentKind;

const SECTION_OFFSET: i64 = 1_000_000;

/// A view as projects per agent: `None` means no section headings.
type Spec = Vec<(Option<AgentKind>, Vec<usize>)>;

fn section_number(agent: AgentKind) -> i64 {
    match agent {
        AgentKind::Claude => 1,
        AgentKind::OpenCode => 2,
        AgentKind::Pi => 3,
    }
}

/// The view in Rust entries and in the shell's signed numbers.
fn build(spec: &Spec) -> (Vec<Entry>, Vec<i64>) {
    let (mut view, mut codes) = (Vec::new(), Vec::new());
    let (mut session, mut project) = (0usize, 0usize);
    for (agent, projects) in spec {
        if let Some(agent) = agent {
            view.push(Entry::Section(*agent));
            codes.push(-SECTION_OFFSET - section_number(*agent));
        }
        for &count in projects {
            view.push(Entry::Project(project));
            codes.push(-(project as i64) - 1);
            project += 1;
            for _ in 0..count {
                view.push(Entry::Session(session));
                codes.push(session as i64 + 1);
                session += 1;
            }
        }
    }
    (view, codes)
}

fn specs() -> Vec<Spec> {
    let (c, o, p) = (AgentKind::Claude, AgentKind::OpenCode, AgentKind::Pi);
    let mut specs: Vec<Spec> = vec![
        vec![(None, vec![1])],
        vec![(None, vec![4])],
        vec![(None, vec![1, 1, 1, 1])],
        vec![(None, vec![2, 3, 1, 4, 2])],
        vec![(None, vec![4, 4, 4, 4])],
        vec![(Some(c), vec![1])],
        vec![(Some(c), vec![2, 1]), (Some(p), vec![3])],
        vec![(Some(c), vec![1]), (Some(o), vec![1]), (Some(p), vec![1])],
        vec![
            (Some(c), vec![3, 2]),
            (Some(o), vec![1, 4]),
            (Some(p), vec![2, 2]),
        ],
        vec![(Some(o), vec![4, 4]), (Some(p), vec![1, 1, 1])],
    ];
    // A few pseudo-random ones, deterministic.
    let mut state = 12345u64;
    let mut next = |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    for _ in 0..8 {
        let agents = [c, o, p];
        let sectioned = next(2) == 0;
        let mut spec: Spec = Vec::new();
        for agent in agents
            .iter()
            .take(if sectioned { 1 + next(3) as usize } else { 1 })
        {
            let projects = (0..1 + next(3)).map(|_| 1 + next(4) as usize).collect();
            spec.push((sectioned.then_some(*agent), projects));
        }
        specs.push(spec);
    }
    specs
}

fn join(codes: &[i64]) -> String {
    codes
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Run `body` in zsh with `plan_list_window` defined; stdin lines come from `input`.
fn shell(root: &str, name: &str, input: &str, body: &str) -> Vec<String> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join(format!("browser_window_{name}.txt"));
    fs::write(&file, input).expect("write cases");
    let script = format!(
        "eval \"$(awk '/^plan_list_window\\(\\) \\{{/{{p=1}} p{{print}} p&&/^}}$/{{exit}}' {root}/bin/session-browser)\"; \
         section_offset={SECTION_OFFSET}; {body}",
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
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn window_matches_shell() {
    let Some(root) = common::shell_dir() else {
        return;
    };
    let root = root.to_str().expect("utf-8 path");

    let mut input = String::new();
    let mut cases = Vec::new();
    for spec in specs() {
        let (view, codes) = build(&spec);
        let len = view.len();
        let sessions = codes.iter().filter(|&&c| c > 0).count();
        for selected in 0..sessions {
            for first in [0, 1, 2, len / 2, len.saturating_sub(1), len, len + 7] {
                for rows in 1..=len {
                    writeln!(
                        input,
                        "{} {} {rows} {}",
                        selected + 1,
                        first + 1,
                        join(&codes)
                    )
                    .unwrap();
                    cases.push((view.clone(), selected, first, rows));
                }
            }
        }
    }
    let got = shell(
        root,
        "plan",
        &input,
        "while read -r sel first rows vw; do view=(${=vw}); selected=$sel; first_visible=$first; \
         visible_rows=$rows; plan_list_window; print -r -- $first_visible $last_visible $above $below; done",
    );
    assert_eq!(got.len(), cases.len(), "oracle printed every case");
    assert!(cases.len() > 5000, "enough cases: {}", cases.len());
    for (line, (view, selected, first, rows)) in got.iter().zip(&cases) {
        let w = plan_window(view, *selected, *first, *rows);
        let ours = format!(
            "{} {} {} {}",
            w.first_visible + 1,
            w.last_visible + 1,
            w.above,
            w.below
        );
        assert_eq!(
            *line, ours,
            "selected={selected} first={first} rows={rows} view={view:?}"
        );
    }
}

#[test]
fn walking_the_list_matches_shell() {
    let Some(root) = common::shell_dir() else {
        return;
    };
    let root = root.to_str().expect("utf-8 path");

    let mut input = String::new();
    let mut cases = Vec::new();
    for spec in specs() {
        let (view, codes) = build(&spec);
        for rows in 1..=view.len() {
            writeln!(input, "{rows} {}", join(&codes)).unwrap();
            cases.push((view.clone(), rows));
        }
    }
    let got = shell(
        root,
        "walk",
        &input,
        "while read -r rows vw; do view=(${=vw}); visible_rows=$rows; first_visible=1; \
         sels=(${(M)view:#<1->}); for s in $sels ${(Oa)sels}; do selected=$s; plan_list_window; \
         print -r -- $first_visible $last_visible $above $below; done; print -r -- end; done",
    );
    let mut lines = got.iter();
    for (view, rows) in &cases {
        let sessions: Vec<usize> = view
            .iter()
            .filter_map(|e| {
                if let Entry::Session(n) = e {
                    Some(*n)
                } else {
                    None
                }
            })
            .collect();
        let order = sessions.iter().chain(sessions.iter().rev());
        let mut first = 0;
        for selected in order {
            let w = plan_window(view, *selected, first, *rows);
            first = w.first_visible;
            let ours = format!(
                "{} {} {} {}",
                w.first_visible + 1,
                w.last_visible + 1,
                w.above,
                w.below
            );
            let want = lines.next().expect("oracle line");
            assert_eq!(
                want, &ours,
                "walk selected={selected} rows={rows} view={view:?}"
            );
        }
        assert_eq!(lines.next().map(String::as_str), Some("end"));
    }
    assert!(lines.next().is_none());
}
