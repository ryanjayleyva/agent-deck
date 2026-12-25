//! Line-by-line reading and small text helpers shared by the session readers.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

/// Lines of a file, converted lossily. A file that can't be read has no lines.
pub(crate) fn lines(path: &Path) -> impl Iterator<Item = String> {
    let mut reader = File::open(path).ok().map(BufReader::new);
    std::iter::from_fn(move || {
        let mut buf = Vec::new();
        match reader.as_mut()?.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                if buf.last() == Some(&b'\n') {
                    buf.pop();
                }
                Some(String::from_utf8_lossy(&buf).into_owned())
            }
        }
    })
}

/// A line parsed as JSON. A damaged line is skipped, not fatal.
pub(crate) fn parse(line: &str) -> Option<Value> {
    serde_json::from_str(line).ok()
}

/// Whether the raw line holds `"key": "value"`, with or without the space, like
/// `grep -E '"key": ?"value"'`.
pub(crate) fn has_pair(line: &str, key: &str, value: &str) -> bool {
    line.contains(&format!("\"{key}\":\"{value}\""))
        || line.contains(&format!("\"{key}\": \"{value}\""))
}

/// The first `"key": "value"` in a raw line, with no unescaping, like
/// `grep -o -E '"key": ?"[^"]*"'`.
pub(crate) fn quoted_value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":");
    line.match_indices(&needle).find_map(|(at, _)| {
        let rest = &line[at + needle.len()..];
        let rest = rest.strip_prefix(' ').unwrap_or(rest).strip_prefix('"')?;
        rest.find('"').map(|end| &rest[..end])
    })
}

/// Every run of whitespace becomes one space, so a message fits on one line.
pub(crate) fn flat(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_pair_accepts_one_optional_space() {
        assert!(has_pair(r#"{"type":"ai-title"}"#, "type", "ai-title"));
        assert!(has_pair(r#"{"type": "ai-title"}"#, "type", "ai-title"));
        assert!(!has_pair(r#"{"type":  "ai-title"}"#, "type", "ai-title"));
    }

    #[test]
    fn quoted_value_stops_at_the_next_quote() {
        assert_eq!(quoted_value(r#"{"cwd":"/a b"}"#, "cwd"), Some("/a b"));
        assert_eq!(quoted_value(r#"{"cwd": "/a\"b"}"#, "cwd"), Some("/a\\"));
        assert_eq!(
            quoted_value(r#"{"cwd":1,"x":{"cwd":"/z"}}"#, "cwd"),
            Some("/z")
        );
        assert_eq!(quoted_value("{}", "cwd"), None);
    }

    #[test]
    fn flat_collapses_whitespace_without_trimming() {
        assert_eq!(flat(" a \n\t b  "), " a b ");
    }
}
