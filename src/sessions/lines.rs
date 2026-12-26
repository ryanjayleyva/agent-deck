//! Line-by-line reading and small text helpers shared by the session readers.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use serde_json::Value;

/// The longest line that is read. A longer one comes back empty, so one huge line in a
/// transcript cannot use up the memory.
const MAX_LINE_BYTES: u64 = 1 << 20;

/// Lines of a file, converted lossily. A file that can't be read has no lines.
pub(crate) fn lines(path: &Path) -> impl Iterator<Item = String> {
    let mut reader = File::open(path).ok().map(BufReader::new);
    std::iter::from_fn(move || {
        let reader = reader.as_mut()?;
        let mut buf = Vec::new();
        match reader
            .by_ref()
            .take(MAX_LINE_BYTES + 1)
            .read_until(b'\n', &mut buf)
        {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                if buf.last() == Some(&b'\n') {
                    buf.pop();
                } else if buf.len() as u64 > MAX_LINE_BYTES {
                    // Too long: drop the rest of the line, keep its place in the file.
                    reader.skip_until(b'\n').ok()?;
                    return Some(String::new());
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
    fn a_line_over_the_limit_comes_back_empty_and_the_next_line_is_intact() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("t.jsonl");
        let mut data = b"first\n".to_vec();
        data.extend(std::iter::repeat_n(b'x', MAX_LINE_BYTES as usize + 10));
        data.extend(b"\nlast\n");
        std::fs::write(&file, data).unwrap();
        let got: Vec<String> = lines(&file).collect();
        assert_eq!(got, ["first", "", "last"]);
        // A line of exactly the limit is kept.
        let mut data = vec![b'y'; MAX_LINE_BYTES as usize];
        data.push(b'\n');
        std::fs::write(&file, data).unwrap();
        assert_eq!(lines(&file).next().unwrap().len(), MAX_LINE_BYTES as usize);
    }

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
