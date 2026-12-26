# agent-deck

![agent-deck in a Rex window](assets/rex-agent-launcher-preview.png)

agent-deck starts a terminal coding agent with one keypress and hands your work
from one session to another, with the same agent or a different one. Browse your
earlier sessions, press Enter, and it copies a prompt that points the next
session at the old transcript. Paste it into any agent that can read files and
it picks up the task where the last one stopped.

It supports Claude Code, OpenCode and Pi. It runs on macOS only. It has key
bindings for [Rex](https://www.superlogical.com/rex/docs) and
[WezTerm](https://wezterm.org/), and `agent-deck pick` works in any terminal.

agent-deck does not install agents. Install the ones you want yourself.

agent-deck used to be a zsh launcher. 1.0.0 is the first release of the Rust
version, and the `v0.x` releases are the shell version. Upgrading from 0.x
changes some things; see [CHANGELOG.md](CHANGELOG.md).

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
- Rust 1.88 or newer, only to build from source (`cargo install` or a clone).
  The release tarball and Homebrew are for Apple silicon (arm64) Macs. On an
  Intel Mac, build from source.
- Rex or WezTerm, if you want the key bindings.
- `sqlite3`, only to read OpenCode sessions. macOS includes `/usr/bin/sqlite3`.

## Install

Pick one of these. Only the binary is needed for `agent-deck pick` and
`agent-deck sessions`; the Rex and WezTerm bindings also need the Lua folder,
which the Homebrew, tarball and clone routes provide.

**Homebrew** (arm64 Mac only). The tap is created once the v1.0.0 release
assets exist.

```sh
brew install ryanjayleyva/tap/agent-deck
```

Use the full name. Homebrew only runs code from a third-party tap that you
trust, and installing by the full name trusts just this formula. If you already
ran `brew tap ryanjayleyva/tap`, run
`brew trust --formula ryanjayleyva/tap/agent-deck` first. A formula is Ruby code
that runs as you, so read `Formula/agent-deck.rb` in the tap if you want to
check it.

The binary goes into Homebrew's `bin` folder and the Lua modules into
`$(brew --prefix)/share/agent-deck`.

**Release tarball.** Download `agent-deck-v1.0.0-aarch64-apple-darwin.tar.gz`
and `SHA256SUMS` from the
[GitHub Releases](https://github.com/ryanjayleyva/agent-deck/releases) page.
In the folder you downloaded them to:

```sh
shasum -a 256 -c SHA256SUMS --ignore-missing
tar xzf agent-deck-v1.0.0-aarch64-apple-darwin.tar.gz
```

The binary is signed ad hoc only. If you downloaded the tarball in a browser,
macOS marks it as quarantined and refuses to run the binary. Clear the mark:

```sh
xattr -d com.apple.quarantine agent-deck-v1.0.0-aarch64-apple-darwin/agent-deck
```

Move `agent-deck` onto your `PATH`, for example `/usr/local/bin`. Keep the
unpacked folder if you use Rex or WezTerm, because it holds the Lua modules
(`integrations/`) next to the binary.

**cargo install** installs the binary only, to `~/.cargo/bin/agent-deck`. The
Rex and WezTerm bindings need the tarball or a clone.

```sh
cargo install --git https://github.com/ryanjayleyva/agent-deck --tag v1.0.0
```

**A clone.** Build the binary with either command:

```sh
git clone https://github.com/ryanjayleyva/agent-deck
cd agent-deck
cargo build --release    # target/release/agent-deck
cargo install --path .   # ~/.cargo/bin/agent-deck
```

The terminal modules look for the binary like this. If the `bin` option is set,
that file is used and nothing else is tried. Otherwise the order is:

1. `agent-deck` on your `PATH`.
2. Homebrew's `bin` folder (`/opt/homebrew/bin`, or `$HOMEBREW_PREFIX/bin`).
3. `~/.cargo/bin/agent-deck` (or `$CARGO_HOME/bin`).
4. `agent-deck` next to the Lua files (a release tarball).
5. `target/release/agent-deck` in the repository.

If none exists, the pane prints how to install it and waits for Enter.

### Rex

Link the folder that holds `integrations/` where Rex's `require` looks, then
load the module. That folder is `$(brew --prefix)/share/agent-deck` for
Homebrew, the unpacked folder for the tarball, and the repository for a clone:

```sh
# Homebrew
ln -s "$(brew --prefix)/share/agent-deck" ~/.config/rex/agent-deck
# Tarball
ln -s /path/to/unpacked-folder ~/.config/rex/agent-deck
# Clone
ln -s /path/to/agent-deck ~/.config/rex/agent-deck
```

```lua
-- ~/.config/rex/init.lua
require("agent-deck.integrations.rex").setup()
```

Run `rex config check`, then `rex config reload`. Options and details:
[docs/integration/rex.md](docs/integration/rex.md).

### WezTerm

Link the folder that holds `integrations/` where WezTerm's `require` looks,
then load the module. The folder is the same as for Rex:
`$(brew --prefix)/share/agent-deck` for Homebrew, the unpacked folder for the
tarball, the repository for a clone:

```sh
# Homebrew
ln -s "$(brew --prefix)/share/agent-deck" \
  ~/.config/wezterm/agent-deck
# Tarball
ln -s /path/to/unpacked-folder ~/.config/wezterm/agent-deck
# Clone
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

The Rex and WezTerm modules pass `--config` only when you set the `agents`
option, so by default they read `~/.config/agent-deck/agents.conf` if it exists
and the built-in list otherwise, the same as running `agent-deck pick` yourself.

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

Homebrew:

```sh
brew update
brew upgrade agent-deck
```

Tarball: download and unpack the new release as above, replace the binary on
your `PATH`, and point the Rex or WezTerm link at the new folder.

```sh
ln -sfn /path/to/agent-deck-NEW-aarch64-apple-darwin ~/.config/rex/agent-deck
```

`cargo install`:

```sh
cargo install --git https://github.com/ryanjayleyva/agent-deck --tag NEW --force
```

Clone:

```sh
git pull
cargo install --path . --force   # or: cargo build --release
```

Your Rex or WezTerm config does not change.

## Uninstall

Remove the link you made (`~/.config/rex/agent-deck` or
`~/.config/wezterm/agent-deck`) and the `require` lines from your terminal
config. Then remove the binary, the way you installed it:

```sh
brew uninstall agent-deck      # Homebrew
cargo uninstall agent-deck     # cargo install, or cargo install --path .
```

For the tarball, delete the binary you moved onto your `PATH` and the unpacked
folder. Then remove the files agent-deck wrote:

```sh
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

**The pane says the binary was not found.** Install it as shown above, or set
the `bin` option. Rex and WezTerm started from the Dock or Finder often have a
short `PATH` without Homebrew's folder. The modules try `/opt/homebrew/bin`
anyway, but if you installed somewhere else, or want to be sure, give the full
path:

```lua
bin = "/opt/homebrew/bin/agent-deck"
```

**The popup closes at once.** Run `agent-deck pick` in a normal terminal to see
the error. A bad `--config` path is reported as "cannot read agents file".

**The OpenCode sessions are missing, or copying one fails.** Check that
`sqlite3` is on your `PATH` and that the OpenCode database exists at the path
above.

**Nothing is copied.** The browser says whether `pbcopy` worked. If it did not,
it still asks the terminal to copy, and whether that worked cannot be seen.

## Stability

From 1.0.0, agent-deck follows [semantic versioning](https://semver.org). Only
the command line and the Lua option names are covered, not the Rust library.

Covered, so a change to any of these needs a new major version:

- The subcommands and flags: `pick [--config <path>]`, `sessions`,
  `handoff [--agent claude|opencode|pi] [session-id | transcript-file]`,
  `export SESSION-ID | --directory DIRECTORY`, and `--version`.
- The exit codes below.
- The agents file grammar, `Name|bin[,alt]|url[|description[|args hint]]`.
- The file locations: the agents file, the remembered agent and the OpenCode
  transcript cache, under the XDG folders as described above.
- The shape of the OpenCode export file.
- The handoff prompt, `Read <path> for context on the previous task.`
- The option names of the Rex and WezTerm modules.

Not covered, and may change in a minor or patch release:

- The keys and layout of the picker and the session browser.
- The wording of messages.
- The formats agent-deck reads from other tools: the Claude Code, Pi and
  OpenCode transcripts and the OpenCode database schema.
- Clipboard behaviour.
- The Rust library. The crate exposes modules such as `clipboard`, `naming`
  and `tui`, but they exist for the binary and its tests. Nothing in the
  library is a public interface, and `publish = false` keeps it off crates.io.

### Exit codes

- `0`: success, or `--help` or `--version`. `handoff` also exits 0 when the
  clipboard copy fails, because the prompt is still printed.
- `1`: every error, such as bad arguments, an unreadable agents file, no
  session found, `sqlite3` missing or a failed terminal setup. Also `ctrl+c`
  or a SIGINT, SIGTERM or SIGHUP in `pick` and `sessions`.

`agent-deck pick` replaces itself with the agent when you launch one, so the
exit code then is the agent's own.

### Colors

`NO_COLOR` set to any non-empty value turns colors off in `pick` and
`sessions`, and the selected row is drawn in reverse video instead. An empty
value is the same as unset. `COLORTERM=truecolor` or `24bit` gives `pick` a
24-bit logo; anything else uses 256 colors.

### Known rough edges

- The exit codes of the two screens differ. `q` or `esc` in `sessions` exits 0
  but `ctrl+c` exits 1, and `pick` has no key that exits 0, only `ctrl+c`,
  which exits 1.
- The remembered agent is stored by its display name. If you rename an agent in
  your agents file, the picker forgets it and starts on the first row, without
  a message.
- `handoff` does not say when the clipboard copy failed. It prints the prompt
  and exits 0, and only a successful copy writes `(copied to the clipboard)` to
  stderr.
- `handoff` reports a missing `.jsonl` path as `not a session id`.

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
