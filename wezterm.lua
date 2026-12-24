-- agent-deck for WezTerm: key bindings that open the agent picker and the
-- session browser, with the same prefix and chords as the Rex setup in init.lua.
--
-- Put this repo where WezTerm's package.path looks, then in ~/.wezterm.lua:
--
--   ln -s /path/to/agent-deck ~/.config/wezterm/agent-deck
--
--   local wezterm = require("wezterm")
--   local config = wezterm.config_builder()
--   require("agent-deck.wezterm").apply_to_config(config)
--   return config
--
-- Needs the agent-deck binary (see docs/integration/wezterm.md). Chords, with
-- the default leader ctrl+a (the same prefix as Rex):
--
--   leader > !   session browser in a pane at the far left of the window
--   leader > @   agent picker in a pane at the far right of the window
--   leader > #   agent picker in a new tab (WezTerm has no popup)
--   leader > x   close the focused pane
--
-- ! @ # are shift+1, shift+2 and shift+3 on a US keyboard. On another layout
-- set the keys you press for them.
--
-- Options (all optional), passed as the second argument:
--   bin           path to the agent-deck binary. Default: agent-deck on PATH, else
--                 ~/.cargo/bin/agent-deck (cargo install --path .), else
--                 target/release/agent-deck next to this file (cargo build --release)
--   agents        path to your own agents file (see agents.conf).
--                 Default: agents.conf next to this file
--   leader        { key, mods, timeout_milliseconds } set only when your config
--                 has no leader yet. Default { key = "a", mods = "CTRL", timeout_milliseconds = 1000 }
--   sessions_key  key pressed after the leader for the session browser, or false
--                 to skip binding. Default "!"
--   pane_key      key for the picker in a pane on the right, or false. Default "@"
--   popup_key     key for the picker in a new tab, or false. Default "#"
--   close_key     key that closes the focused pane, or false (do this if you
--                 already bind CloseCurrentPane). Default "x"
--   ratio         share of the window width that everything already open keeps
--                 when the picker or the browser opens beside it, between 0 and 1.
--                 Default 0.65

local wezterm = require("wezterm")
local act = wezterm.action

local M = {}

-- Starts the agent-deck binary. $1 is the bin option (may be empty), $2 the
-- directory of this file, the rest are the arguments for agent-deck. Without a
-- bin it looks on PATH, then in ~/.cargo/bin (a Finder-launched WezTerm has a
-- sparse PATH), then in target/release next to this file. The binary resolves
-- the login PATH itself. A missing binary is said in the pane instead of closing
-- it silently.
local launcher = [[
bin=$1
dir=$2
shift 2
if [ -z "$bin" ]; then
  for c in "$(command -v agent-deck)" "${CARGO_HOME:-$HOME/.cargo}/bin/agent-deck" "$dir/target/release/agent-deck"; do
    if [ -f "$c" ] && [ -x "$c" ]; then bin=$c; break; fi
  done
fi
if [ ! -f "$bin" ] || [ ! -x "$bin" ]; then
  printf 'The agent-deck binary was not found%s.\n' "${bin:+ (not executable: $bin)}"
  printf 'Install it with: cargo install --path "%s"\n' "$dir"
  printf 'or build it with: cargo build --release (in "%s")\n' "$dir"
  printf 'Press enter to close.\n'
  read -r _
  exit 1
fi
exec "$bin" "$@"
]]

-- WezTerm's Lua has no debug library, so the folder of this file comes from the
-- path `require` passes to the chunk, else from searching package.path.
local module_name, module_path = ...
local function root()
	local path = module_path or package.searchpath(module_name or "agent-deck.wezterm", package.path)
	return (path and path:match("^(.*)/wezterm%.lua$")) or "."
end

-- The key, or nil when the option is false. A shifted symbol such as ! may reach
-- WezTerm with or without SHIFT in the modifiers, and the docs do not say which,
-- so symbols are bound both ways.
local function bind(keys, key, action)
	if not key then
		return
	end
	table.insert(keys, { key = key, mods = "LEADER", action = action })
	if not key:match("^%w$") then
		table.insert(keys, { key = key, mods = "LEADER|SHIFT", action = action })
	end
end

-- A command for SpawnCommand: the wrapper above, then agent-deck's arguments.
local function command(dir, bin, ...)
	return { args = { "sh", "-c", launcher, "sh", bin, dir, ... } }
end

function M.apply_to_config(config, opts)
	opts = opts or {}
	local dir = root()
	local bin = opts.bin or ""
	local agents = opts.agents or (dir .. "/agents.conf")
	local ratio = opts.ratio or 0.65
	-- WezTerm sizes the NEW pane, Rex sizes the part before it.
	local side_size = { Percent = math.floor((1 - ratio) * 100 + 0.5) }

	local function option(name, default)
		if opts[name] == nil then
			return default
		end
		return opts[name]
	end

	if config.leader == nil then
		config.leader = opts.leader or { key = "a", mods = "CTRL", timeout_milliseconds = 1000 }
	end

	local picker = command(dir, bin, "pick", "--config", agents)
	local browser = command(dir, bin, "sessions")

	config.keys = config.keys or {}
	-- top_level splits the whole tab, so the pane opens at the window's far edge
	-- whichever pane has focus and the editor stays in the middle.
	bind(
		config.keys,
		option("sessions_key", "!"),
		act.SplitPane({ direction = "Left", size = side_size, top_level = true, command = browser })
	)
	bind(
		config.keys,
		option("pane_key", "@"),
		act.SplitPane({ direction = "Right", size = side_size, top_level = true, command = picker })
	)
	bind(config.keys, option("popup_key", "#"), act.SpawnCommandInNewTab(picker))
	bind(config.keys, option("close_key", "x"), act.CloseCurrentPane({ confirm = false }))
end

return M
