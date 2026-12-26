//! The box around the lists.

use super::style::Style;
use crate::text::display_width;

/// One horizontal rule of the box, without a newline. `left` and `right` are the
/// corners, `title` is drawn bold at the left and `note` dim at the right.
/// `box_inner` is the width between the corners.
///
/// A title that does not fit loses its start, as in the session browser.
pub fn box_rule(
    style: &Style,
    box_inner: usize,
    left: char,
    right: char,
    title: &str,
    note: &str,
) -> String {
    rule(style, box_inner, left, right, title, note, Cut::Start)
}

/// Like [`box_rule`], but a title that does not fit loses its end, as in the picker.
pub(crate) fn box_rule_keep_start(
    style: &Style,
    box_inner: usize,
    left: char,
    right: char,
    title: &str,
    note: &str,
) -> String {
    rule(style, box_inner, left, right, title, note, Cut::End)
}

/// Which part of a title that is too long is dropped.
enum Cut {
    Start,
    End,
}

fn rule(
    style: &Style,
    box_inner: usize,
    left: char,
    right: char,
    title: &str,
    note: &str,
    cut: Cut,
) -> String {
    let Style {
        bold, dim, reset, ..
    } = style;
    let border = dim;
    // Signed like the shell: a narrow box makes the limits negative.
    let inner = box_inner as i64;
    let width = |t: &str| display_width(t) as i64;
    let mut used = 0;
    let mut line = format!("{border}{left}{reset}");

    let mut title = title;
    let shortened;
    if width(title) > inner - 4 {
        match cut {
            Cut::Start => {
                while width(title) > inner - 5 {
                    let n = title.chars().next().map_or(0, char::len_utf8);
                    if n == 0 {
                        break;
                    }
                    title = title.get(n..).unwrap_or("");
                }
                shortened = format!("…{title}");
            }
            Cut::End => {
                // zsh `title[1,n]` counts characters, and a negative n counts from the end.
                let chars = title.chars().count() as i64;
                let keep = match inner - 5 {
                    n if n < 0 => (chars + n + 1).max(0),
                    n => n.min(chars),
                };
                let kept: String = title.chars().take(keep as usize).collect();
                shortened = format!("{kept}…");
            }
        }
        title = &shortened;
    }
    if !title.is_empty() {
        line += &format!("{border}─ {reset}{bold}{title}{reset}{border} {reset}");
        used += 3 + width(title);
    }
    // The shell counts the note in characters, not columns.
    let note_len = note.chars().count() as i64;
    let note = if !note.is_empty() && used + 3 + note_len > inner {
        ""
    } else {
        note
    };
    if !note.is_empty() {
        used += 3 + note_len;
    }
    let fill = (inner - used).max(0) as usize;
    line += &format!("{border}{}{reset}", "─".repeat(fill));
    if !note.is_empty() {
        line += &format!("{border} {reset}{dim}{note}{reset}{border} ─{reset}");
    }
    line += &format!("{border}{right}{reset}");
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(rule: &str) -> String {
        let mut out = String::new();
        let mut esc = false;
        for c in rule.chars() {
            match (esc, c) {
                (_, '\x1b') => esc = true,
                (true, 'm') => esc = false,
                (false, c) => out.push(c),
                _ => {}
            }
        }
        out
    }

    #[test]
    fn exact_bytes() {
        let s = Style::new(false);
        assert_eq!(
            box_rule(&s, 6, '╭', '╮', "ab", ""),
            "\x1b[2m╭\x1b[0m\x1b[2m─ \x1b[0m\x1b[1mab\x1b[0m\x1b[2m \x1b[0m\x1b[2m─\x1b[0m\x1b[2m╮\x1b[0m"
        );
    }

    #[test]
    fn no_title() {
        let s = Style::new(true);
        assert_eq!(plain(&box_rule(&s, 10, '├', '┤', "", "")), "├──────────┤");
        assert_eq!(
            plain(&box_rule(&s, 10, '╭', '╮', "", "more")),
            "╭─── more ─╮"
        );
    }

    #[test]
    fn long_title_loses_its_start() {
        let s = Style::new(true);
        // limit box_inner - 5 = 5 columns: "…" plus the last 4 characters.
        assert_eq!(
            plain(&box_rule(&s, 9, '╭', '╮', "abcdefghij", "")),
            "╭─ …ghij ─╮"
        );
    }

    #[test]
    fn note_dropped_when_it_does_not_fit() {
        let s = Style::new(true);
        assert_eq!(
            plain(&box_rule(&s, 12, '╭', '╮', "abc", "more")),
            "╭─ abc ──────╮"
        );
        assert_eq!(
            plain(&box_rule(&s, 14, '╭', '╮', "abc", "more")),
            "╭─ abc ─ more ─╮"
        );
    }

    #[test]
    fn narrow_boxes() {
        let s = Style::new(true);
        assert_eq!(plain(&box_rule(&s, 10, '╭', '╮', "ab", "")), "╭─ ab ─────╮");
        assert_eq!(plain(&box_rule(&s, 1, '╭', '╮', "ab", "n")), "╭─ … ╮");
        assert_eq!(plain(&box_rule(&s, 0, '╰', '╯', "", "")), "╰─ … ╯");
    }
}
