# agent-deck

![agent-deck in a Rex window](assets/rex-agent-launcher-preview.png)

agent-deck starts a terminal coding agent with one keypress and hands your work
from one agent to another. Browse your earlier sessions, press Enter, and it
copies a prompt that points the next agent at the old transcript. Paste it into
any agent that can read files and it picks up the task where the last one
stopped.

It supports Claude Code, OpenCode and Pi. It runs on macOS only. It has key
bindings for [Rex](https://www.superlogical.com/rex/docs) and
[WezTerm](https://wezterm.org/), and `agent-deck pick` works in any terminal.

agent-deck does not install agents. Install the ones you want yourself.

## Features

- **Hand off a session.** `agent-deck sessions` lists the sessions of all three
  agents, grouped by project, with a preview of the latest messages. Enter
  copies a prompt for the selected one.
- **Agent picker.** `agent-deck pick` lists your agents, filters as you type,
  and starts the one you choose in the current directory. The agent you launched
  last starts selected.
- **Extra arguments.** `ctrl+e` asks for arguments such as `--continue` before
  launching.
- **Your own agents.** Add a line to an agents file to list any other command.
- **Same keys in Rex and WezTerm.** The session browser opens at the far left of
  the window, the picker at the far right, and your editor stays in the middle.

## Requirements

- macOS.
- Rust 1.88 or newer, to build it.
- Rex or WezTerm, if you want the key bindings.
- `sqlite3`, only to read OpenCode sessions. macOS includes `/usr/bin/sqlite3`.

## Install

Clone the repository, then build the binary with either command:

```sh
cargo build --release    # target/release/agent-deck
cargo install --path .   # ~/.cargo/bin/agent-deck
```

The terminal modules look for the binary like this. If the `bin` option is set,
that file is used and nothing else is tried. Otherwise the order is `agent-deck`
on your `PATH`, Homebrew's `bin` folder (`/opt/homebrew/bin`, or `$HOMEBREW_PREFIX/bin`),
`~/.cargo/bin/agent-deck` (or `$CARGO_HOME/bin`), `agent-deck` next to the Lua files
(a release tarball), then `target/release/agent-deck` in the repository. If none exists, the pane prints how to install it and waits for Enter.

### Rex

Link the repository where Rex's `require` looks, then load the module:

```sh
ln -s /path/to/agent-deck ~/.config/rex/agent-deck
```

```lua
-- ~/.config/rex/init.lua
require("agent-deck.integrations.rex").setup()
```

Run `rex config check`, then `rex config reload`. Options and details:
[docs/integration/rex.md](docs/integration/rex.md).

### WezTerm

Link the repository where WezTerm's `require` looks, then load the module:

```sh
ln -s /path/to/agent-deck ~/.config/wezterm/agent-deck
```

```lua
-- ~/.wezterm.lua
local wezterm = require("wezterm")
local config = wezterm.config_builder()

require("agent-deck.integrations.wezterm").apply_to_config(config)

return config
```

Reload the config with `CTRL-SHIFT-R`. Options and details:
[docs/integration/wezterm.md](docs/integration/wezterm.md).

### Key bindings

Both terminals use `ctrl+a` as the prefix by default (in WezTerm only if your
config has no leader yet). In WezTerm the three chords are the characters `!`,
`@` and `#`, which are `shift+1`, `shift+2` and `shift+3` on a US keyboard.

| Chord | What it does |
| --- | --- |
| prefix, `shift+1` | Session browser in a pane at the far left |
| prefix, `shift+2` | Picker in a pane at the far right |
| prefix, `shift+3` | Picker as a popup in Rex, in a new tab in WezTerm |
| prefix, `x` | Close the focused pane |

The prefix takes `ctrl+a` away from your shell or tmux. Change it with the key
options, or with `leader` in WezTerm; the troubleshooting section of
[docs/integration/wezterm.md](docs/integration/wezterm.md) has more.

In WezTerm, `x` closes the pane without asking and ends any agent running in it.
Every key can be changed or turned off; see
[docs/integration/](docs/integration/README.md).

### Other terminals

Run `agent-deck pick` or `agent-deck sessions` directly.

## Picker keys

While browsing:

| Key | Action |
| --- | --- |
| `j` / `k` or the arrow keys | Move the selection |
| `enter` | Launch the selected agent |
| `1` to `9` | Launch the Nth installed agent (the first nine) |
| `ctrl+e` | Ask for arguments, then launch |
| `/` | Start filtering |
| any other letter | Start filtering with that letter (`j` and `k` move) |
| `?` or `tab` | Show or hide the "Not installed" list |
| `ctrl+c` | Quit |

While filtering, text narrows the list to agents with a word that starts with
what you typed. The up and down arrows (or `ctrl+p` and `ctrl+n`) move, `enter`
and `ctrl+e` work as above, `backspace` deletes a character, and `esc` clears
the filter.

Agents that are not installed are listed under a "Not installed" heading.
`enter` and `ctrl+e` do nothing on them. If none of your agents is installed,
that list is open by default.

`ctrl+e` shows a hint with common options for the selected agent, then asks for
a line of arguments. An empty line cancels. The agent starts in the directory
the picker was opened in.

## Add your own agents

An agents file has one agent per line:

```
Display name|binary[,alt-binary]|url[|description[|args hint]]
```

For example:

```
Claude Code|claude|https://claude.com||--continue  --resume  --model <alias>
```

- The first binary found on your `PATH` is used. A binary is a command name, not
  a path, and only absolute folders in `PATH` are searched.
- `url` is required but is not shown or opened.
- `description` is shown under the list when the row is selected. Leave it empty
  to give a hint without one.
- `args hint` is shown when `ctrl+e` asks for arguments.
- Blank lines and lines whose first character is `#` are ignored. A malformed
  line is skipped and the picker says how many.
- The picker sorts the list by name, so line order does not matter.

The file that ships with agent-deck is [agents.conf](agents.conf). When you run
`agent-deck pick` yourself, it reads `~/.config/agent-deck/agents.conf` (or
`$XDG_CONFIG_HOME/agent-deck/agents.conf`) if that file exists, and the built-in
list otherwise. `agent-deck pick --config <path>` reads that file instead.

The Rex and WezTerm modules pass `--config` only when you set the `agents` option,
so by default they read `~/.config/agent-deck/agents.conf` if it exists and the
built-in list otherwise, the same as running `agent-deck pick` yourself.

The agent you launched last is remembered in `~/.local/state/agent-deck/last`
(or under `$XDG_STATE_HOME`).

## Hand off a session

Open the browser with the left-pane chord, or run `agent-deck sessions`. It
lists Claude Code, OpenCode and Pi sessions, grouped by agent and project, with
the project of the current directory first. Each session shows its title, or its
id if it has none.

| Key | Action |
| --- | --- |
| `j` / `k` or the arrow keys | Move the selection |
| `g` / `G` | Jump to the first or last session |
| `space` | Show or hide a preview of the latest messages |
| `enter` | Copy the handoff prompt |
| `q` or `esc` | Quit (`esc` first closes the preview) |
| `ctrl+c` | Quit |

The prompt is one line and has the same form for every agent (the path is put in
double quotes if it contains spaces):

```
Read /path/to/transcript.jsonl for context on the previous task.
```

It is copied with `pbcopy` and also sent to your terminal as an OSC 52 clipboard
request. Paste it into the agent you want to continue with.

Where the transcript comes from:

- Claude Code: the session file under `~/.claude/projects` (or
  `$CLAUDE_CONFIG_DIR/projects`).
- Pi: the session file under `~/.pi/agent/sessions`.
- OpenCode keeps sessions in a SQLite database, not in files. agent-deck reads
  the database with `sqlite3`, read-only, and writes a copy of the session to
  `~/.cache/agent-deck/opencode/<id>.jsonl` (or under `$XDG_CACHE_HOME`). The
  folder is mode 700 and the file mode 600. The copy holds the user and
  assistant text; reasoning and tool output are left out. The database is
  `~/.local/share/opencode/opencode.db` unless `$XDG_DATA_HOME` or
  `$OPENCODE_DB` says otherwise.

**Transcripts can contain secrets.** Nothing is copied into the prompt, only the
path, but the transcript holds everything that was shown in the session, such as
tokens and file contents. Read it before you point an agent you do not trust at
it.

## Command line

```
agent-deck <pick|sessions|handoff|export> [args]
```

`agent-deck --help` prints this, and `agent-deck <command> --help` prints the
usage of one command.

`agent-deck handoff` prints the prompt and copies it to the clipboard, without
the browser:

```
agent-deck handoff [--agent claude|opencode|pi] [session-id | transcript-file]
```

- `--agent` says whose sessions an id, or the current directory, is looked up
  in. The default is Claude Code. It makes no difference for a transcript file.
- A transcript file is a path ending in `.jsonl`. It is used as it is, made
  absolute.
- With no argument, a Claude Code handoff uses `$CLAUDE_CODE_SESSION_ID` when it
  is set (inside a Claude Code session), otherwise the most recently active
  session in the current directory. Pi and OpenCode use the current directory.
- Exit status 1 means no session was found or the arguments were wrong.

`agent-deck export` writes an OpenCode session as a transcript and prints its
path:

```
agent-deck export SESSION-ID
agent-deck export --directory DIRECTORY
```

`--directory` picks the most recently updated top-level session started in that
directory. The first line of the file describes the session, and each following
line is one message:

```
{"type":"session","id":...,"directory":...,"title":...}
{"type":"message","role":"user"|"assistant","text":"..."}
```

## Update

```sh
git pull
cargo install --path . --force   # or: cargo build --release
```

Your Rex or WezTerm config does not change.

## Uninstall

Remove the link you made (`~/.config/rex/agent-deck` or
`~/.config/wezterm/agent-deck`) and the `require` lines from your terminal
config. Then remove the binary and the files agent-deck wrote:

```sh
cargo uninstall agent-deck
rm -rf ~/.local/state/agent-deck ~/.cache/agent-deck
```

Delete `~/.config/agent-deck` too if you created an agents file there. Delete
the clone if you no longer want it.

## Troubleshooting

**An agent shows as "Not installed" but it is installed.** agent-deck finds
agents on your `PATH`, and it asks your login shell (`$SHELL`, else `zsh`) for
that `PATH`, so entries added in `~/.zshrc` or `~/.bashrc` count. If the shell
takes more than 3 seconds, the current `PATH` is used instead. Check that
`which <agent>` works in a fresh terminal. If the binary has another name, add
it to the agent's line in your agents file.

**The pane says the binary was not found.** Build or install it as shown above,
or set the `bin` option.

**The popup closes at once.** Run `agent-deck pick` in a normal terminal to see
the error. A bad `--config` path is reported as "cannot read agents file".

**The OpenCode sessions are missing, or copying one fails.** Check that
`sqlite3` is on your `PATH` and that the OpenCode database exists at the path
above.

**Nothing is copied.** The browser says whether `pbcopy` worked. If it did not,
it still asks the terminal to copy, and whether that worked cannot be seen.

## Development

```sh
cargo build
cargo clippy --all-targets -- -D warnings
cargo test
```

Many tests compare agent-deck byte for byte with the earlier shell version of
the launcher, which is frozen at the `shell-final` tag. They need a checkout of
that tag and `zsh`, `jq` and `sqlite3`:

```sh
git worktree add ../agent-deck-shell shell-final
AGENT_DECK_SHELL_DIR=../agent-deck-shell cargo test
```

Without `AGENT_DECK_SHELL_DIR` those tests are skipped. CI runs them, along
with `cargo fmt --check`, `cargo audit` and `cargo deny` (see
[.github/workflows/test.yml](.github/workflows/test.yml)).

`.githooks/pre-commit` loads both terminal modules and needs `rex` installed.
Enable it with `git config core.hooksPath .githooks`.

## Feedback

Open an issue at https://github.com/ryanjayleyva/agent-deck/issues.

## License

Apache-2.0. See [LICENSE](LICENSE).
