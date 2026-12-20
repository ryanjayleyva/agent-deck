#!/usr/bin/env bash
# Checks bin/session-browser against throwaway session folders: one section per
# agent, alphabetical, with the project for the current directory first. Needs
# zsh. Skipped when it is not installed.

set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
browser="$root/bin/session-browser"
failures=0

if ! command -v zsh >/dev/null 2>&1; then
  echo "skip: zsh is not installed"
  exit 0
fi

home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
here="$home/work/app"
claude_here="$home/.claude/projects/${here//[^a-zA-Z0-9]/-}"
mkdir -p "$here" "$home/.claude/projects/-other" "$home/.pi/agent/sessions/--other--" \
  "$claude_here"

echo '{"type":"ai-title","aiTitle":"Claude other title"}' >"$home/.claude/projects/-other/c1.jsonl"
echo '{"type":"ai-title","aiTitle":"Claude here title"}' >"$claude_here/c2.jsonl"
printf '%s\n' '{"type":"session","cwd":"/x"}' \
  '{"type":"session_info","name":"Pi named session"}' >"$home/.pi/agent/sessions/--other--/20260101T000000_p1.jsonl"

# OpenCode keeps sessions in SQLite. Without sqlite3 its section is left out.
opencode_db="$home/opencode.db"
if command -v sqlite3 >/dev/null 2>&1; then
  sqlite3 "$opencode_db" "create table session_v2 (id text, parent_id text, directory text,
    title text, time_updated integer);
    insert into session_v2 values ('ses_1', null, '/x/oc', 'OpenCode titled session', 1700000000000);
    insert into session_v2 values ('ses_2', 'ses_1', '/x/oc', 'OpenCode subagent session', 1700000001000);"
fi

# Run the browser, quit at once, and strip the colors and cursor codes.
run() {
  (cd "$here" && printf 'q' | env -i HOME="$home" PATH="$PATH" OPENCODE_DB="$opencode_db" \
    zsh "$browser" 2>&1) |
    LC_ALL=C sed $'s/\033\\[[0-9;?]*[A-Za-z]//g'
}

check() {
  local name=$1 want=$2 got=$3
  if [[ $got == *"$want"* ]]; then echo "ok   $name"; else
    echo "FAIL $name: wanted '$want' in:"; echo "$got"; failures=$((failures + 1))
  fi
}

all=$(run)
check "both sections" "Claude Sessions" "$all"
check "pi section" "Pi Sessions" "$all"
check "pi title" "Pi named session" "$all"
check "title heading" "▌Sessions" "$all"
# Claude's section comes first, and in it the current directory's project does.
order=$(echo "$all" | grep -o -E "Claude here title|Claude other title|Pi Sessions" | tr '\n' '|')
check "order" "Claude here title|Claude other title|Pi Sessions|" "$order"

if command -v sqlite3 >/dev/null 2>&1 && command -v jq >/dev/null 2>&1; then
  check "opencode section" "OpenCode Sessions" "$all"
  check "opencode title" "OpenCode titled session" "$all"
  if [[ $all == *"subagent session"* ]]; then
    echo "FAIL opencode lists a subagent session"; failures=$((failures + 1))
  else echo "ok   opencode skips subagents"; fi
  order=$(echo "$all" | grep -o -E "Claude Sessions|OpenCode Sessions|Pi Sessions" | tr '\n' '|')
  check "section order" "Claude Sessions|OpenCode Sessions|Pi Sessions|" "$order"
else
  echo "skip: opencode (sqlite3 or jq is not installed)"
fi

((failures == 0)) && echo "all passed"
exit $((failures > 0))
