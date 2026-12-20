#!/usr/bin/env bash
# Checks bin/opencode-export and "handoff --agent opencode" against a fixture
# database shaped like OpenCode's, because the real one is the user's own.
# Skipped, not failed, when sqlite3 or jq is missing.

set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
export_script="$root/bin/opencode-export"
failures=0

if ! command -v sqlite3 >/dev/null 2>&1 || ! command -v jq >/dev/null 2>&1; then
  echo "skip: sqlite3 and jq are needed"
  exit 0
fi

check() {
  local name=$1 want=$2 got=$3
  if [[ $got == "$want" ]]; then
    echo "ok   $name"
  else
    echo "FAIL $name: wanted '$want', got '$got'"
    failures=$((failures + 1))
  fi
}

work=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$work"' EXIT
export OPENCODE_DB="$work/opencode.db"
export XDG_CACHE_HOME="$work/cache"

sqlite3 "$OPENCODE_DB" <<'SQL'
create table session_v2 (id text primary key, parent_id text, directory text,
  title text, time_updated integer);
create table session_message (id text primary key, session_id text, type text,
  seq integer, data text);
create table session_part (message_id text, session_id text, ordinal integer,
  type text, data text);
insert into session_v2 values
  ('ses_old', null, '/work/it''s', 'Old', 1000),
  ('ses_new', null, '/work/it''s', 'New', 2000),
  ('ses_sub', 'ses_new', '/work/it''s', 'Subagent', 3000);
insert into session_message values
  ('m1', 'ses_new', 'user', 1, '{"text":"fix the bug"}'),
  ('m2', 'ses_new', 'assistant', 2, '{"content":[]}'),
  ('m3', 'ses_new', 'idle', 3, '{}'),
  ('m4', 'ses_new', 'assistant', 4, '{"content":[]}');
insert into session_part values
  ('m2', 'ses_new', 2, 'text', '{"text":"world"}'),
  ('m2', 'ses_new', 0, 'reasoning', '{"text":"thinking"}'),
  ('m2', 'ses_new', 1, 'text', '{"text":"hello "}'),
  ('m4', 'ses_new', 0, 'reasoning', '{"text":"only thinking"}');
SQL

path=$("$export_script" ses_new)
check "prints the cache path" "$work/cache/rex-agent-launcher/opencode/ses_new.jsonl" "$path"
check "session line" \
  '{"type":"session","id":"ses_new","directory":"/work/it'"'"'s","title":"New"}' \
  "$(sed -n 1p "$path")"
check "user message" '{"type":"message","role":"user","text":"fix the bug"}' "$(sed -n 2p "$path")"
check "parts joined in order, reasoning skipped" \
  '{"type":"message","role":"assistant","text":"hello world"}' "$(sed -n 3p "$path")"
check "messages without text are skipped" "3" "$(wc -l <"$path" | tr -d ' ')"

# stat differs between macOS and Linux, so read the mode from ls.
check "file mode" "-rw-------" "$(ls -l "$path" | cut -c1-10)"
check "folder mode" "drwx------" "$(ls -ld "$(dirname "$path")" | cut -c1-10)"

by_directory=$("$export_script" --directory "/work/it's")
check "--directory picks the newest top-level session" \
  "$work/cache/rex-agent-launcher/opencode/ses_new.jsonl" "$by_directory"

"$export_script" "x'; drop table session_v2" 2>/dev/null
check "bad id is refused" "1" "$?"
"$export_script" ses_missing 2>/dev/null
check "unknown session fails" "1" "$?"
"$export_script" --directory /nowhere 2>/dev/null
check "unknown directory fails" "1" "$?"
OPENCODE_DB="$work/missing.db" "$export_script" ses_new 2>/dev/null
check "missing database fails" "1" "$?"

prompt=$("$root/bin/handoff" --agent opencode ses_new 2>/dev/null)
check "handoff points at the exported file" \
  "Read $work/cache/rex-agent-launcher/opencode/ses_new.jsonl for context on the previous task." \
  "$prompt"

if ((failures)); then
  echo "$failures check(s) failed"
  exit 1
fi
echo "all checks passed"
