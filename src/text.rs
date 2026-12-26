//! Text helpers: widths, shortening, ages.

use unicode_width::UnicodeWidthStr;

/// How many terminal columns `text` takes. A wide character, such as CJK or an
/// emoji, takes two, like zsh's `${(m)#text}`.
pub fn display_width(text: &str) -> usize {
    text.width()
}

/// `text` shortened to fit in `width` columns, ending in `…` when it was cut,
/// like the shell's `fit_width`.
pub fn fit_width(text: &str, width: usize) -> String {
    if display_width(text) <= width {
        return text.to_string();
    }
    // Drop one character at a time, like the shell; width 0 leaves just the `…`.
    let mut kept = text;
    while let Some((end, _)) = kept.char_indices().next_back() {
        if display_width(kept) < width {
            break;
        }
        kept = kept.get(..end).unwrap_or("");
    }
    format!("{kept}…")
}

/// How long ago `then` was at `now` (epoch seconds), in four characters or
/// fewer: `now`, `5m`, `3h`, `2d`, `6w` or `2y`. A time in the future is `now`.
pub fn format_age(now: u64, then: u64) -> String {
    let seconds = now.saturating_sub(then);
    match seconds {
        0..60 => "now".to_string(),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        86400..604800 => format!("{}d", seconds / 86400),
        604800..31536000 => format!("{}w", seconds / 604800),
        _ => format!("{}y", seconds / 31536000),
    }
}

/// `text` with every control character turned into a space, so data from a file
/// cannot send escapes to the terminal.
pub fn scrub_control_chars(text: &str) -> String {
    text.chars()
        .map(|c| if is_cntrl(c) { ' ' } else { c })
        .collect()
}

/// zsh's `[[:cntrl:]]` on macOS: C0, DEL, C1, and the format characters
/// (Cf) its `iswcntrl` also accepts.
fn is_cntrl(c: char) -> bool {
    matches!(u32::from(c),
        0..=0x1f | 0x7f..=0x9f | 0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f
        | 0x890..=0x891 | 0x8e2 | 0x180e | 0x200b..=0x200f | 0x202a..=0x202e
        | 0x2060..=0x2064 | 0x2066..=0x206f | 0xfff9..=0xfffb | 0x110bd | 0x110cd
        | 0x13430..=0x1343f | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a
        | 0xe0001 | 0xe0020..=0xe007f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_age_buckets() {
        let cases = [
            (0, "now"),
            (59, "now"),
            (60, "1m"),
            (3599, "59m"),
            (3600, "1h"),
            (86399, "23h"),
            (86400, "1d"),
            (604799, "6d"),
            (604800, "1w"),
            (31535999, "52w"),
            (31536000, "1y"),
        ];
        for (age, want) in cases {
            assert_eq!(
                format_age(1_000_000_000, 1_000_000_000 - age),
                want,
                "{age}"
            );
        }
        assert_eq!(format_age(100, 200), "now");
    }

    #[test]
    fn display_width_cases() {
        assert_eq!(display_width(""), 0);
        assert_eq!(display_width("abc"), 3);
        assert_eq!(display_width("中文"), 4);
        assert_eq!(display_width("😀"), 2);
        assert_eq!(display_width("e\u{301}"), 1);
    }

    #[test]
    fn fit_width_cases() {
        assert_eq!(fit_width("hello", 5), "hello");
        assert_eq!(fit_width("hello", 10), "hello");
        assert_eq!(fit_width("hello world", 8), "hello w…");
        assert_eq!(fit_width("中文字", 5), "中文…");
        assert_eq!(fit_width("中文字", 4), "中…");
        assert_eq!(fit_width("中文字", 6), "中文字");
        assert_eq!(fit_width("a😀b😀", 4), "a😀…");
        assert_eq!(fit_width("abe\u{301}fg", 4), "abe\u{301}…");
        assert_eq!(fit_width("abcd", 2), "a…");
        assert_eq!(fit_width("abc", 1), "…");
        assert_eq!(fit_width("abc", 0), "…");
        assert_eq!(fit_width("", 0), "");
        assert_eq!(fit_width("中", 1), "…");
    }

    #[test]
    fn scrub() {
        assert_eq!(
            scrub_control_chars("a\x1b[31mb\tc\nd\x7fe"),
            "a [31mb c d e"
        );
        assert_eq!(scrub_control_chars("x\u{85}y\u{9f}z"), "x y z");
        assert_eq!(scrub_control_chars("中 é\u{a0}"), "中 é\u{a0}");
    }
}
