//! Reading Claude Code transcripts.

use std::collections::VecDeque;
use std::path::Path;

use super::lines::{flat, has_pair, lines, parse, quoted_value};

/// The title Claude Code gave the session, else the first message you typed.
pub fn title(path: &Path) -> String {
    ai_title(path)
        .filter(|t| !t.is_empty())
        .or_else(|| first_prompt(path))
        .unwrap_or_default()
}

/// The last `ai-title` entry's title.
fn ai_title(path: &Path) -> Option<String> {
    let line = lines(path)
        .filter(|l| has_pair(l, "type", "ai-title"))
        .last()?;
    let value = parse(&line)?;
    Some(value.get("aiTitle")?.as_str()?.to_string())
}

/// First line of the first typed message among the first 20 candidates. A tool
/// result has a list for its content, so only string content counts.
fn first_prompt(path: &Path) -> Option<String> {
    lines(path)
        .filter(|l| has_pair(l, "kind", "human"))
        .take(20)
        .filter_map(|l| parse(&l))
        .find_map(|v| {
            let text = v.pointer("/message/content")?.as_str()?;
            Some(text.lines().next().unwrap_or("").to_string())
        })
}

/// The `cwd` of the first line that has one, with no unescaping.
pub fn project_directory(path: &Path) -> String {
    lines(path)
        .find_map(|l| quoted_value(&l, "cwd").map(str::to_string))
        .unwrap_or_default()
}

/// The last `count` messages as `you: ...` and `ai: ...` lines.
pub fn latest_messages(path: &Path, count: usize) -> Vec<String> {
    let mut last = VecDeque::new();
    for value in lines(path).filter_map(|l| parse(&l)) {
        let typed = value.get("type").and_then(|t| t.as_str());
        let mut out = Vec::new();
        if typed == Some("user")
            && value.pointer("/origin/kind").and_then(|k| k.as_str()) == Some("human")
        {
            if let Some(text) = value.pointer("/message/content").and_then(|c| c.as_str()) {
                out.push(format!("you: {}", flat(text)));
            }
        }
        if typed == Some("assistant") {
            let blocks = value.pointer("/message/content").and_then(|c| c.as_array());
            for block in blocks.into_iter().flatten() {
                if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                    if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                        out.push(format!("ai: {}", flat(text)));
                    }
                }
            }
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
