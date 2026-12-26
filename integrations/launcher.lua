-- The command both terminal integrations (rex.lua and wezterm.lua) run in a new
-- pane: a small sh script that finds the agent-deck binary and starts it. Kept
-- in one place so the two terminals behave the same, and so tests/launcher_script.rs
-- can run exactly this text.

local M = {}

-- $1 is the bin option (may be empty), $2 the root folder of this repo, the rest
-- are the arguments for agent-deck. Without a bin it looks on PATH, then in the
-- Homebrew and cargo bin folders (a GUI-launched terminal may lack them on PATH),
-- then next to these files (a release tarball), then in target/release in the repo.
-- The binary resolves the login PATH itself. A missing binary is said in the pane
-- instead of closing it silently.
M.script = [[
bin=$1
dir=$2
shift 2
if [ -z "$bin" ]; then
  for c in "$(command -v agent-deck)" "${HOMEBREW_PREFIX:-/opt/homebrew}/bin/agent-deck" "${CARGO_HOME:-$HOME/.cargo}/bin/agent-deck" "$dir/agent-deck" "$dir/target/release/agent-deck"; do
    if [ -f "$c" ] && [ -x "$c" ]; then bin=$c; break; fi
  done
fi
if [ ! -f "$bin" ] || [ ! -x "$bin" ]; then
  printf 'The agent-deck binary was not found%s.\n' "${bin:+ (not executable: $bin)}"
  printf 'Install it with: brew install ryanjayleyva/tap/agent-deck\n'
  printf 'or get it from: https://github.com/ryanjayleyva/agent-deck/releases\n'
  printf 'Press enter to close.\n'
  read -r _
  exit 1
fi
exec "$bin" "$@"
]]

-- The argument list that runs the script: `bin` may be nil or empty, `dir` is the
-- repo root, the rest are the arguments for agent-deck.
function M.command(bin, dir, ...)
	return { "sh", "-c", M.script, "sh", bin or "", dir, ... }
end

return M
