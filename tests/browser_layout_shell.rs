//! Compares `browser::plan_layout` with the shell browser's `measure_terminal` and
//! `plan_layout`. Skipped unless `AGENT_DECK_SHELL_DIR` points at the shell checkout.

use std::path::{Path, PathBuf};
use std::process::Command;

use agent_deck::browser::plan_layout;

const VIEW_LENS: [usize; 5] = [0, 1, 2, 5, 40];

fn rows() -> Vec<usize> {
    let mut v: Vec<usize> = (1..=60).collect();
    v.extend([100, 1000, 100_000]);
    v
}

fn columns() -> Vec<usize> {
    let mut v: Vec<usize> = (1..=14).collect();
    v.extend([20, 36, 45, 46, 80, 120, 1000, 100_000]);
    v
}

/// Run the shell's own functions for every case with `len` view rows and return one
/// line per case: "rows columns previewing box subtitle preview hidden visible".
fn shell(root: &Path, len: usize) -> Vec<String> {
    let script = format!(
        r#"
for name in reserved_lines min_list_rows subtitle_min_rows tiny_rows min_box_inner preview_min_rows preview_border_rows; do
  eval "$(grep "^$name=" {root}/bin/session-browser | head -1)"
done
for fn in measure_terminal plan_layout; do
  eval "$(awk -v n="$fn" '$0 == n"() {{" {{p=1}} p {{print}} p && $0 == "}}" {{exit}}' {root}/bin/session-browser)"
done
stty() {{ print -r -- "$SIZE"; }}
terminal_rows=0 terminal_columns=0 box_inner=0 show_subtitle=1 preview_rows=0 preview_hidden=0 visible_rows=0
view=(); for ((i = 0; i < {len}; i++)); do view+=($((i + 1))); done
for r in {rows}; do for c in {cols}; do for previewing in 0 1; do
  SIZE="$r $c"
  measure_terminal; plan_layout
  print -r -- "$r $c $previewing $box_inner $show_subtitle $preview_rows $preview_hidden $visible_rows"
done; done; done
"#,
        root = root.display(),
        rows = rows()
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" "),
        cols = columns()
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" "),
    );
    let out = Command::new("zsh")
        .args(["-c", &script])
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
fn layout_matches_the_shell() {
    let Some(root) = std::env::var_os("AGENT_DECK_SHELL_DIR").map(PathBuf::from) else {
        return;
    };
    let mut compared = 0;
    let mut subtitle_off = 0;
    let mut hidden = 0;
    let mut previews = 0;
    for len in VIEW_LENS {
        let lines = shell(&root, len);
        assert_eq!(
            lines.len(),
            rows().len() * columns().len() * 2,
            "oracle output for len {len}"
        );
        let mut it = lines.iter();
        for r in rows() {
            for c in columns() {
                for previewing in [false, true] {
                    let want = it.next().expect("line");
                    let l = plan_layout(r, c, len, previewing);
                    let got = format!(
                        "{r} {c} {} {} {} {} {} {}",
                        previewing as u8,
                        l.box_inner,
                        l.show_subtitle as u8,
                        l.preview_rows,
                        l.preview_hidden as u8,
                        l.visible_rows
                    );
                    assert_eq!(
                        &got, want,
                        "rows {r} columns {c} view {len} previewing {previewing}"
                    );
                    compared += 1;
                    subtitle_off += usize::from(!l.show_subtitle);
                    hidden += usize::from(l.preview_hidden);
                    previews += usize::from(l.preview_rows > 0);
                }
            }
        }
    }
    assert!(compared > 10_000);
    assert!(subtitle_off > 0 && hidden > 0 && previews > 0);
}
