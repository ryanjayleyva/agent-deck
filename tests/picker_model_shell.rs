//! Compares the picker model with the shell launcher's agent-picker functions
//! (load_agents, count_groups, build_view, select_first_listed and the operations).
//! Skipped unless `AGENT_DECK_SHELL_DIR` points at a checkout of the `shell-final` tag.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_deck::env::Env;
use agent_deck::picker::{Picker, Row, installed_binary, parse};

const FUNCTIONS: [&str; 11] = [
    "load_agents",
    "count_groups",
    "agent_matches_filter",
    "select_first_listed",
    "build_view",
    "toggle_missing",
    "move_selection",
    "apply_filter",
    "append_to_filter",
    "delete_filter_character",
    "stop_filter",
];

fn shell_root() -> Option<PathBuf> {
    std::env::var_os("AGENT_DECK_SHELL_DIR").map(PathBuf::from)
}

/// Single-quote `s` for zsh.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// One step after the start-up sequence.
/// `j`, `k`: move; `t`: toggle_missing; `/`: start filtering; `+x`: type x;
/// `-`: delete_filter_character; `s`: stop_filter.
type Ops = &'static [&'static str];

struct Case {
    label: &'static str,
    conf: &'static str,
    /// Binaries that exist on PATH.
    installed: &'static [&'static str],
    ops: Ops,
}

const BASIC: &str = "\
# a comment
Claude Code|claude|https://c||desc|--hint
OpenCode|opencode,oc|https://o
Pi|pi|https://p|about pi
Gemini CLI|gemini|https://g
Zürich Agent|zurich|https://e

zeta agent|zeta|https://z|d|h
Alpha-Beta Gamma|alpha|https://a
";

// Empty and trailing fields, too many fields, empty name, binary or url, odd spacing.
const MALFORMED: &str = "\
n1|b|c|
n2|b|c||
n3|b|c|||
n4||c
|b|c
n5|b|
n6|b
n7|b|c|d|e|f
n8|n8|c|d|e
Zed|z1,,z2|u
Last|zz|u|desc with ' quote
Spaced|sp|u
";

fn ten() -> String {
    (1..=12)
        .map(|i| format!("Agent {i:02}|bin{i}|https://x/{i}\n"))
        .collect()
}

// Names in mixed case, some a prefix of another. Names with accents or punctuation are left
// out on purpose: the shell sorts them by the locale's collation and Rust by code point.
const COLLATION: &str = "\
Gemini|gemini|u
eclair|ec|u
Zed|zed|u
Zeta|zeta|u
alpha|al|u
Pi|pi|u
Pi Mono|pimono|u
Claude Code|claude|u
Claude|cl|u
OpenCode|opencode|u
";

const WALK: Ops = &[
    "j", "j", "j", "j", "j", "j", "j", "j", "j", "j", "j", "j", "k", "k", "k", "k", "k", "k", "k",
    "k", "k", "k", "k", "k", "k", "k", "j", "t", "j", "j", "j", "k", "k", "k", "k", "t", "k", "j",
    "j", "t", "j", "j", "j", "j", "j", "j", "j", "j",
];

const TYPING: Ops = &[
    "t", "/", "+a", "j", "k", "+l", "+p", "-", "-", "-", "-", "-", "+g", "+e", "+m", "j", "j", "s",
    "j", "/", "+x", "+y", "+z", "+z", "+y", "j", "k", "t", "-", "-", "-", "-", "-", "/", "+ü", "j",
    "+c", "s", "/", "+Ü", "+C", "-", "-", "-", "+-", "j", "k", "s", "/", "+ ", "+b", "j", "-", "-",
    "-", "t", "/", "+ü", "-", "+u", "+b", "-", "-", "-", "+Ü", "s", "t", "/", "+p", "+i", "j", "k",
    "s", "/", "+c", "+l", "+a", "+u", "+d", "+e", "t", "s", "/", "+c", "t", "t", "j", "s",
];

fn cases() -> Vec<Case> {
    let ten = Box::leak(ten().into_boxed_str());
    let all_basic = &[
        "claude", "opencode", "oc", "pi", "gemini", "zurich", "zeta", "alpha",
    ];
    let all_ten: &[&str] = &[
        "bin1", "bin2", "bin3", "bin4", "bin5", "bin6", "bin7", "bin8", "bin9", "bin10", "bin11",
        "bin12",
    ];
    vec![
        Case {
            label: "basic, none installed",
            conf: BASIC,
            installed: &[],
            ops: WALK,
        },
        Case {
            label: "basic, none installed, typing",
            conf: BASIC,
            installed: &[],
            ops: TYPING,
        },
        Case {
            label: "basic, all installed",
            conf: BASIC,
            installed: all_basic,
            ops: WALK,
        },
        Case {
            label: "basic, all installed, typing",
            conf: BASIC,
            installed: all_basic,
            ops: TYPING,
        },
        Case {
            label: "basic, some installed",
            conf: BASIC,
            installed: &["claude", "oc", "zeta", "zurich"],
            ops: WALK,
        },
        Case {
            label: "basic, some installed, typing",
            conf: BASIC,
            installed: &["claude", "oc", "zeta", "zurich"],
            ops: TYPING,
        },
        Case {
            label: "basic, one installed, typing",
            conf: BASIC,
            installed: &["pi"],
            ops: TYPING,
        },
        Case {
            label: "basic, last installed only",
            conf: BASIC,
            installed: &["zeta"],
            ops: WALK,
        },
        Case {
            label: "malformed, some installed",
            conf: MALFORMED,
            installed: &["sp", "z2", "zz", "b"],
            ops: WALK,
        },
        Case {
            label: "malformed, none installed, typing",
            conf: MALFORMED,
            installed: &[],
            ops: TYPING,
        },
        Case {
            label: "malformed, some installed, typing",
            conf: MALFORMED,
            installed: &["sp", "z2", "zz", "b"],
            ops: TYPING,
        },
        Case {
            label: "twelve, all installed",
            conf: ten,
            installed: all_ten,
            ops: WALK,
        },
        Case {
            label: "twelve, all installed, typing",
            conf: ten,
            installed: all_ten,
            ops: &[
                "/", "+a", "+g", "+e", "+n", "+t", "+ ", "+1", "j", "j", "k", "-", "-", "-", "+0",
                "+9", "+x", "j", "s", "t", "t",
            ],
        },
        Case {
            label: "twelve, some installed",
            conf: ten,
            installed: &["bin2", "bin5", "bin12", "bin7"],
            ops: WALK,
        },
        Case {
            label: "twelve, the odd ones installed",
            conf: ten,
            installed: &["bin1", "bin3", "bin5", "bin7", "bin9", "bin11"],
            ops: TYPING,
        },
        Case {
            label: "sort, some installed",
            conf: COLLATION,
            installed: &["eclair", "un", "s2", "zed", "sp", "ab3"],
            ops: &["j", "j", "t", "j", "/", "+e", "j", "+c", "s"],
        },
        Case {
            label: "one agent, not installed",
            conf: "Solo|solo|u\n",
            installed: &[],
            ops: &["j", "k", "t", "t", "/", "+s", "j", "+z", "-", "-", "-", "s"],
        },
        Case {
            label: "one agent, installed",
            conf: "Solo|solo|u\n",
            installed: &["solo"],
            ops: &["j", "k", "t", "t", "/", "+s", "j", "+z", "-", "-", "-", "s"],
        },
        Case {
            label: "only comments and one bad line",
            conf: "# x\n\nbad\nOk|ok|u",
            installed: &["ok"],
            ops: &["j", "t", "/", "+o", "s"],
        },
    ]
}

/// A temp folder with the files of `installed` as executable stubs.
fn make_path_dir(label: &str, installed: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "picker-model-shell-{}-{}",
        std::process::id(),
        label.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    for name in installed {
        let file = dir.join(name);
        fs::write(&file, "#!/bin/sh\n").expect("stub");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    dir
}

/// The shell's state as one line. Fields are separated by tabs.
const PRINT_STATE: &str = r#"print_state() {
  local v out=() i
  for v in $view; do
    if (( v > 0 )); then out+=("A$(( v - 1 ))"); elif (( v == -1 )); then out+=(I); else out+=(M); fi
  done
  local sel=-
  (( selected > 0 )) && sel=$(( selected - 1 ))
  local sc=()
  for i in {1..$agent_count}; do sc+=("${agent_shortcuts[i]:--}"); done
  print -r -- "${(j: :)out}"$'\t'"$sel"$'\t'$installed_count$'\t'$missing_count$'\t'$installed_match_count$'\t'$missing_match_count$'\t'$show_missing$'\t'$filtering$'\t'"$filter_query"$'\t'"${(j:,:)sc}"
}
"#;

fn run_shell(root: &str, dir: &Path, conf_file: &Path, ops: Ops) -> Vec<String> {
    let mut script = String::new();
    // The shell gets a PATH of stubs only, so cut the functions out in Rust.
    let source = fs::read_to_string(format!("{root}/bin/agent-picker")).expect("agent-picker");
    for f in FUNCTIONS {
        let start = format!("\n{f}() {{\n");
        let from = source.find(&start).expect("function") + 1;
        let len = source[from..].find("\n}\n").expect("end") + 3;
        script.push_str(&source[from..from + len]);
        script.push('\n');
    }
    script.push_str(PRINT_STATE);
    script.push_str(&format!(
        "agents_file={}
agent_names=() agent_urls=() agent_descriptions=() agent_hints=() agent_bins=() agent_candidates=() agent_shortcuts=()
typeset -A agent_for_shortcut
installed_count=0 missing_count=0 show_missing=0 filtering=0 filter_query=\"\" selected=0 view=() message=\"\"
installed_match_count=0 missing_match_count=0
load_agents
agent_count=${{#agent_names}}
print -r -- \"M\"$'\\t'\"$message\"
for i in {{1..$agent_count}}; do
  print -r -- \"D\"$'\\t'\"$agent_names[i]\"$'\\t'\"${{(j:,:)${{(s:,:)agent_candidates[i]}}}}\"$'\\t'\"$agent_urls[i]\"$'\\t'\"$agent_descriptions[i]\"$'\\t'\"$agent_hints[i]\"$'\\t'\"$agent_bins[i]\"
done
count_groups
build_view
select_first_listed
print_state
for op in {}; do
  case $op in
    j) move_selection 1 ;;
    k) move_selection -1 ;;
    t) toggle_missing ;;
    /) filtering=1 ;;
    -) delete_filter_character ;;
    s) stop_filter ;;
    +*) append_to_filter \"${{op#+}}\" ;;
  esac
  print_state
done
",
        q(&conf_file.display().to_string()),
        ops.iter().map(|o| q(o)).collect::<Vec<_>>().join(" "),
    ));
    let out = Command::new("/bin/zsh")
        .args(["-c", &script])
        .env_clear()
        .env("PATH", dir)
        .env("LC_ALL", "en_US.UTF-8")
        .output()
        .expect("zsh runs");
    assert!(
        out.status.success(),
        "zsh failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .lines()
        .map(str::to_string)
        .collect()
}

fn state_line(p: &Picker) -> String {
    let view: Vec<String> = p
        .view
        .iter()
        .map(|r| match r {
            Row::Agent(i) => format!("A{i}"),
            Row::Installed => "I".to_string(),
            Row::Missing => "M".to_string(),
        })
        .collect();
    let sel = p.selected.map_or("-".to_string(), |i| i.to_string());
    let sc: Vec<String> = p
        .agents
        .iter()
        .map(|a| a.shortcut.map_or("-".to_string(), |n| n.to_string()))
        .collect();
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        view.join(" "),
        sel,
        p.installed_count,
        p.missing_count,
        p.installed_match_count,
        p.missing_match_count,
        u8::from(p.show_missing),
        u8::from(p.filtering),
        p.filter,
        sc.join(",")
    )
}

fn apply(p: &mut Picker, op: &str) {
    match op {
        "j" => p.move_selection(1),
        "k" => p.move_selection(-1),
        "t" => p.toggle_missing(),
        "/" => p.start_filter(),
        "-" => p.delete_filter_character(),
        "s" => p.stop_filter(),
        _ => {
            let c = op.strip_prefix('+').and_then(|s| s.chars().next());
            p.append_to_filter(c.expect("a character"));
        }
    }
}

#[test]
fn picker_model_matches_the_shell_launcher() {
    compare(|c| !c.label.starts_with("sort"));
}

#[test]
fn picker_sort_matches_the_shell_launcher() {
    compare(|c| c.label.starts_with("sort"));
}

fn compare(keep: impl Fn(&Case) -> bool) {
    let Some(root) = shell_root() else { return };
    let root = root.display().to_string();
    let mut compared = 0;
    for case in cases().into_iter().filter(|c| keep(c)) {
        let dir = make_path_dir(case.label, case.installed);
        let conf_file = dir.join("agents.conf.txt");
        fs::write(&conf_file, case.conf).expect("conf");
        let lines = run_shell(&root, &dir, &conf_file, case.ops);

        let env = Env::from_pairs([("PATH", dir.as_os_str())]);
        let config = parse(case.conf);

        // The shell's first line is the skipped message, then one line per agent.
        let message = lines[0].strip_prefix("M\t").expect("message line");
        let skipped: usize = message
            .strip_prefix("Skipped ")
            .and_then(|m| m.split(' ').next())
            .map_or(0, |n| n.parse().expect("number"));
        assert_eq!(config.skipped, skipped, "{}: skipped", case.label);
        let agent_lines: Vec<&String> = lines.iter().filter(|l| l.starts_with("D\t")).collect();
        assert!(!agent_lines.is_empty(), "{}: oracle has agents", case.label);
        assert_eq!(config.agents.len(), agent_lines.len(), "{}", case.label);
        for (def, line) in config.agents.iter().zip(&agent_lines) {
            let bin = installed_binary(&env, &def.candidates).unwrap_or_default();
            let want = format!(
                "D\t{}\t{}\t{}\t{}\t{}\t{}",
                def.name,
                def.candidates.join(","),
                def.url,
                def.description,
                def.hint,
                bin
            );
            assert_eq!(&want, *line, "{}: agent", case.label);
        }

        let states = &lines[1 + agent_lines.len()..];
        assert_eq!(states.len(), case.ops.len() + 1, "{}: states", case.label);
        assert!(
            states[0].split('\t').count() == 10 && !states[0].starts_with('\t'),
            "{}: oracle state {:?}",
            case.label,
            states[0]
        );

        let mut picker = Picker::new(config.agents, |d| installed_binary(&env, &d.candidates));
        assert_eq!(state_line(&picker), states[0], "{}: start", case.label);
        compared += 1;
        for (n, op) in case.ops.iter().enumerate() {
            apply(&mut picker, op);
            assert_eq!(
                state_line(&picker),
                states[n + 1],
                "{}: after step {n} ({:?})",
                case.label,
                &case.ops[..=n]
            );
            compared += 1;
        }
        let _ = fs::remove_dir_all(&dir);
    }
    assert!(compared > 5, "compared {compared} states");
}
