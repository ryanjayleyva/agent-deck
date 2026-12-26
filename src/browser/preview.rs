//! The preview of a session's latest messages.

use crate::text::{display_width, scrub_control_chars};
use crate::tui::style::Style;

/// How many of a session's latest messages the preview reads.
pub(crate) const PREVIEW_MESSAGES: usize = 8;

/// The lines of the preview, once plain and once with colors. The padding needs
/// the width of the text without the colors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewLines {
    pub(crate) plain: Vec<String>,
    pub(crate) colored: Vec<String>,
}

/// Exactly `rows` lines for the messages (`you: ...` and `ai: ...`, as the readers
/// give them) in a box `box_inner` columns wide: each message at most two lines,
/// the last lines kept, and empty lines on top when there are fewer. No messages
/// gives a note saying so.
pub(crate) fn build_preview(
    style: &Style,
    box_inner: usize,
    messages: &[String],
    rows: usize,
) -> PreviewLines {
    let mut lines = PreviewLines {
        plain: Vec::new(),
        colored: Vec::new(),
    };
    if messages.is_empty() {
        lines.plain.push(NO_MESSAGES.to_string());
        lines
            .colored
            .push(format!("{}{NO_MESSAGES}{}", style.dim, style.reset));
    }
    for message in messages {
        match message.strip_prefix("you: ") {
            Some(text) => add_message(&mut lines, style, box_inner, ("you ", style.accent), text),
            None => {
                let text = message.strip_prefix("ai: ").unwrap_or(message);
                add_message(&mut lines, style, box_inner, ("ai  ", style.dim), text);
            }
        }
    }
    keep_last_rows(&mut lines, rows);
    lines
}

const NO_MESSAGES: &str = "No messages in this session.";
/// Width of the `you ` or `ai  ` that starts a message.
const LABEL_WIDTH: usize = 4;

/// Add a message as at most two lines: the label, then the text broken to fit the
/// box, with an `…` at the end of a message that goes on.
fn add_message(
    lines: &mut PreviewLines,
    style: &Style,
    box_inner: usize,
    (label, label_color): (&str, &str),
    text: &str,
) {
    let text_width = box_inner.saturating_sub(2 + LABEL_WIDTH).max(4);
    let text = scrub_control_chars(text);
    let mut rest: Vec<char> = text.trim_start_matches(' ').chars().collect();
    let mut label = label;

    for line_number in 0..2 {
        if rest.is_empty() {
            break;
        }
        let mut len = rest.len().min(text_width);
        // Break at the last space, unless the word is longer than the line.
        if rest.len() > text_width
            && let Some(space) = rest
                .get(..len)
                .and_then(|c| c.iter().rposition(|&c| c == ' '))
        {
            len = space;
        }
        // A wide character takes two columns, so fit the line by width.
        while len > 1 && width(rest.get(..len)) > text_width {
            len -= 1;
        }
        let mut chunk: String = rest.get(..len).unwrap_or_default().iter().collect();
        rest.drain(..len);
        let skip = rest.iter().take_while(|&&c| c == ' ').count();
        rest.drain(..skip);
        if line_number == 1 && !rest.is_empty() {
            chunk.pop();
            chunk.push('…');
        }

        lines.plain.push(format!("{label}{chunk}"));
        if line_number == 0 {
            lines
                .colored
                .push(format!("{label_color}{label}{}{chunk}", style.reset));
        } else {
            lines.colored.push(format!("{label}{chunk}"));
        }
        label = "    ";
    }
}

fn width(chars: Option<&[char]>) -> usize {
    display_width(&chars.unwrap_or_default().iter().collect::<String>())
}

/// Keep the last `rows` lines; with fewer, add empty ones on top so the messages
/// sit at the bottom, next to the footer.
fn keep_last_rows(lines: &mut PreviewLines, rows: usize) {
    for list in [&mut lines.plain, &mut lines.colored] {
        let missing = rows.saturating_sub(list.len());
        list.splice(0..0, std::iter::repeat_n(String::new(), missing));
        let extra = list.len().saturating_sub(rows);
        list.drain(..extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(box_inner: usize, messages: &[&str], rows: usize) -> Vec<String> {
        let messages: Vec<String> = messages.iter().map(|m| m.to_string()).collect();
        build_preview(&Style::new(true), box_inner, &messages, rows).plain
    }

    #[test]
    fn short_message() {
        assert_eq!(plain(30, &["you: hello"], 3), ["", "", "you hello"]);
    }

    #[test]
    fn wraps_once_at_the_last_space() {
        // text width 14
        assert_eq!(
            plain(20, &["ai: aaaa bbbb cccc dddd"], 2),
            ["ai  aaaa bbbb", "    cccc dddd"]
        );
    }

    #[test]
    fn cut_with_ellipsis() {
        assert_eq!(
            plain(20, &["ai: aaaa bbbb cccc dddd eeee ffff"], 2),
            ["ai  aaaa bbbb", "    cccc ddd…"]
        );
    }

    #[test]
    fn word_longer_than_the_line() {
        assert_eq!(
            plain(14, &["you: abcdefghijklmnop"], 2),
            ["you abcdefgh", "    ijklmnop"]
        );
    }

    #[test]
    fn wide_characters() {
        // text width 4: two wide characters fill a line
        assert_eq!(plain(10, &["ai: 日本語日本語"], 2), ["ai  日本", "    語…"]);
    }

    #[test]
    fn control_characters_become_spaces() {
        assert_eq!(plain(30, &["ai: a\x1b[31mb"], 1), ["ai  a [31mb"]);
    }

    #[test]
    fn no_messages() {
        let lines = build_preview(&Style::new(true), 30, &[], 3);
        assert_eq!(lines.plain, ["", "", "No messages in this session."]);
        assert_eq!(
            lines.colored[2],
            "\x1b[2mNo messages in this session.\x1b[0m"
        );
    }

    #[test]
    fn more_lines_than_rows_keeps_the_last() {
        let messages = ["you: one", "ai: two", "you: three"];
        assert_eq!(plain(30, &messages, 1), ["you three"]);
        assert_eq!(plain(30, &messages, 3), ["you one", "ai  two", "you three"]);
    }

    #[test]
    fn colors_the_first_line_label() {
        let lines = build_preview(&Style::new(true), 30, &["you: hi".to_string()], 1);
        assert_eq!(lines.colored, ["\x1b[34myou \x1b[0mhi"]);
        let lines = build_preview(&Style::new(true), 30, &["ai: hi".to_string()], 1);
        assert_eq!(lines.colored, ["\x1b[2mai  \x1b[0mhi"]);
    }
}
