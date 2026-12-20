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

# Run the browser, quit at once, and strip the colors and cursor codes.
run() {
  (cd "$here" && printf 'q' | env -i HOME="$home" PATH="$PATH" zsh "$browser" "$@" 2>&1) |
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

((failures == 0)) && echo "all passed"
exit $((failures > 0))
