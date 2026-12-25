//! Compares the browser model with the shell launcher's session-browser functions.
//! Skipped unless `AGENT_DECK_SHELL_DIR` points at a checkout of the `shell-final` tag.

mod common;

use std::path::PathBuf;
use std::process::Command;

use agent_deck::browser::{Browser, Entry, project_folder_for};
use agent_deck::handoff::AgentKind;

const CLAUDE: AgentKind = AgentKind::Claude;
const OPENCODE: AgentKind = AgentKind::OpenCode;
const PI: AgentKind = AgentKind::Pi;

fn shell_root() -> Option<PathBuf> {
    common::shell_dir()
}

fn name(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::Claude => "claude",
        AgentKind::OpenCode => "opencode",
        AgentKind::Pi => "pi",
    }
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

/// Define the function `name` from the session-browser script.
fn extract(root: &str, function: &str) -> String {
    format!(
        "eval \"$(awk '/^{function}\\(\\) \\{{$/ {{p=1}} p {{print}} p && $0==\"}}\" {{exit}}' {root}/bin/session-browser)\"; "
    )
}

// ---- project_folder_for ----

const DIRS: [&str; 16] = [
    "",
    "/",
    "/Users/me/my.app",
    "/Users/me/my app",
    "/Users/me/café/日本語",
    "/Users/me/a\\b\\c",
    "C:\\Users\\me\\x",
    "/a:b:c",
    "\\leading/backslash",
    "relative/dir",
    "//double//slash//",
    "/trailing/",
    "/a-b_c.d~e",
    "/tab\there",
    "/it's \"quoted\" $HOME `x`",
    "/emoji/🚀/x",
];

#[test]
fn project_folder_for_matches_the_shell_launcher() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    for agent in [CLAUDE, OPENCODE, PI] {
        let n = name(agent);
        let mut script = format!("source {root}/sessions/{n}.zsh; ");
        for dir in DIRS {
            script.push_str(&format!(
                "print -rn -- \"$({n}_project_folder_for {})\"; print -rn -- $'\\0'; ",
                q(dir)
            ));
        }
        let out = zsh(&script);
        let want: Vec<&str> = out.strip_suffix('\0').unwrap_or(&out).split('\0').collect();
        assert_eq!(want.len(), DIRS.len(), "{n} oracle");
        for (dir, want) in DIRS.iter().zip(want) {
            assert_eq!(project_folder_for(agent, dir), want, "{n} {dir:?}");
        }
        // The oracle must not be empty for an ordinary directory.
        assert!(!project_folder_for(agent, "/Users/me/my.app").is_empty());
    }
}

// ---- the browser ----

struct Case {
    label: &'static str,
    agents: Vec<AgentKind>,
    /// The current directory.
    pwd: &'static str,
    /// (agent, folder) in the order they are added.
    sessions: Vec<(AgentKind, &'static str)>,
    /// j, k, g and G, applied after the initial select_first_listed.
    ops: &'static str,
}

/// The folder an agent keeps `/w/cur` in.
fn cur(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::Claude => "-w-cur",
        AgentKind::OpenCode => "/w/cur",
        AgentKind::Pi => "--w-cur--",
    }
}

const WALK: &str =
    "jjjjjjjjjjjjjjjjjjjjjjjjkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkGjjkkkgkkGGjjggjkjkjkjkjk";

fn cases() -> Vec<Case> {
    let c = |a| (a, cur(a));
    let mut v = vec![
        Case {
            label: "no sessions, one agent",
            agents: vec![CLAUDE],
            pwd: "/w/cur",
            sessions: vec![],
            ops: "jkgGjk",
        },
        Case {
            label: "no sessions, three agents",
            agents: vec![CLAUDE, OPENCODE, PI],
            pwd: "/w/cur",
            sessions: vec![],
            ops: "jkgGjk",
        },
        Case {
            label: "one session, other project",
            agents: vec![CLAUDE],
            pwd: "/w/cur",
            sessions: vec![(CLAUDE, "x")],
            ops: "jkgGjkjg",
        },
        Case {
            label: "one session, current project",
            agents: vec![OPENCODE],
            pwd: "/w/cur",
            sessions: vec![c(OPENCODE)],
            ops: "jkgGjk",
        },
        Case {
            label: "one session in a multi-agent browser",
            agents: vec![CLAUDE, OPENCODE, PI],
            pwd: "/w/cur",
            sessions: vec![(OPENCODE, "x")],
            ops: "jkgGjk",
        },
        Case {
            label: "one agent, interleaved, current in the middle",
            agents: vec![CLAUDE],
            pwd: "/w/cur",
            sessions: vec![
                (CLAUDE, "a"),
                (CLAUDE, "b"),
                (CLAUDE, "a"),
                c(CLAUDE),
                (CLAUDE, "b"),
                c(CLAUDE),
                (CLAUDE, "a"),
                (CLAUDE, "d"),
            ],
            ops: WALK,
        },
        Case {
            label: "one agent, interleaved, no current",
            agents: vec![PI],
            pwd: "/w/cur",
            sessions: vec![
                (PI, "a"),
                (PI, "b"),
                (PI, "a"),
                (PI, "c"),
                (PI, "b"),
                (PI, "a"),
            ],
            ops: WALK,
        },
        Case {
            label: "one agent, current first",
            agents: vec![OPENCODE],
            pwd: "/w/cur",
            sessions: vec![c(OPENCODE), (OPENCODE, "a"), c(OPENCODE), (OPENCODE, "b")],
            ops: WALK,
        },
        Case {
            label: "one agent, current last",
            agents: vec![OPENCODE],
            pwd: "/w/cur",
            sessions: vec![(OPENCODE, "a"), (OPENCODE, "b"), c(OPENCODE)],
            ops: WALK,
        },
    ];
    // Sessions added agent by agent, as the readers do; the current project is
    // in the first, middle, last or no section.
    let all = [CLAUDE, OPENCODE, PI];
    for (label, with_current) in [
        ("current in first section", Some(CLAUDE)),
        ("current in middle section", Some(OPENCODE)),
        ("current in last section", Some(PI)),
        ("current in no section", None),
    ] {
        let mut sessions = Vec::new();
        for a in all {
            sessions.push((a, "p1"));
            if with_current == Some(a) {
                sessions.push(c(a));
            }
            sessions.push((a, "p2"));
            sessions.push((a, "p1"));
            if with_current == Some(a) {
                sessions.push(c(a));
            }
            sessions.push((a, "p3"));
        }
        v.push(Case {
            label,
            agents: all.to_vec(),
            pwd: "/w/cur",
            sessions,
            ops: WALK,
        });
    }
    // Interleaved across agents, which a reader never does but add_session allows.
    v.push(Case {
        label: "interleaved across agents",
        agents: all.to_vec(),
        pwd: "/w/cur",
        sessions: vec![
            (PI, "a"),
            (CLAUDE, "a"),
            (OPENCODE, "a"),
            (CLAUDE, "b"),
            c(PI),
            (PI, "a"),
            c(CLAUDE),
            (OPENCODE, "b"),
            (CLAUDE, "a"),
            c(OPENCODE),
            (PI, "z"),
        ],
        ops: WALK,
    });
    // The same folder name in two agents is two projects.
    v.push(Case {
        label: "same folder in two agents",
        agents: vec![CLAUDE, PI],
        pwd: "/w/cur",
        sessions: vec![
            (CLAUDE, "same"),
            (PI, "same"),
            (CLAUDE, "same"),
            (PI, "same"),
        ],
        ops: WALK,
    });
    v.push(Case {
        label: "subset claude and pi",
        agents: vec![CLAUDE, PI],
        pwd: "/w/cur",
        sessions: vec![(CLAUDE, "a"), c(CLAUDE), (PI, "a"), c(PI), (PI, "b")],
        ops: WALK,
    });
    v.push(Case {
        label: "subset opencode and pi",
        agents: vec![OPENCODE, PI],
        pwd: "/w/cur",
        sessions: vec![(OPENCODE, "a"), (PI, "a"), c(PI), (PI, "b")],
        ops: WALK,
    });
    v.push(Case {
        label: "an agent without sessions has no heading",
        agents: all.to_vec(),
        pwd: "/w/cur",
        sessions: vec![(CLAUDE, "a"), c(CLAUDE), (PI, "a"), (PI, "b")],
        ops: WALK,
    });
    v.push(Case {
        label: "the first agent has no sessions",
        agents: all.to_vec(),
        pwd: "/w/cur",
        sessions: vec![(OPENCODE, "a"), (PI, "a")],
        ops: WALK,
    });
    // Another directory, and a hostile one: no project can match it.
    v.push(Case {
        label: "current directory with dots and spaces matches nothing",
        agents: all.to_vec(),
        pwd: "/w/my app.v2",
        sessions: vec![
            (CLAUDE, "-w-my-app-v2"),
            (OPENCODE, "/w/my app.v2"),
            (PI, "--w-my app.v2--"),
        ],
        ops: WALK,
    });
    // A long list for scrolling to both ends.
    let mut long = Vec::new();
    for i in 0..40 {
        let a = all[i % 3];
        long.push((a, ["a", "b", "c", "d", "e"][i % 5]));
    }
    v.push(Case {
        label: "forty sessions",
        agents: all.to_vec(),
        pwd: "/w/cur",
        sessions: long,
        ops: "GkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkkgjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjG",
    });
    v
}

/// The shell's lines: one per step.
fn shell_lines(root: &str, case: &Case) -> Vec<String> {
    let mut s = String::from("zmodload zsh/stat; add_session() { :; }; ");
    for n in ["claude", "opencode", "pi"] {
        s.push_str(&format!("source {root}/sessions/{n}.zsh; "));
    }
    for f in [
        "add_session",
        "order_projects",
        "build_view",
        "select_first_listed",
        "select_last_listed",
        "move_selection",
    ] {
        s.push_str(&extract(root, f));
    }
    s.push_str(
        "typeset -A project_for_folder; session_refs=() session_ids=() session_projects=() \
         session_times=() session_agents=() project_folders=() project_agents=() \
         project_newest_session=() project_session_counts=() project_order=() view=() \
         selected=0 section_offset=1000000; ",
    );
    let names: Vec<&str> = case.agents.iter().map(|a| name(*a)).collect();
    s.push_str(&format!(
        "agents=({}); multi={}; PWD={}; ",
        names.join(" "),
        i32::from(names.len() > 1),
        q(case.pwd)
    ));
    for (i, (a, folder)) in case.sessions.iter().enumerate() {
        s.push_str(&format!(
            "add_session {} {} r{i} i{i} {}; ",
            name(*a),
            q(folder),
            10_000 - i
        ));
    }
    s.push_str(
        "session_count=${#session_refs}; \
         dump() { print -r -- \"sp=${(j: :)session_projects} po=${(j: :)project_order} \
pa=${(j: :)project_agents} pn=${(j: :)project_newest_session} pc=${(j: :)project_session_counts} \
view=${(j: :)view} sel=$selected\" }; \
         order_projects; build_view; select_first_listed; dump; ",
    );
    for op in case.ops.chars() {
        s.push_str(match op {
            'j' => "move_selection 1; ",
            'k' => "move_selection -1; ",
            'g' => "select_first_listed; ",
            'G' => "select_last_listed; ",
            _ => "",
        });
        s.push_str("dump; ");
    }
    zsh(&s).lines().map(str::to_owned).collect()
}

fn join<T: ToString>(items: impl IntoIterator<Item = T>) -> String {
    items
        .into_iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Rust browser in the shell's notation: 1-based, headings negative.
fn rust_line(b: &Browser) -> String {
    let view = b.view.iter().map(|e| match e {
        Entry::Session(n) => (*n as i64) + 1,
        Entry::Project(n) => -((*n as i64) + 1),
        Entry::Section(a) => {
            let at = b.agents.iter().position(|x| x == a).expect("agent listed");
            -1_000_000 - (at as i64 + 1)
        }
    });
    format!(
        "sp={} po={} pa={} pn={} pc={} view={} sel={}",
        join(b.sessions.iter().map(|s| s.project + 1)),
        join(b.project_order.iter().map(|p| p + 1)),
        join(b.projects.iter().map(|p| name(p.agent))),
        join(b.projects.iter().map(|p| p.newest_session + 1)),
        join(b.projects.iter().map(|p| p.session_count)),
        join(view),
        b.selected.map_or(0, |s| s + 1),
    )
}

fn rust_lines(case: &Case) -> Vec<String> {
    let mut b = Browser::new(case.agents.clone());
    for (i, (a, folder)) in case.sessions.iter().enumerate() {
        // The folder is the project key, exactly as the shell takes it.
        b.add_session(
            *a,
            folder,
            &format!("r{i}"),
            &format!("i{i}"),
            10_000 - i as u64,
        );
    }
    b.order_projects(|a| project_folder_for(a, case.pwd));
    b.build_view();
    b.select_first_listed();
    let mut lines = vec![rust_line(&b)];
    for op in case.ops.chars() {
        match op {
            'j' => b.move_selection(1),
            'k' => b.move_selection(-1),
            'g' => b.select_first_listed(),
            'G' => b.select_last_listed(),
            _ => {}
        }
        lines.push(rust_line(&b));
    }
    lines
}

#[test]
fn browser_matches_the_shell_launcher() {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let mut walked = 0;
    for case in cases() {
        let want = shell_lines(&root, &case);
        let got = rust_lines(&case);
        assert_eq!(
            want.len(),
            case.ops.chars().count() + 1,
            "{} oracle",
            case.label
        );
        if !case.sessions.is_empty() {
            // The oracle is not empty: every session is listed and one is selected.
            let first = &want[0];
            assert!(!first.contains("view= "), "{} view", case.label);
            assert!(!first.ends_with("sel=0"), "{} selection", case.label);
            let view = first.split(" view=").nth(1).expect("view");
            let view = view.split(" sel=").next().expect("view");
            assert!(
                view.split(' ').count() > case.sessions.len(),
                "{} view has headings",
                case.label
            );
        }
        for (step, (w, g)) in want.iter().zip(&got).enumerate() {
            assert_eq!(g, w, "{} step {step}", case.label);
            walked += 1;
        }
    }
    assert!(walked > 500, "walked {walked} steps");
}
