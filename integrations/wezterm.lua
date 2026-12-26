-- agent-deck for WezTerm: key bindings that open the agent picker and the
-- session browser, with the same prefix and chords as the Rex setup in integrations/rex.lua.
--
-- Put this repo where WezTerm's package.path looks, then in ~/.wezterm.lua:
--
--   ln -s /path/to/agent-deck ~/.config/wezterm/agent-deck
--
--   local wezterm = require("wezterm")
--   local config = wezterm.config_builder()
--   require("agent-deck.integrations.wezterm").apply_to_config(config)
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
--                 Homebrew's bin folder, else ~/.cargo/bin/agent-deck, else
--                 agent-deck next to these files (a release tarball), else
--                 target/release/agent-deck in the repo root (cargo build --release)
--   agents        path to your own agents file (see agents.conf).
--                 Default: none, so agent-deck reads ~/.config/agent-deck/agents.conf,
--                 else its built-in list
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

-- The shared launcher script (integrations/launcher.lua), found by name from this module's.
local module_name, module_path = ...
local launcher = require((module_name:gsub("[^.]+$", "launcher")))

-- WezTerm's Lua has no debug library, so the repo folder comes from the path
-- `require` passes to the chunk, else from searching package.path.
local function root()
	local path = module_path or package.searchpath(module_name, package.path)
	local dir = path and path:match("^(.*)/integrations/wezterm%.lua$")
	-- A guess such as "." would run files from whatever folder a pane is opened in.
	return dir or error("agent-deck: cannot find the repo folder from " .. tostring(path), 0)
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

-- A command for SpawnCommand: the launcher script, then agent-deck's arguments.
local function command(dir, bin, ...)
	return { args = launcher.command(bin, dir, ...) }
end

function M.apply_to_config(config, opts)
	opts = opts or {}
	local dir = root()
	local bin = opts.bin or ""
	local agents = opts.agents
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

	local picker = agents and command(dir, bin, "pick", "--config", agents) or command(dir, bin, "pick")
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
