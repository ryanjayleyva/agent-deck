# WezTerm integration

Four key bindings for `~/.wezterm.lua`, behind a leader key (`CTRL-a`, the same prefix as the Rex setup). Needs WezTerm 20220624-141144-bd1b7c5d or newer, the release that added `SplitPane` and made `exit_behavior` default to `"Close"`.

| Keys | What it does |
| --- | --- |
| `CTRL-a` then `y` | `agent-deck pick` in a new tab (the closest thing WezTerm has to the Rex popup) |
| `CTRL-a` then `u` | `agent-deck pick` in a split on the right, the old pane keeps 65% |
| `CTRL-a` then `[` | `agent-deck sessions` in a split on the left, the old pane keeps 65% |
| `CTRL-a` then `x` | close the current pane, no confirmation (always a way out; in the last pane of a tab it closes the tab, and in the last tab the window, and it ends any agent running there) |

## Snippet

Install the binary first (`cargo install --path .` puts it in `~/.cargo/bin`). If you already have a `config.leader`, `config.keys` or a `config` table, merge instead of pasting twice.

```lua
local wezterm = require 'wezterm'
local act = wezterm.action
local config = {}

-- Edit this if agent-deck lives somewhere else. An absolute path means WezTerm
-- does not need ~/.cargo/bin on its PATH (Finder-launched WezTerm has a sparse one).
local agent_deck = wezterm.home_dir .. '/.cargo/bin/agent-deck'

config.leader = { key = 'a', mods = 'CTRL', timeout_milliseconds = 1000 }

config.keys = {
  -- A new tab: the largest place WezTerm can give the picker.
  {
    key = 'y',
    mods = 'LEADER',
    action = act.SpawnCommandInNewTab { args = { agent_deck, 'pick' } },
  },
  -- Picker in a split on the right. size is the NEW pane, so 35 leaves 65.
  {
    key = 'u',
    mods = 'LEADER',
    action = act.SplitPane {
      direction = 'Right',
      size = { Percent = 35 },
      command = { args = { agent_deck, 'pick' } },
    },
  },
  -- Session browser in a split on the left.
  {
    key = '[',
    mods = 'LEADER',
    action = act.SplitPane {
      direction = 'Left',
      size = { Percent = 35 },
      command = { args = { agent_deck, 'sessions' } },
    },
  },
  -- Leave any of them.
  {
    key = 'x',
    mods = 'LEADER',
    action = act.CloseCurrentPane { confirm = false },
  },
}

return config
```

The picker runs `exec` on the agent you choose, so the pane (or tab) then becomes that agent. When the agent exits, the pane closes, because `exit_behavior` defaults to `"Close"`.

## Differences from the Rex setup

- WezTerm has no popup or floating pane (see below), so the Rex popup chord becomes a new tab.
- Plain `y`, `u`, `[` after the leader instead of Rex's `shift+3`, `shift+2`, `shift+1`: the docs do not say whether `key = 'y'` with `SHIFT` and `key = 'Y'` are the same press, so the snippet avoids it.
- No `--config` flag: the picker uses its default agents file. Add `'--config', '/path/agents.conf'` to the args to use your own.

## What was checked against the docs

Pages read on 2026-12-24 at https://wezterm.org (the pages show no date; versions are the "Since" notes on each page). The snippet was loaded with WezTerm 20240203-110809-5046fc22 (`wezterm --config-file <file> show-keys` lists the four bindings with the sizes and commands above); no window was opened and no key was pressed.

| Used | Page | Quoted from the page |
| --- | --- | --- |
| `config.leader = { key, mods, timeout_milliseconds }` | /config/keys.html (since 20201031-154415-9614e117) | `config.leader = { key = 'a', mods = 'CTRL', timeout_milliseconds = 1000 }`; "timeout_milliseconds defaults to 1000 and can be omitted" |
| `mods = 'LEADER'`, `\|` to combine | /config/keys.html | "Only bindings that list LEADER in their mods are recognized while it is active"; "You can combine modifiers using the \| symbol" |
| `SplitPane` `direction`, `size`, `command`, `top_level` | /config/lua/keyassignment/SplitPane.html (since 20220624-141144-bd1b7c5d) | direction "Up", "Down", "Left", "Right", required; size `{Percent=50}` default, controls "the size of the new pane"; command is "the SpawnCommand" |
| `SpawnCommandInNewTab` | /config/lua/keyassignment/SpawnCommandInNewTab.html | "Spawn a new tab into the current window. The argument is a SpawnCommand struct" |
| `SpawnCommand` `args` | /config/lua/SpawnCommand.html | "The argument array specifying the command and its arguments." |
| `SpawnCommand` `cwd` (not set by the snippet) | /config/lua/SpawnCommand.html | "If omitted, wezterm will infer a value based on the active pane at the time this action is triggered." |
| `SpawnCommand` `domain` (not set) | /config/lua/SpawnCommand.html | `'CurrentPaneDomain'` "is the default behavior if you omit the domain" |
| `CloseCurrentPane { confirm }` | /config/lua/keyassignment/CloseCurrentPane.html | "Closes the current pane. If that was the last pane in the tab, closes the tab."; confirm true shows an overlay |
| `exit_behavior` | /config/lua/config/exit_behavior.html | `"Close"`: "close the corresponding pane as soon as the program exits"; "The default is now "Close"" (older versions: `CloseOnCleanExit`) |
| `wezterm.home_dir`, absolute path, PATH | /faq.html | WezTerm "inherits the default and fairly sparse macOS PATH"; workarounds: absolute path (the page uses `wezterm.home_dir ..`), or `config.set_environment_variables` with `os.getenv 'PATH'` |

## Not verified

- Whether a `SplitPane` command starts in the focused pane's directory. The SplitPane page says nothing about cwd; the SpawnCommand page says an omitted `cwd` is inferred from the active pane, and `SplitPane.command` is a SpawnCommand, so it should. Check step 4 below. WezTerm also needs to know the pane's directory (the docs say `get_current_working_dir()` returns `nil` when unknown), so a shell without OSC 7 may land in the home directory.
- Whether `[` works as `key` (the keys page only says a single unicode character is accepted). If nothing happens, set `debug_key_events = true` and read the log.
- That `size = { Percent = 35 }` really gives the old pane 65% (follows from "size of the new pane", not tested).
- Key presses and window behavior: the config loads in WezTerm and lists the bindings, but no window was opened here.

## No popup in WezTerm

The docs read have no floating or popup pane: the only layout actions are tabs, windows and splits, and the FAQ never mentions one. A web search found only forum posts saying the feature is missing (not an official statement). The options found are: a new tab (used, full size, one key to leave), `SpawnCommandInNewWindow` (a real window, but it can land anywhere on screen), or a split followed by `TogglePaneZoomState` ("A Zoomed pane takes up all available space in the tab"; the page does not say if zoom is kept when a command exits, so it is not used).

## Troubleshooting

- Leader then key does nothing: the leader lasts 1 second, and any other key press ends it and is not sent to the terminal. Press `CTRL-a`, then the key.
- Pane opens and closes at once: `agent-deck` was not found. Run `ls ~/.cargo/bin/agent-deck`, then fix `agent_deck`. To see the error, temporarily set `config.exit_behavior = 'Hold'`.
- `CTRL-a` no longer reaches your shell or tmux: the leader swallows it. Add `{ key = 'a', mods = 'LEADER|CTRL', action = act.SendKey { key = 'a', mods = 'CTRL' } }` (from the keys page) to send a literal `CTRL-a` with two presses.
- Agents are not found by the picker: the program sets its own login PATH, so this is not a WezTerm setting; see the README.

## How to check it by hand

1. Put the snippet in `~/.wezterm.lua`, run `ls ~/.cargo/bin/agent-deck` in a shell to confirm the binary exists, and reload the config (`CTRL-SHIFT-R`) or restart WezTerm. You should see no error overlay.
2. Press `CTRL-a`, then `y`. A new tab opens with the picker. Choose an agent: the tab becomes the agent. Exit the agent: the tab closes.
3. In a normal tab press `CTRL-a`, then `u`. The picker opens on the right, and the old pane is about two thirds of the width. Press `CTRL-a`, `x`: the split closes and the old pane takes the width back.
4. `cd` to a project, press `CTRL-a`, `u`, pick an agent, and ask it for its directory (`pwd`). It should be the project. If it is your home directory, report it.
5. Press `CTRL-a`, then `[`. The session browser opens on the left with about a third of the width. Move around, press `CTRL-a`, `x`: it closes at once, without a prompt.
6. Launch WezTerm from Finder or the Dock (not from a terminal) and repeat step 3 and pick an agent that is only on your login PATH: it should start.
7. Press `CTRL-a` and wait 2 seconds, then press `u`: no split opens, and a literal `u` appears at the prompt (the leader timed out).
