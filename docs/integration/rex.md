# Rex integration

`integrations/rex.lua` adds three actions to
[Rex](https://www.superlogical.com/rex/docs) that run the `agent-deck` binary in
a terminal block, in the focused pane's directory, and binds them to keys. See
[the overview](README.md) for what Rex and WezTerm share.

| Keys             | What it does                                            |
| ---------------- | ------------------------------------------------------- |
| `ctrl+a>shift+1` | session browser in a pane at the far left of the window |
| `ctrl+a>shift+2` | agent picker in a pane at the far right of the window   |
| `ctrl+a>shift+3` | agent picker as a popup                                 |
| `ctrl+a>x`       | close the focused pane                                  |

The panes open at the window's edge whichever pane has focus, so your editor
stays in the middle. With all three open, `ratio` applies to the whole window
width each time a side pane opens.

## Set up

1. Install the binary: Homebrew, a release tarball, or a build from a clone with
   `cargo install --path .` (puts it in `~/.cargo/bin`) or
   `cargo build --release` (the module also looks in `target/release` in this
   repo).
2. Make the repo visible to Rex's `require`, which looks in `~/.config/rex`:

   ```sh
   ln -s /path/to/agent-deck ~/.config/rex/agent-deck
   ```

3. In `~/.config/rex/init.lua`:

   ```lua
   require("agent-deck.integrations.rex").setup()
   ```

4. Check and reload: `rex config check`, then `rex config reload`.

## Options

All optional, passed to `setup()`, for example
`setup({ ratio = 0.7, close_key = false })`.

- `sessions_key` (default: `ctrl+a>shift+1`): chord for the session browser
  (`browse_sessions`), or `false` to skip.
- `pane_key` (default: `ctrl+a>shift+2`): chord for the picker on the right
  (`launch_agent_pane`), or `false`.
- `popup_key` (default: `ctrl+a>shift+3`): chord for the picker as a popup
  (`launch_agent`), or `false`.
- `close_key` (default: `ctrl+a>x`): chord that closes the pane (`pane.close`),
  `false` if you bind it yourself.
- `agents` (default: none): your own agents file, passed as
  `agent-deck pick --config`. Without it the binary reads
  `~/.config/agent-deck/agents.conf`, else its built-in list.
- `bin` (default: see the overview): path to the agent-deck binary.
- `ratio` (default: `0.65`): share of the window width everything already open
  keeps, between 0 and 1.
- `bounds` (default: `{ 0.1, 0.1, 0.8, 0.8 }`): popup size as
  `{ x, y, width, height }` fractions.

## Differences from WezTerm

- Rex has a real popup (a floating layer), so `ctrl+a>shift+3` opens one.
  WezTerm opens a new tab.
- Rex anchors a new pane to the root split of the window, found with
  `rex.session.view`. WezTerm uses a `top_level` split. The result is the same.
- Rex looks up the focused pane's directory (`pwd`, then the foreground process,
  then the shell). WezTerm infers it.
- A chord is a string such as `ctrl+a>shift+1`. WezTerm takes one character
  after its leader.

## What was checked

- `rex config check` passes on a config that loads the module through
  `package.path` and calls `setup()` (what the pre-commit hook does), on one
  that loads it as `agent-deck.integrations.rex` (4 bindings, 3 actions).
- Pane order: in a temporary session, opening the picker and then the browser
  while the picker had focus gave browser, editor, picker, left to right.
- The start-up script is run by `tests/launcher_script.rs`: given binary, not
  executable, a folder, the lookup order, `CARGO_HOME`, nothing found, and
  waiting for Enter.
- `.githooks/pre-commit` fails when the module is broken (tried).

## Troubleshooting

- **The pane says the binary was not found.** The lookup in the overview found
  nothing. Install it as the pane says, or set `bin`. Press Enter to close it.
- **Agents show as "Not installed" but they are.** Check that `which <agent>`
  works in a fresh terminal. `agent-deck pick` reads the `PATH` your own shell
  sets up, including `~/.zshrc`.
- **The popup closes at once.** Run `agent-deck pick` in a normal terminal to
  see its error. A bad `agents` path is reported as "cannot read agents file".
- **A key does nothing.** Run `rex config check` and look for another binding on
  the same chord. Rex does not document which one wins, so give one of them a
  different chord.

## How to check it by hand

1. Follow Set up, then `rex config reload`.
2. In a session with one pane press `ctrl+a>shift+2`. The picker opens on the
   right, about a third of the width. Pick an agent: the pane becomes the agent.
3. Press `ctrl+a>shift+1`. The session browser opens at the far left. With the
   picker focused, press it again from there: the order must be browser, your
   pane, picker.
4. Press `ctrl+a>shift+3`. A popup opens with the picker. Press `ctrl+a>x` to
   close it.
5. `cd` to a project, open the picker, launch an agent and run `pwd`: it should
   be the project.
6. Rename `target/release/agent-deck` (or hide the installed one) and open the
   picker: the pane says how to install it and waits for Enter.
