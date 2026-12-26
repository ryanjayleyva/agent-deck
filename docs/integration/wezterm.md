# WezTerm integration

`integrations/wezterm.lua` adds the same prefix and chords as the Rex setup to
WezTerm, and binds them to the `agent-deck` binary. See [the
overview](README.md) for what Rex and WezTerm share. Needs WezTerm
20230320-124340-559cb7b0 or newer (for `wezterm.config_builder`; the splits need
20220624-141144-bd1b7c5d).

| Keys              | What it does                                            |
| ----------------- | ------------------------------------------------------- |
| `CTRL-a` then `!` | session browser in a pane at the far left of the window |
| `CTRL-a` then `@` | agent picker in a pane at the far right of the window   |
| `CTRL-a` then `#` | agent picker in a new tab (WezTerm has no popup)        |
| `CTRL-a` then `x` | close the current pane, no confirmation                 |

`!`, `@` and `#` are `shift+1`, `shift+2` and `shift+3` on a US keyboard. The
panes open at the window's edge whichever pane has focus, so your editor stays
in the middle. `CTRL-a x` closes the last pane of a tab, then the tab, then the
window, without asking, and ends any agent running there.

## Set up

1. Install the binary: Homebrew, a release tarball, or a build from a clone with
   `cargo install --path .` (puts it in `~/.cargo/bin`) or
   `cargo build --release` (the module also looks in `target/release` in this
   repo).
2. Make the repo visible to WezTerm's `require`, which looks in
   `~/.config/wezterm`:

   ```sh
   ln -s /path/to/agent-deck ~/.config/wezterm/agent-deck
   ```

3. In `~/.wezterm.lua` (merge it if you already have one):

   ```lua
   local wezterm = require("wezterm")
   local config = wezterm.config_builder()

   require("agent-deck.integrations.wezterm").apply_to_config(config)

   return config
   ```

4. Reload the config (`CTRL-SHIFT-R`). There should be no error overlay.

## Options

All optional, passed as the second argument, for example
`apply_to_config(config, { ratio = 0.7, close_key = false })`.

- `sessions_key` (default: `"!"`): key after the leader for the session browser,
  or `false` to skip.
- `pane_key` (default: `"@"`): key for the picker on the right, or `false`.
- `popup_key` (default: `"#"`): key for the picker in a new tab, or `false`.
- `close_key` (default: `"x"`): key that closes the pane, or `false` if you bind
  it yourself.
- `agents` (default: none): your own agents file, passed as
  `agent-deck pick --config`. Without it the binary reads
  `~/.config/agent-deck/agents.conf`, else its built-in list.
- `bin` (default: see the overview): path to the agent-deck binary.
- `ratio` (default: `0.65`): share of the window width everything already open
  keeps, between 0 and 1.
- `leader` (default:
  `{ key = "a", mods = "CTRL", timeout_milliseconds = 1000 }`): used only when
  your config has no leader yet.

Keys that are not on your layout: set `sessions_key`, `pane_key` and `popup_key`
to the characters you press.

## Differences from Rex

- WezTerm has no popup or floating pane, so the popup chord opens the picker in
  a new tab. The docs read show only tabs, windows and splits, and a web search
  found only forum posts saying the feature is missing. A split followed by
  `TogglePaneZoomState` was not used because the docs do not say if zoom stays
  when the command exits.
- The picker and browser are splits with `top_level = true` ("split the entire
  tab across the full extent possible"), where Rex anchors to the window's root
  split. `ratio` means the same in both.
- A key is one character after the leader. A shifted symbol such as `!` may
  reach WezTerm with or without `SHIFT` in the modifiers, and the docs do not
  say which. WezTerm's own default bindings list both forms (`CTRL !` and
  `SHIFT | CTRL !` in `wezterm show-keys`), so the module binds both.
- WezTerm's Lua has no debug library, so the module finds its folder from the
  path `require` passes to it, or from `package.searchpath`.

When the agent you choose exits, its pane closes, because `exit_behavior`
defaults to `"Close"`.

## What was checked

- WezTerm 20240203-110809-5046fc22 loads a config that uses the module,
  `wezterm show-keys` lists the leader and all seven bindings, and the chords
  were tried by hand.
- CI checks the module against a stand-in for WezTerm in LuaJIT
  (`tests/lua/check_integrations.lua`): it adds the leader, the seven bindings
  and `top_level` splits, keeps an existing leader and existing keys, skips a
  binding set to `false`, and refuses to load from an unknown folder.
- The start-up script is shared with Rex and run by `tests/launcher_script.rs`.

Pages of the WezTerm docs the module relies on, and what they say:

- `config.leader = { key, mods, timeout_milliseconds }`, from /config/keys.html:
  `config.leader = { key = 'a', mods = 'CTRL', timeout_milliseconds = 1000 }`;
  "While LEADER is active, only defined key assignments that include LEADER in
  the mods mask will be recognized"
- `SplitPane` `direction`, `size`, `command`, `top_level`, from
  /config/lua/keyassignment/SplitPane.html: size controls "the size of the new
  pane"; top_level: "rather than splitting the active pane, the split will be
  made at the root of the tab"
- `SpawnCommandInNewTab`, `SpawnCommand` `args`, from
  /config/lua/keyassignment/SpawnCommandInNewTab.html: "Spawn a new tab into the
  current window. The argument is a SpawnCommand struct"
- `CloseCurrentPane { confirm }`, from
  /config/lua/keyassignment/CloseCurrentPane.html: "Closes the current pane. If
  that was the last pane in the tab, closes the tab."
- `exit_behavior`, from /config/lua/config/exit_behavior.html: `"Close"`: "close
  the corresponding pane as soon as the program exits"
- `wezterm.config_builder`, from /config/lua/wezterm/config_builder.html:
  available since 20230320-124340-559cb7b0

## Troubleshooting

- **`require("agent-deck.wezterm")` fails.** The module moved. Use
  `require("agent-deck.integrations.wezterm")`.
- **`require("agent-deck.integrations.wezterm")` fails.** Check that
  `ls ~/.config/wezterm/agent-deck/integrations/wezterm.lua` works.
- **The pane says the binary was not found.** Build or install it, or pass
  `bin`. Press Enter to close it.
- **Agents show as "Not installed" but they are.** Check that `which <agent>`
  works in a fresh terminal. `agent-deck pick` reads the `PATH` your own shell
  sets up, including `~/.zshrc`.
- **Leader then key does nothing.** The leader lasts 1 second, and any other key
  press ends it and is not sent to the terminal. Press `CTRL-a`, then the key.
  Set `config.debug_key_events = true` and launch WezTerm from a terminal to see
  what key arrives.
- **`CTRL-a` no longer reaches your shell or tmux.** The leader swallows it. Add
  this to `config.keys` to send a literal `CTRL-a` with two presses:

  ```lua
  {
    key = "a",
    mods = "LEADER|CTRL",
    action = wezterm.action.SendKey({ key = "a", mods = "CTRL" }),
  }
  ```

## How to check it by hand

1. Follow Set up, then reload. No error overlay.
2. In a tab with one pane press `CTRL-a`, then `@`. The picker opens on the
   right, about a third of the width. Pick an agent: the pane becomes the agent.
   Exit it: the pane closes.
3. Press `CTRL-a`, then `!`. The session browser opens at the far left. With the
   picker focused, press it again from there: the order must be browser, your
   pane, picker.
4. Press `CTRL-a`, then `#`. A new tab opens with the picker.
5. `cd` to a project, open the picker, launch an agent and run `pwd`: it should
   be the project. If it is your home directory, report it.
6. Press `CTRL-a`, `x` in a split: it closes at once.
7. Launch WezTerm from Finder or the Dock (not a terminal), repeat step 2 and
   pick an agent that is only on your login `PATH`: it should start.
8. Press `CTRL-a`, wait 2 seconds, then press `@`: no split opens, and a literal
   `@` appears at the prompt.
9. If a chord does nothing, check `debug_key_events`, and report which key and
   modifiers WezTerm shows.
