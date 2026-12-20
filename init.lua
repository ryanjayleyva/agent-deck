-- rex-agent-launcher: a picker for terminal coding agents, opened either as a
-- popup or as a pane on the right of the focused pane.
--
--   require("rex-agent-launcher").setup()
--   require("rex-agent-launcher").setup({ popup_key = "ctrl+a>shift+y", pane_key = "ctrl+a>shift+u" })
--
-- A third chord opens a browser of your Claude Code or Pi sessions in a pane on
-- the left: space previews one and enter copies a prompt that points an agent at it.
--
-- Options (all optional):
--   popup_key chord that opens the picker in a popup, or false to skip binding.
--             Default "ctrl+a>shift+y". The old name, key, works until
--             February 2027 and is removed in March 2027.
--   pane_key  chord that opens the picker in a pane on the right, or false to
--             skip binding. Default "ctrl+a>shift+u"
--   sessions_key
--             chord that opens the session browser in a pane on the left, or
--             false to skip binding. Default "ctrl+a>shift+["
--   close_key chord that closes the focused pane, so you can always leave the
--             picker or the session browser, or false to skip binding (do this
--             if you already bind pane.close). Default "ctrl+a>x"
--   agents    path to your own agents file (see agents.conf).
--             Default: agents.conf shipped with this repo
--   bounds    popup size as { x, y, width, height } fractions.
--             Default { 0.1, 0.1, 0.8, 0.8 }
--   ratio     share of the width the existing pane keeps when the picker or the
--             session browser opens beside it, between 0 and 1. Default 0.65

local M = {}

-- The picker is a zsh script. zsh ships with macOS but not with most Linux
-- distributions, so say so in the popup instead of letting it close silently.
local launcher = [[
if ! command -v zsh >/dev/null 2>&1; then
  printf 'rex-agent-launcher needs zsh.\n'
  printf 'Install it (apt install zsh, dnf install zsh, pacman -S zsh), then try again.\n'
  printf 'Press enter to close.\n'
  read -r _
  exit 1
fi

# A login shell does not read ~/.zshrc or ~/.bashrc, which is where many
# installers put their PATH line, so agents would all show as not installed. Ask
# the user's own interactive shell for its PATH (see lib/login-path.sh). $1 is
# the script to run, in bin/, so the helper is found from it. A missing or empty
# answer leaves PATH as it is.
rc_path=$(sh "${1%/*}/../lib/login-path.sh" 2>/dev/null)
if [ -n "$rc_path" ]; then
  PATH=$rc_path
  export PATH
fi
unset rc_path
exec zsh -l "$@"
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

function M.setup(opts)
	opts = opts or {}
	local dir = root()
	local picker = dir .. "/bin/agent-picker"
	local session_browser = dir .. "/bin/session-browser"
	local agents = opts.agents or (dir .. "/agents.conf")
	local bounds = opts.bounds or { 0.1, 0.1, 0.8, 0.8 }
	local ratio = opts.ratio or 0.65
	local popup_key = opts.popup_key
	if popup_key == nil then
		popup_key = opts.key -- deprecated, remove in March 2027
	end
	if popup_key == nil then
		popup_key = "ctrl+a>shift+y"
	end
	local pane_key = opts.pane_key
	if pane_key == nil then
		pane_key = "ctrl+a>shift+u"
	end
	local close_key = opts.close_key
	if close_key == nil then
		close_key = "ctrl+a>x"
	end
	local sessions_key = opts.sessions_key
	if sessions_key == nil then
		sessions_key = "ctrl+a>shift+["
	end

	-- A terminal block that runs one of the scripts in bin/ in the focused
	-- pane's directory, with the arguments after it.
	local function script_layout(ctx, script, ...)
		return rex.layout.block({
			flavor = "com.superlogical.terminal.shell",
			options = {
				cwd = focused_cwd(ctx.block_id),
				command = { "sh", "-c", launcher, "sh", script, ... },
			},
		})
	end

	-- The picker block is the same in both views. Only where it opens differs.
	local function picker_layout(ctx)
		return script_layout(ctx, picker, agents)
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
				anchor_id = ctx.block_id,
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
				anchor_id = ctx.block_id,
				direction = "horizontal",
				-- The new pane is the part before the existing one, and the ratio is
				-- what that part gets, so this leaves it the same share as the
				-- picker has on the right.
				side = "before",
				ratio = 1 - ratio,
				focus = true,
				layout = script_layout(ctx, session_browser),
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
