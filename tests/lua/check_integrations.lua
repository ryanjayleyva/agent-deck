-- Loads integrations/rex.lua and integrations/wezterm.lua against small stand-ins for what
-- Rex and WezTerm give a config, and checks the bindings they register.
--
--   luajit tests/lua/check_integrations.lua
--
-- This proves the modules parse, load the way each terminal loads them and register the
-- chords in docs/integration/. It does NOT prove they work inside the real terminals: the
-- stand-ins only record what is called. Rex's `rex` global and WezTerm's `wezterm` module
-- are the two things replaced; everything else is the repo's own code.

local root = (arg and arg[0] or ""):match("^(.*)/tests/lua/[^/]+$") or "."
package.path = root .. "/?.lua;" .. package.path

local failures = 0
local function check(ok, message)
	if not ok then
		failures = failures + 1
		io.stderr:write("FAIL: " .. message .. "\n")
	end
end

local function contains(list, value)
	for _, item in ipairs(list) do
		if item == value then
			return true
		end
	end
	return false
end

-- Rex: `rex.action` and `rex.bind` record what the module registers; the session and layout
-- calls return their argument so a test can read what an action would ask Rex to do.
local function load_rex(opts)
	local actions, binds = {}, {}
	rex = {
		action = function(spec)
			actions[spec.name] = spec
		end,
		bind = function(key, name)
			binds[key] = name
		end,
		layout = {
			block = function(spec)
				return spec
			end,
		},
		session = {
			new_layer = function(spec)
				return spec
			end,
			new_split = function(spec)
				return spec
			end,
			-- One window whose tiled layer is a split, with the focused block "b1" in it.
			view = function()
				return {
					windows = {
						{
							layers = {
								{
									kind = "tiled",
									blocks = { { block_id = "b1" } },
									layout = { split = { split_id = "root-split" } },
								},
							},
						},
					},
				}
			end,
		},
		block = {
			call = function(_, what)
				if what == "pwd" then
					return { pwd = "/work" }
				end
				return {}
			end,
		},
	}
	package.loaded["integrations.rex"] = nil
	package.loaded["integrations.launcher"] = nil
	require("integrations.rex").setup(opts)
	return actions, binds
end

local function has_arg(command, value)
	return contains(command, value)
end

do
	local actions, binds = load_rex()
	check(binds["ctrl+a>shift+3"] == "launch_agent", "rex: popup chord is ctrl+a>shift+3")
	check(binds["ctrl+a>shift+2"] == "launch_agent_pane", "rex: picker chord is ctrl+a>shift+2")
	check(binds["ctrl+a>shift+1"] == "browse_sessions", "rex: sessions chord is ctrl+a>shift+1")
	check(binds["ctrl+a>x"] == "pane.close", "rex: close chord is ctrl+a>x")
	check(
		actions.launch_agent and actions.launch_agent_pane and actions.browse_sessions,
		"rex: the three actions are registered"
	)

	local ctx = { block_id = "b1" }
	local popup = actions.launch_agent.run(ctx)
	check(popup.focus == true and popup.layout ~= nil, "rex: the popup is a focused layer")
	check(has_arg(popup.layout.options.command, "pick"), "rex: the popup runs agent-deck pick")
	check(popup.layout.options.cwd == "/work", "rex: the popup opens in the focused directory")

	local pane = actions.launch_agent_pane.run(ctx)
	check(pane.anchor_id == "root-split", "rex: the picker anchors to the window's root split")
	check(pane.side == "after" and pane.direction == "horizontal", "rex: the picker opens on the right")
	check(math.abs(pane.ratio - 0.65) < 1e-9, "rex: the picker leaves 65% to what is open")
	check(not has_arg(pane.layout.options.command, "--config"), "rex: without an agents option the binary uses its built-in list")

	local sessions = actions.browse_sessions.run(ctx)
	check(sessions.side == "before", "rex: the session browser opens on the left")
	check(math.abs(sessions.ratio - 0.35) < 1e-9, "rex: the session browser gets the other 35%")
	check(has_arg(sessions.layout.options.command, "sessions"), "rex: the browser runs agent-deck sessions")
end

do
	local _, binds = load_rex({ popup_key = false, close_key = "ctrl+q", pane_key = "ctrl+p" })
	check(binds["ctrl+a>shift+3"] == nil, "rex: popup_key = false skips that binding")
	check(binds["ctrl+q"] == "pane.close" and binds["ctrl+p"] == "launch_agent_pane", "rex: keys can be changed")
	check(binds["ctrl+a>shift+1"] == "browse_sessions", "rex: unset keys keep their defaults")
	local own = load_rex({ agents = "/my/agents.conf" })
	local own_pane = own.launch_agent_pane.run({ block_id = "b1" })
	check(has_arg(own_pane.layout.options.command, "/my/agents.conf"), "rex: the agents option is passed to the picker")
	local stale_ok, stale = pcall(load_rex, { key = "ctrl+k" })
	check(not stale_ok and tostring(stale):find("popup_key", 1, true), "rex: the removed key option is an error that names popup_key")
end

-- WezTerm: `wezterm.action` makes a table per action, `config_builder` an empty config. The
-- module is loaded without the `debug` library, as WezTerm's Lua has none.
local function load_wezterm(config, opts)
	package.preload["wezterm"] = function()
		local action = setmetatable({}, {
			__index = function(_, name)
				return function(args)
					return { action = name, args = args }
				end
			end,
		})
		return {
			action = action,
			config_builder = function()
				return {}
			end,
		}
	end
	package.loaded["wezterm"] = nil
	package.loaded["integrations.wezterm"] = nil
	package.loaded["integrations.launcher"] = nil
	local saved_debug = debug
	debug = nil
	local ok, module = pcall(require, "integrations.wezterm")
	debug = saved_debug
	check(ok, "wezterm: the module loads without the debug library: " .. tostring(module))
	if ok then
		module.apply_to_config(config, opts)
	end
	return config
end

local function find(config, key, mods)
	for _, entry in ipairs(config.keys or {}) do
		if entry.key == key and entry.mods == mods then
			return entry.action
		end
	end
end

do
	local config = load_wezterm({})
	check(
		config.leader and config.leader.key == "a" and config.leader.mods == "CTRL",
		"wezterm: the leader is ctrl+a"
	)
	local leader_bindings = 0
	for _, entry in ipairs(config.keys or {}) do
		if entry.mods:match("^LEADER") then
			leader_bindings = leader_bindings + 1
		end
	end
	check(leader_bindings == 7, "wezterm: 7 leader bindings, got " .. leader_bindings)

	for _, mods in ipairs({ "LEADER", "LEADER|SHIFT" }) do
		local browser = find(config, "!", mods)
		check(browser and browser.action == "SplitPane", "wezterm: ! splits for the browser (" .. mods .. ")")
		if browser then
			check(
				browser.args.direction == "Left" and browser.args.top_level == true,
				"wezterm: the browser opens at the far left (" .. mods .. ")"
			)
			check(has_arg(browser.args.command.args, "sessions"), "wezterm: ! runs agent-deck sessions")
			check(browser.args.size.Percent == 35, "wezterm: the browser gets 35%")
		end
		local picker = find(config, "@", mods)
		check(
			picker and picker.args.direction == "Right" and picker.args.top_level == true,
			"wezterm: @ opens the picker at the far right (" .. mods .. ")"
		)
		check(find(config, "#", mods).action == "SpawnCommandInNewTab", "wezterm: # opens a tab (" .. mods .. ")")
	end
	local close = find(config, "x", "LEADER")
	check(close and close.action == "CloseCurrentPane", "wezterm: x closes the pane")
	check(find(config, "x", "LEADER|SHIFT") == nil, "wezterm: x is not bound a second time")
end

do
	local config = load_wezterm(
		{ leader = { key = "b", mods = "CTRL" }, keys = { { key = "q", mods = "CTRL", action = "mine" } } },
		{ popup_key = false, close_key = false }
	)
	check(config.leader.key == "b", "wezterm: an existing leader is kept")
	check(#config.keys == 1 + 4, "wezterm: existing keys are kept and false skips a binding, got " .. #config.keys)
	check(find(config, "#", "LEADER") == nil and find(config, "x", "LEADER") == nil, "wezterm: skipped keys stay unbound")
end

do
	local plain = find(load_wezterm({}), "#", "LEADER").args.args
	check(not has_arg(plain, "--config"), "wezterm: without an agents option the binary uses its built-in list")
	local own = find(load_wezterm({}, { agents = "/my/agents.conf" }), "#", "LEADER").args.args
	check(has_arg(own, "--config") and has_arg(own, "/my/agents.conf"), "wezterm: the agents option is passed to the picker")
end

-- Neither module may guess the repo folder: "." would run files from whatever folder a pane
-- is opened in. Loaded from a path that is not .../integrations/<name>.lua, both refuse.
do
	local function source(name)
		local file = assert(io.open(root .. "/integrations/" .. name .. ".lua"))
		local text = file:read("*a")
		file:close()
		return text
	end

	rex = { action = function() end, bind = function() end }
	local ok, err = pcall(function()
		local chunk = assert(loadstring(source("rex"), "@/elsewhere/rex.lua"))
		chunk("integrations.rex").setup()
	end)
	check(not ok and tostring(err):find("cannot find the repo folder", 1, true), "rex: refuses an unknown folder")

	package.loaded["wezterm"] = nil
	package.preload["wezterm"] = function()
		return { action = {}, config_builder = function() return {} end }
	end
	ok, err = pcall(function()
		local chunk = assert(loadstring(source("wezterm"), "@/elsewhere/wezterm.lua"))
		chunk("integrations.wezterm", "/elsewhere/wezterm.lua").apply_to_config({})
	end)
	check(not ok and tostring(err):find("cannot find the repo folder", 1, true), "wezterm: refuses an unknown folder")
end

if failures > 0 then
	io.stderr:write(failures .. " check(s) failed\n")
	os.exit(1)
end
print("lua integrations ok")
