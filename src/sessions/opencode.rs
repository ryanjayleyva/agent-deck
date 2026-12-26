//! Reading OpenCode sessions from its SQLite database.

use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::Session;
use super::lines::flat;
use crate::env::Env;
use crate::handoff::AgentKind;
use crate::opencode::{database_path, is_session_id, query};

/// Rows for `sql`. No sqlite3, no database or a failed query gives none.
fn rows(env: &Env, sql: &str) -> Vec<Value> {
    if env.find_executable("sqlite3").is_none() || !database_path(env).is_some_and(|p| p.is_file())
    {
        return Vec::new();
    }
    query(env, sql).unwrap_or_default()
}

/// A text column of the first row, empty when there is none.
fn first_text(env: &Env, id: &str, column: &str) -> String {
    if !is_session_id(id) {
        return String::new();
    }
    let sql = format!("select {column} from session_v2 where id = '{id}'");
    rows(env, &sql)
        .first()
        .and_then(|r| r.get(column))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// The top-level sessions, newest first. Subagent sessions are left out, and so
/// is an id that could not be read back.
pub(crate) fn list(env: &Env) -> Vec<Session> {
    let sql = "select id, directory, time_updated / 1000 as seconds \
        from session_v2 where parent_id is null order by time_updated desc";
    rows(env, sql)
        .iter()
        .filter_map(|row| {
            let id = row.get("id")?.as_str().filter(|id| is_session_id(id))?;
            let seconds = row.get("seconds").and_then(Value::as_u64).unwrap_or(0);
            Some(Session {
                agent: AgentKind::OpenCode,
                project: row
                    .get("directory")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                path: Default::default(),
                id: id.to_string(),
                modified: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
            })
        })
        .collect()
}

/// The session's title. Empty when it has none.
pub fn title(env: &Env, id: &str) -> String {
    first_text(env, id, "title")
}

/// The directory the session ran in. Empty when unknown.
pub fn project_directory(env: &Env, id: &str) -> String {
    first_text(env, id, "directory")
}

/// The last `count` messages as `you: ...` and `ai: ...` lines. What you typed
/// is the message's text, and what OpenCode answered is its text parts in order.
pub fn latest_messages(env: &Env, id: &str, count: usize) -> Vec<String> {
    if !is_session_id(id) {
        return Vec::new();
    }
    let sql = format!(
        "select m.type as role,
        case m.type
          when 'user' then json_extract(m.data, '$.text')
          else (select group_concat(json_extract(data, '$.text'), ' ')
            from (select data from session_part
              where message_id = m.id and type = 'text' order by ordinal))
        end as text
        from session_message m
        where m.session_id = '{id}' and m.type in ('user', 'assistant')
        order by m.seq desc limit {count}"
    );
    let mut found: Vec<String> = rows(env, &sql)
        .iter()
        .filter_map(|row| {
            let text = row.get("text")?.as_str().filter(|t| !t.trim().is_empty())?;
            let who = if row.get("role")?.as_str()? == "user" {
                "you"
            } else {
                "ai"
            };
            Some(format!("{who}: {}", flat(text)))
        })
        .collect();
    found.reverse();
    found
}
