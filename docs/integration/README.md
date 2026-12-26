# Terminal integrations

agent-deck runs in any terminal: `agent-deck pick` is the agent picker and
`agent-deck sessions` is the session browser. Rex and WezTerm each have a small
module that binds keys to them. The two are built the same way.

- **Module.** Rex: `integrations/rex.lua`. WezTerm: `integrations/wezterm.lua`.
- **Guide.** Rex: [rex.md](rex.md). WezTerm: [wezterm.md](wezterm.md).
- **Link the repo as.** Rex: `~/.config/rex/agent-deck`. WezTerm:
  `~/.config/wezterm/agent-deck`.
- **Load it.** Rex: `require("agent-deck.integrations.rex").setup()`. WezTerm:
  `require("agent-deck.integrations.wezterm").apply_to_config(config)`.
- **Prefix.** Rex: `ctrl+a`. WezTerm: `CTRL-a` leader.
- **Session browser, far left.** Rex: `ctrl+a>shift+1`. WezTerm: `CTRL-a` then
  `!`.
- **Picker, far right.** Rex: `ctrl+a>shift+2`. WezTerm: `CTRL-a` then `@`.
- **Picker as a popup.** Rex: `ctrl+a>shift+3`, a floating layer. WezTerm:
  `CTRL-a` then `#`, a new tab (WezTerm has no popup).
- **Close the pane.** Rex: `ctrl+a>x`. WezTerm: `CTRL-a` then `x`.

`!`, `@` and `#` are `shift+1`, `shift+2` and `shift+3` on a US keyboard. The
panes open at the window's edge whichever pane has focus, so your editor stays
in the middle. Everything else is the same in both:

- **Options.** `sessions_key`, `pane_key`, `popup_key` and `close_key` take a
  key, or `false` to skip the binding. `agents` is your own agents file, `bin`
  is the binary, and `ratio` is the share of the window width everything already
  open keeps (default `0.65`). A key is a chord string in Rex
  (`"ctrl+a>shift+1"`) and one character after the leader in WezTerm (`"!"`).
  WezTerm also takes `leader`, Rex also takes `bounds`.
- **Finding the binary.** The `bin` option when it is set (nothing else is tried
  then), otherwise `agent-deck` on `PATH`, then Homebrew's `bin` folder
  (`/opt/homebrew/bin`, or `$HOMEBREW_PREFIX/bin`), then
  `~/.cargo/bin/agent-deck` (or `$CARGO_HOME/bin`), then `agent-deck` next to
  the Lua files (a release tarball), then `target/release/agent-deck` in this
  repo. A terminal started from the Dock or Finder has a sparse `PATH`, which is
  why those folders are checked too. If none is found, the pane says how to
  install it and waits for Enter instead of closing. One script does this for
  both terminals, `integrations/launcher.lua`, and `tests/launcher_script.rs`
  runs that exact text.
- **Finding your agents.** The binary asks your own login shell for its `PATH`,
  so agents set up in `~/.zshrc` are found without any terminal setting.
- **Leaving.** The close chord ends the picker or the browser. The picker
  `exec`s the agent you choose, so the pane then becomes that agent.

## Checks

`.githooks/pre-commit` loads both modules before a commit: `rex config check` on
a config that calls `setup()`, and `wezterm show-keys` on a config that calls
`apply_to_config`, which is skipped when `wezterm` is not installed. CI has no
Rex and no WezTerm, so it runs only `tests/launcher_script.rs`.

Other terminals (tmux, Kitty, a plain terminal): run `agent-deck pick`.
