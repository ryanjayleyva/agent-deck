# Install, update and uninstall

The short version is in the [README](../README.md#install). This page has the
details.

## Install

Pick one of these. Only the binary is needed for `agent-deck pick` and
`agent-deck sessions`; the Rex and WezTerm bindings also need the Lua folder,
which the Homebrew, tarball and clone routes provide.

**Homebrew** (arm64 Mac only).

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
given in the [reference](reference.md#hand-off-a-session).

**Nothing is copied.** The browser says whether `pbcopy` worked. If it did not,
it still asks the terminal to copy, and whether that worked cannot be seen.
