//! Reading Pi session files.

use std::collections::VecDeque;
use std::path::Path;

use serde_json::Value;

use super::lines::{flat, has_pair, lines, parse, quoted_value};

/// The name you gave the session, else the first message you typed.
pub(crate) fn title(path: &Path) -> String {
    session_name(path)
        .filter(|t| !t.is_empty())
        .or_else(|| first_prompt(path))
        .unwrap_or_default()
}

/// The last `session_info` entry's name.
fn session_name(path: &Path) -> Option<String> {
    let line = lines(path)
        .filter(|l| has_pair(l, "type", "session_info"))
        .last()?;
    Some(parse(&line)?.get("name")?.as_str()?.to_string())
}

/// The text of a message's content: a string, or the text blocks joined by a space.
fn content_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// First non-empty message you typed among the first 20 candidate lines.
fn first_prompt(path: &Path) -> Option<String> {
    lines(path)
        .filter(|l| has_pair(l, "role", "user"))
        .take(20)
        .filter_map(|l| parse(&l))
        .filter(|v| {
            v.get("type").and_then(Value::as_str) == Some("message")
                && v.pointer("/message/role").and_then(Value::as_str) == Some("user")
        })
        .map(|v| {
            flat(&content_text(
                v.pointer("/message/content").unwrap_or(&Value::Null),
            ))
        })
        .find(|t| !t.is_empty())
}

/// The `cwd` in the header, which is the first line.
pub(crate) fn project_directory(path: &Path) -> String {
    lines(path)
        .next()
        .and_then(|l| quoted_value(&l, "cwd").map(str::to_string))
        .unwrap_or_default()
}

/// The last `count` messages as `you: ...` and `ai: ...` lines.
pub(crate) fn latest_messages(path: &Path, count: usize) -> Vec<String> {
    let mut last = VecDeque::new();
    for value in lines(path).filter_map(|l| parse(&l)) {
        if value.get("type").and_then(Value::as_str) != Some("message") {
            continue;
        }
        let Some(message) = value.get("message") else {
            continue;
        };
        let content = message.get("content").unwrap_or(&Value::Null);
        let mut out = Vec::new();
        match message.get("role").and_then(Value::as_str) {
            Some("user") => {
                let text = content_text(content);
                if !text.is_empty() {
                    out.push(format!("you: {}", flat(&text)));
                }
            }
            Some("assistant") => {
                for block in content.as_array().into_iter().flatten() {
                    if block.get("type").and_then(Value::as_str) == Some("text")
                        && let Some(text) = block.get("text").and_then(Value::as_str)
                    {
                        out.push(format!("ai: {}", flat(text)));
                    }
                }
            }
            _ => {}
        }
        for line in out {
            last.push_back(line);
            if last.len() > count {
                last.pop_front();
            }
        }
    }
    last.into()
}
