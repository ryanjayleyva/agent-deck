# agent-deck

![agent-deck in a Rex window](assets/rex-agent-launcher-preview.png)

Switch agents, not context.

## The problem agent-deck is trying to solve

Every coding agent keeps its own sessions. Moving from one agent to another, or
picking up yesterday's work, means explaining the task again.

agent-deck starts any agent with one keypress and copies a prompt that points
the next session at the old transcript. Paste it into any agent that can read
files and it carries on where the last one stopped.

## Features

- **Hand off a session.** `agent-deck sessions` lists Claude Code, OpenCode and
  Pi sessions by project, with a preview. Enter copies the handoff prompt.
- **Agent picker.** `agent-deck pick` filters as you type and starts the agent
  you choose in the current directory. The last one you used is preselected.
- **Your own agents.** Add one line to a file to list any other command.
- **Terminal bindings.** The same keys in [Rex][rex] and [WezTerm][wezterm].
  Any other terminal runs the commands directly.

agent-deck does not install agents. Install the ones you want yourself.

1.0.0 is the first Rust release. `v0.x` was a zsh launcher; see
[CHANGELOG.md](CHANGELOG.md) before upgrading.

[rex]: https://www.superlogical.com/rex/docs
[wezterm]: https://wezterm.org/

## Install

macOS only. The Homebrew and tarball builds are for Apple silicon (arm64). On an
Intel Mac, build from source. Reading OpenCode sessions needs `sqlite3`, which
macOS includes.

| Route                                            | Rex and WezTerm modules                |
| ------------------------------------------------ | -------------------------------------- |
| Homebrew (arm64)                                 | included                               |
| Tarball from [GitHub Releases][releases] (arm64) | included                               |
| Source (any Mac)                                 | with a clone, not with `cargo install` |

[releases]: https://github.com/ryanjayleyva/agent-deck/releases

**Homebrew.** Use the full name. Homebrew only runs code from a third-party tap
that you trust, and the full name trusts just this formula.

```sh
brew install ryanjayleyva/tap/agent-deck
```

**Tarball.** Download the `.tar.gz` and `SHA256SUMS`, then:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
tar xzf agent-deck-v1.0.0-aarch64-apple-darwin.tar.gz
xattr -d com.apple.quarantine agent-deck-*/agent-deck   # browser downloads
```

Move `agent-deck` onto your `PATH`. Keep the unpacked folder if you use Rex or
WezTerm, because the Lua modules are in it.

**Source.** Needs Rust 1.88 or newer. A clone also gives you the Lua modules.

```sh
git clone https://github.com/ryanjayleyva/agent-deck
cd agent-deck
cargo install --path .   # or: cargo build --release
```

Binary only, without a clone:

```sh
cargo install --git https://github.com/ryanjayleyva/agent-deck --tag v1.0.0
```

Check it worked:

```sh
agent-deck --version
```

More detail, updating and uninstalling: [docs/install.md](docs/install.md).

## Quick start

```sh
agent-deck pick       # choose an agent and start it here
agent-deck sessions   # browse earlier sessions, Enter copies the prompt
```

Paste the prompt into the agent you want to continue with. It is one line:

```
Read /path/to/transcript.jsonl for context on the previous task.
```

Transcripts can contain secrets. Only the path is copied, but the file holds
everything the session showed. Read it before pointing an agent you do not trust
at it.

## Set up your terminal

Skip this for any terminal other than Rex and WezTerm.

Your terminal loads the Lua modules through `require`, so link the folder that
holds `integrations/` into its config folder. Which folder depends on how you
installed:

| Installed with | Folder to link                      |
| -------------- | ----------------------------------- |
| Homebrew       | `$(brew --prefix)/share/agent-deck` |
| Tarball        | the folder you unpacked             |
| Source         | the folder you cloned               |

Run **one** `ln -s`: your folder first, the link second. The examples below use
the Homebrew folder.

**Rex**

```sh
mkdir -p ~/.config/rex
ln -s "$(brew --prefix)/share/agent-deck" ~/.config/rex/agent-deck
```

```lua
-- ~/.config/rex/init.lua
require("agent-deck.integrations.rex").setup()
```

Then run `rex config check` and `rex config reload`.

**WezTerm**

```sh
mkdir -p ~/.config/wezterm
ln -s "$(brew --prefix)/share/agent-deck" ~/.config/wezterm/agent-deck
```

```lua
-- ~/.wezterm.lua
local wezterm = require("wezterm")
local config = wezterm.config_builder()

require("agent-deck.integrations.wezterm").apply_to_config(config)

return config
```

Reload with `CTRL-SHIFT-R`.

For a tarball or a clone, replace the first path with your folder, for example
`ln -s ~/agent-deck ~/.config/wezterm/agent-deck`.

### Default keys

Both use `ctrl+a` as the prefix. In WezTerm the chords are the characters `!`,
`@` and `#`, which are `shift+1`, `shift+2` and `shift+3` on a US keyboard.

| Chord             | Action                                            |
| ----------------- | ------------------------------------------------- |
| prefix, `shift+1` | Session browser, pane at the far left             |
| prefix, `shift+2` | Picker, pane at the far right                     |
| prefix, `shift+3` | Picker as a popup (Rex) or in a new tab (WezTerm) |
| prefix, `x`       | Close the focused pane                            |

The prefix takes `ctrl+a` away from your shell or tmux. Change or disable it
below. In WezTerm, `x` closes the pane without asking and ends any agent in it.

## Customize

### Your agents

Create `~/.config/agent-deck/agents.conf` (or under `$XDG_CONFIG_HOME`), one
agent per line:

```
Display name|binary[,alt-binary]|url[|description[|args hint]]
```

```
Aider|aider|https://aider.chat|Pair programming|--model <name>
```

- The first binary found on your `PATH` is used.
- `url` is required but is neither shown nor opened.
- `description` shows under the list. `args hint` shows when `ctrl+e` asks for
  arguments.
- Blank lines and `#` lines are ignored. A malformed line is skipped.

Start from the shipped [agents.conf](agents.conf). Without a file of your own,
the built-in list of Claude Code, OpenCode and Pi is used. To read another
file, run `agent-deck pick --config <path>` or set the `agents` option below.

### Keys and layout

Pass options to `setup()` in Rex or as the second argument of
`apply_to_config(config, { ... })` in WezTerm. Every key option takes `false`
to skip the binding.

| Option         | Rex default            | WezTerm default | Meaning                         |
| -------------- | ---------------------- | --------------- | ------------------------------- |
| `sessions_key` | `ctrl+a>shift+1`       | `"!"`           | Session browser                 |
| `pane_key`     | `ctrl+a>shift+2`       | `"@"`           | Picker pane                     |
| `popup_key`    | `ctrl+a>shift+3`       | `"#"`           | Picker popup or tab             |
| `close_key`    | `ctrl+a>x`             | `"x"`           | Close the pane                  |
| `agents`       | none                   | none            | Your agents file                |
| `bin`          | auto                   | auto            | Path to the binary              |
| `ratio`        | `0.65`                 | `0.65`          | Window width kept by open panes |
| `bounds`       | `{0.1, 0.1, 0.8, 0.8}` | n/a             | Popup size, as fractions        |
| `leader`       | n/a                    | `CTRL-a`        | Used if your config has none    |

```lua
require("agent-deck.integrations.rex").setup({
  ratio = 0.7,
  close_key = false,
})
```

Full option lists and troubleshooting: [Rex](docs/integration/rex.md) and
[WezTerm](docs/integration/wezterm.md).

### Binary location

The modules use the `bin` option if set, and nothing else is tried then.
Otherwise they look, in order, at `PATH`, `/opt/homebrew/bin`, `~/.cargo/bin`,
beside the Lua files (the tarball), then `target/release/` in a clone. If none
exists, the pane says how to install it and waits for Enter. A terminal started
from the Dock has a short `PATH`, so set `bin` if you installed somewhere else.

### Colors

`NO_COLOR=1` turns colors off. `COLORTERM=truecolor` gives a 24-bit logo.

## Keys

**Picker** (`agent-deck pick`)

| Key                     | Action                                     |
| ----------------------- | ------------------------------------------ |
| `enter`                 | Launch the selected agent                  |
| `1` to `9`              | Launch the Nth installed agent             |
| `ctrl+e`                | Ask for arguments, then launch             |
| `j` / `k` or arrows     | Move                                       |
| `/` or any other letter | Filter                                     |
| `?` or `tab`            | Show or hide agents that are not installed |
| `ctrl+c`                | Quit                                       |

**Session browser** (`agent-deck sessions`)

| Key                 | Action                      |
| ------------------- | --------------------------- |
| `j` / `k` or arrows | Move                        |
| `g` / `G`           | First or last session       |
| `space`             | Preview the latest messages |
| `enter`             | Copy the handoff prompt     |
| `q` or `esc`        | Quit                        |

Every key, flag and exit code: [docs/reference.md](docs/reference.md).

## Commands

| Command                                            | Purpose                                   |
| -------------------------------------------------- | ----------------------------------------- |
| `agent-deck pick [--config <path>]`                | Choose and start an agent                 |
| `agent-deck sessions`                              | Browse sessions and copy a handoff prompt |
| `agent-deck handoff [--agent <name>] [id or file]` | Print and copy a prompt                   |
| `agent-deck export <id>`                           | OpenCode session to a transcript          |
| `agent-deck export --directory <dir>`              | Latest OpenCode session in `<dir>`        |
| `agent-deck --help` / `--version`                  | Usage and version                         |

## Troubleshooting

- **An agent shows as "Not installed".** Run `which <agent>` in a fresh
  terminal. agent-deck asks your login shell for its `PATH`, so entries from
  `~/.zshrc` count. For another binary name, edit its line in your agents file.
- **The pane says the binary was not found.** Install it, or set `bin` to the
  full path.
- **The popup closes at once.** Run `agent-deck pick` in a normal terminal to
  see the error.
- **OpenCode sessions are missing.** `sqlite3` must be on your `PATH`.

More in [docs/install.md](docs/install.md#troubleshooting).

## Documentation

- [docs/install.md](docs/install.md): install, update, uninstall
- [docs/reference.md](docs/reference.md): keys, commands, exit codes,
  stability guarantees
- [docs/integration/](docs/integration/README.md): Rex and WezTerm
- [docs/development.md](docs/development.md): build and test
- [CHANGELOG.md](CHANGELOG.md): what changed, including the move from the zsh
  launcher (`v0.x`)

## Stability

From 1.0.0 the command line and the Lua option names follow
[semantic versioning](https://semver.org). The Rust library, key layouts and
message wording do not. See [docs/reference.md](docs/reference.md#stability).

## Feedback

Open an issue at https://github.com/ryanjayleyva/agent-deck/issues.

## License

Apache-2.0. See [LICENSE](LICENSE).
