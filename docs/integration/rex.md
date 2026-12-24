# Rex integration

`init.lua` adds three actions to [Rex](https://www.superlogical.com/rex/docs)
that run the `agent-deck` binary in a terminal block, in the focused pane's
directory. The binary does the rest, including finding your login `PATH`.

## Install the binary

```bash
cargo install --path .     # puts agent-deck in ~/.cargo/bin
# or
cargo build --release      # target/release/agent-deck, next to init.lua
```

## Set up

Clone the repo into your Rex config directory, then in `~/.config/rex/init.lua`:

```lua
require("rex-agent-launcher").setup()
```

```bash
rex config check
rex config reload
```

The binary is looked up in this order: the `bin` option, `agent-deck` on
`PATH`, `~/.cargo/bin/agent-deck` (or `$CARGO_HOME/bin`), then
`target/release/agent-deck` next to `init.lua`. A Rex started from the Dock may
have no `~/.cargo/bin` on its `PATH`, which is why that folder is checked too.

## Options

All optional, passed to `setup()`.

| Option         | Default                      | Meaning                                                             |
| -------------- | ---------------------------- | ------------------------------------------------------------------- |
| `popup_key`    | `ctrl+a>shift+3`             | opens the picker as a popup (`launch_agent`), or `false` to skip    |
| `pane_key`     | `ctrl+a>shift+2`             | opens the picker at the far right of the window (`launch_agent_pane`), or `false`  |
| `sessions_key` | `ctrl+a>shift+1`             | opens the session browser at the far left of the window (`browse_sessions`)        |
| `close_key`    | `ctrl+a>x`                   | closes the focused pane (`pane.close`), `false` if you bind it yourself |
| `agents`       | `agents.conf` next to init.lua | path to your own agents file, passed as `agent-deck pick --config`  |
| `bin`          | see lookup order above       | path to the agent-deck binary                                       |
| `bounds`       | `{ 0.1, 0.1, 0.8, 0.8 }`     | popup size as `{ x, y, width, height }` fractions                   |
| `ratio`        | `0.65`                       | share of the window width everything already open keeps, between 0 and 1 |
| `key`          | none                         | old name of `popup_key`, works until February 2027, removed March 2027 |

The picker always opens at the far right and the session browser at the far
left, whichever pane has focus, so your editor stays in the middle when both are
open. With all three open, `ratio` applies to the whole window width each time a
side pane opens.

Minimal snippet with the binary at a fixed path:

```lua
require("rex-agent-launcher").setup({ bin = "/Users/you/.cargo/bin/agent-deck" })
```

## Troubleshooting

- **Popup says it needs the agent-deck binary.** It was not found by the lookup
  above. Run one of the install commands it prints, or set `bin`. Press enter to
  close it.
- **Agents show as "Not installed" but they are.** Check that `which <agent>`
  works in a fresh terminal. `agent-deck pick` reads the `PATH` your own shell
  sets up, including `~/.zshrc`.
- **The popup closes at once.** Run `agent-deck pick` in a normal terminal to
  see its error. A bad `agents` path is reported as "cannot read agents file".
- **A key does nothing.** Run `rex config check` and `rex keymap`; another binding
  on the same chord wins if it comes later in your `init.lua`.
