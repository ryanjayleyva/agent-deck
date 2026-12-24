# WezTerm integration

`wezterm.lua` in the repo root adds the same prefix and chords as the Rex setup to WezTerm. Needs WezTerm 20230320-124340-559cb7b0 or newer (for `wezterm.config_builder`; the splits need 20220624-141144-bd1b7c5d) and the `agent-deck` binary.

| Keys | What it does |
| --- | --- |
| `CTRL-a` then `!` | session browser in a pane at the far left of the window |
| `CTRL-a` then `@` | agent picker in a pane at the far right of the window |
| `CTRL-a` then `#` | agent picker in a new tab (WezTerm has no popup, see below) |
| `CTRL-a` then `x` | close the current pane, no confirmation |

`!`, `@` and `#` are `shift+1`, `shift+2` and `shift+3` on a US keyboard, the same keys as `ctrl+a>shift+1/2/3` in Rex. The panes open at the window's edge whichever pane has focus, so the editor stays in the middle. `CTRL-a x` closes the last pane of a tab, then the tab, then the window, without asking, and ends any agent running there.

## Set up

1. Build the binary: `cargo install --path .` (puts it in `~/.cargo/bin`) or `cargo build --release` (the module also looks in `target/release` next to it).
2. Make the repo visible to WezTerm's `require`, which looks in `~/.config/wezterm`:

   ```sh
   ln -s /path/to/agent-deck ~/.config/wezterm/agent-deck
   ```

3. In `~/.wezterm.lua` (merge it if you already have one):

   ```lua
   local wezterm = require("wezterm")
   local config = wezterm.config_builder()

   require("agent-deck.wezterm").apply_to_config(config)

   return config
   ```

4. Reload the config (`CTRL-SHIFT-R`). There should be no error overlay.

## Options

Pass a table as the second argument, for example `apply_to_config(config, { ratio = 0.7, close_key = false })`.

| Option | Default | Meaning |
| --- | --- | --- |
| `bin` | see below | path to the agent-deck binary |
| `agents` | `agents.conf` next to `wezterm.lua` | your own agents file |
| `leader` | `{ key = "a", mods = "CTRL", timeout_milliseconds = 1000 }` | used only when your config has no leader yet |
| `sessions_key` | `"!"` | key after the leader for the session browser, or `false` to skip |
| `pane_key` | `"@"` | key for the picker on the right, or `false` |
| `popup_key` | `"#"` | key for the picker in a new tab, or `false` |
| `close_key` | `"x"` | key that closes the pane, or `false` if you bind it yourself |
| `ratio` | `0.65` | share of the window width everything already open keeps, between 0 and 1 |

Without `bin`, the binary is the first of `agent-deck` on `PATH`, `~/.cargo/bin/agent-deck` (or `$CARGO_HOME/bin`), and `target/release/agent-deck` next to `wezterm.lua`. A Finder-launched WezTerm has a sparse `PATH`, which is why `~/.cargo/bin` is checked too. If none is found, the pane prints the install command and waits for Enter instead of closing.

The binary finds your agents through your own login shell's `PATH`, so agents set up in `~/.zshrc` are found without a WezTerm setting. Keys that are not on your layout: set `sessions_key`, `pane_key` and `popup_key` to the characters you press.

## Differences from the Rex setup

- WezTerm has no popup or floating pane, so the Rex popup chord (`shift+3`) opens the picker in a new tab. The docs read show only tabs, windows and splits, and a web search found only forum posts saying the feature is missing. A split followed by `TogglePaneZoomState` was not used because the docs do not say if zoom stays when the command exits.
- The picker and browser are WezTerm splits with `top_level = true` ("split the entire tab across the full extent possible"), where Rex anchors to the window's root split. `ratio` means the same in both.
- A shifted symbol such as `!` may reach WezTerm with or without `SHIFT` in the modifiers, and the docs do not say which. WezTerm's own default bindings list both forms (`CTRL !` and `SHIFT | CTRL !` in `wezterm show-keys`), so the module binds both.
- The module cannot find its folder with `debug.getinfo`, because WezTerm's Lua has no debug library. It uses the path `require` passes to it, or `package.searchpath`.

The picker runs `exec` on the agent you choose, so the pane (or tab) then becomes that agent. When the agent exits, the pane closes, because `exit_behavior` defaults to `"Close"`.

## What was checked

On WezTerm 20240203-110809-5046fc22, with a `HOME` that held only the symlink and a three-line `~/.wezterm.lua`:

- `wezterm show-keys` loads the config with no error and lists the leader `CTRL-a` and seven bindings: `!`, `@` and `#` each with and without `SHIFT`, and `x`. The two splits show `top_level: true`, `Percent(35)` and the left or right direction.
- The start-up script in the module was run on its own: with a bad `bin` and with no binary found, it prints the install command and exits 1 after Enter. It was not run through WezTerm.

Not checked: any key press or window. The leader chords, the far-left and far-right placement, the 65/35 split, the working directory of a new pane and a Finder-launched WezTerm have not been tried.

## Troubleshooting

- Leader then key does nothing: the leader lasts 1 second, and any other key press ends it and is not sent to the terminal. Press `CTRL-a`, then the key. Set `config.debug_key_events = true` and launch WezTerm from a terminal to see what key arrives.
- `require("agent-deck.wezterm")` fails: check that `ls ~/.config/wezterm/agent-deck/wezterm.lua` works.
- The pane says the binary was not found: build or install it, or pass `bin`.
- `CTRL-a` no longer reaches your shell or tmux: the leader swallows it. Add `{ key = "a", mods = "LEADER|CTRL", action = wezterm.action.SendKey({ key = "a", mods = "CTRL" }) }` to `config.keys` to send a literal `CTRL-a` with two presses.
- Agents show as not installed: the picker reads your login shell's `PATH` itself; check that `which <agent>` works in a fresh terminal.

## How to check it by hand

1. Follow Set up, then reload. No error overlay.
2. In a tab with one pane press `CTRL-a`, then `@`. The picker opens on the right, about a third of the width. Pick an agent: the pane becomes the agent. Exit it: the pane closes.
3. Press `CTRL-a`, then `!`. The session browser opens at the far left. With the picker open and focused, press `CTRL-a`, `!` again from the picker's pane: the order must still be browser, your pane, picker.
4. Press `CTRL-a`, then `#`. A new tab opens with the picker.
5. `cd` to a project, press `CTRL-a`, `@`, pick an agent and run `pwd`. It should be the project. If it is your home directory, report it.
6. Press `CTRL-a`, `x` in a split: it closes at once.
7. Launch WezTerm from Finder or the Dock (not a terminal), repeat step 2 and pick an agent that is only on your login `PATH`: it should start.
8. Press `CTRL-a`, wait 2 seconds, then press `@`: no split opens, and a literal `@` appears at the prompt.
9. If a chord does nothing, check `debug_key_events`, and report which key and modifiers WezTerm shows.
