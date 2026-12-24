-- rex-agent-launcher: a picker for terminal coding agents, opened either as a
-- popup or as a pane on the right of the focused pane.
--
--   require("rex-agent-launcher").setup()
--   require("rex-agent-launcher").setup({ popup_key = "ctrl+a>shift+3", pane_key = "ctrl+a>shift+2" })
--
-- Needs the agent-deck binary (see docs/integration/rex.md). A third chord opens
-- a browser of your Claude Code or Pi sessions in a pane on the left: space
-- previews one and enter copies a prompt that points an agent at it.
--
-- Options (all optional):
--   popup_key chord that opens the picker in a popup, or false to skip binding.
--             Default "ctrl+a>shift+3". The old name, key, works until
--             February 2027 and is removed in March 2027.
--   pane_key  chord that opens the picker in a pane at the far right of the
--             window, whichever pane has focus, or false to skip binding.
--             Default "ctrl+a>shift+2"
--   sessions_key
--             chord that opens the session browser in a pane at the far left of
--             the window, whichever pane has focus, or false to skip binding.
--             Default "ctrl+a>shift+1"
--   close_key chord that closes the focused pane, so you can always leave the
--             picker or the session browser, or false to skip binding (do this
--             if you already bind pane.close). Default "ctrl+a>x"
--   agents    path to your own agents file (see agents.conf).
--             Default: agents.conf shipped with this repo
--   bounds    popup size as { x, y, width, height } fractions.
--             Default { 0.1, 0.1, 0.8, 0.8 }
--   bin       path to the agent-deck binary. Default: agent-deck on PATH, else
--             ~/.cargo/bin/agent-deck (cargo install --path .), else
--             target/release/agent-deck next to this file (cargo build --release)
--   ratio     share of the window width that everything already open keeps when
--             the picker or the session browser opens beside it, between 0 and 1.
--             Default 0.65

local M = {}

-- Starts the agent-deck binary. $1 is the bin option (may be empty), $2 the
-- directory of this file, the rest are the arguments for agent-deck. Without a
-- bin it looks on PATH, then in ~/.cargo/bin (a GUI-launched Rex may lack it),
-- then in target/release next to this file. The binary resolves the login PATH
-- itself. A missing binary is said in the popup instead of closing it silently.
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
  printf 'rex-agent-launcher needs the agent-deck binary%s.\n' "${bin:+ (not executable: $bin)}"
  printf 'Install it with: cargo install --path "%s"\n' "$dir"
  printf 'or build it with: cargo build --release (in "%s")\n' "$dir"
  printf 'Press enter to close.\n'
  read -r _
  exit 1
fi
exec "$bin" "$@"
]]

local function root()
	local source = debug.getinfo(1, "S").source:gsub("^@", "")
	return source:match("^(.*)/init%.lua$") or "."
end

-- Where the focused terminal is. Rex's `pwd` only knows a directory the shell
-- has announced (OSC 7), so it is empty for shells without that integration.
-- Fall back to asking the OS where the foreground program, then the shell,
-- actually is. Returns nil when nothing is known.
local function focused_cwd(block_id)
	local args = { block_id = block_id }

	local ok, pwd = pcall(rex.block.call, "com.superlogical.terminal", "pwd", args)
	if ok and pwd and pwd.pwd then
		return pwd.pwd
	end

	local ok_process, info = pcall(rex.block.call, "com.superlogical.terminal", "process", args)
	if ok_process and info then
		if info.foreground and info.foreground.cwd then
			return info.foreground.cwd
		end
		local shell = info.ancestors and info.ancestors[1]
		if shell and shell.cwd then
			return shell.cwd
		end
	end

	return nil
end

-- The block or split that holds the whole tiled layout of the window the block
-- is in, so a new pane can open at the window's far left or far right whichever
-- pane has focus. Returns nil when it can't be found; callers then use the block.
local function window_root(block_id)
	local view = rex.session.view({})
	if not view then
		return nil
	end
	for _, window in ipairs(view.windows or {}) do
		local found, tiled = false, nil
		for _, layer in ipairs(window.layers or {}) do
			for _, block in ipairs(layer.blocks or {}) do
				if block.block_id == block_id then
					found = true
				end
			end
			if layer.kind == "tiled" then
				tiled = layer
			end
		end
		if found and tiled and tiled.layout then
			local root = tiled.layout
			return (root.split and root.split.split_id) or root.block_id
		end
	end
	return nil
end

function M.setup(opts)
	opts = opts or {}
	local dir = root()
	local agents = opts.agents or (dir .. "/agents.conf")
	local bin = opts.bin or ""
	local bounds = opts.bounds or { 0.1, 0.1, 0.8, 0.8 }
	local ratio = opts.ratio or 0.65
	local popup_key = opts.popup_key
	if popup_key == nil then
		popup_key = opts.key -- deprecated, remove in March 2027
	end
	if popup_key == nil then
		popup_key = "ctrl+a>shift+3"
	end
	local pane_key = opts.pane_key
	if pane_key == nil then
		pane_key = "ctrl+a>shift+2"
	end
	local close_key = opts.close_key
	if close_key == nil then
		close_key = "ctrl+a>x"
	end
	local sessions_key = opts.sessions_key
	if sessions_key == nil then
		sessions_key = "ctrl+a>shift+1"
	end

	-- A terminal block that runs agent-deck with the given arguments in the
	-- focused pane's directory.
	local function script_layout(ctx, ...)
		return rex.layout.block({
			flavor = "com.superlogical.terminal.shell",
			options = {
				cwd = focused_cwd(ctx.block_id),
				command = { "sh", "-c", launcher, "sh", bin, dir, ... },
			},
		})
	end

	-- The picker block is the same in both views. Only where it opens differs.
	local function picker_layout(ctx)
		return script_layout(ctx, "pick", "--config", agents)
	end

	rex.action({
		name = "launch_agent",
		title = "Launch Agent",
		category = "Agents",

		run = function(ctx)
			return rex.session.new_layer({
				bounds = bounds,
				focus = true,
				layout = picker_layout(ctx),
			})
		end,
	})

	rex.action({
		name = "launch_agent_pane",
		title = "Launch Agent in Pane",
		category = "Agents",

		run = function(ctx)
			return rex.session.new_split({
				anchor_id = window_root(ctx.block_id) or ctx.block_id,
				direction = "horizontal",
				side = "after",
				ratio = ratio,
				focus = true,
				layout = picker_layout(ctx),
			})
		end,
	})

	rex.action({
		name = "browse_sessions",
		title = "Browse Sessions",
		category = "Agents",

		run = function(ctx)
			return rex.session.new_split({
				anchor_id = window_root(ctx.block_id) or ctx.block_id,
				direction = "horizontal",
				-- The new pane is the part before the existing one, and the ratio is
				-- what that part gets, so this leaves it the same share as the
				-- picker has on the right.
				side = "before",
				ratio = 1 - ratio,
				focus = true,
				layout = script_layout(ctx, "sessions"),
			})
		end,
	})

	if popup_key then
		rex.bind(popup_key, "launch_agent")
	end
	if pane_key then
		rex.bind(pane_key, "launch_agent_pane")
	end
	if sessions_key then
		rex.bind(sessions_key, "browse_sessions")
	end
	if close_key then
		rex.bind(close_key, "pane.close")
	end
end

return M
