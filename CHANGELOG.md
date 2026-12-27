# Changelog

All notable changes to this project are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Changed

- The picker banner reads "agent-deck" (was "Rex Agent Launcher").

## [1.0.0] - 2026-12-26

This is the first Rust release. It replaces the zsh launcher that was called
rex-agent-launcher. The shell version is frozen at the `shell-final` tag, and
the `v0.x` tags are the shell version. Several changes below break a v0.2.0
setup, so read Changed and Removed before you upgrade, then follow
"Migrating from v0.2.0" at the end of this section.

### Added

- One `agent-deck` binary with four commands: `pick`, `sessions`, `handoff` and
  `export`. v0.2.0 had separate `agent-picker`, `session-browser` and `handoff`
  scripts.
- `agent-deck --version` and `-V`, and `--help` or `-h` for the program and for
  each command.
- OpenCode and Pi sessions. `agent-deck sessions` lists Claude Code, OpenCode
  and Pi sessions together, grouped by project. `handoff` takes
  `--agent claude|opencode|pi` and defaults to Claude Code.
- `agent-deck export` writes an OpenCode session to
  `~/.cache/agent-deck/opencode/<id>.jsonl` (or under `XDG_CACHE_HOME`) so that
  `handoff` can point another agent at it. It reads the OpenCode database with
  the `sqlite3` command, which macOS includes.
- A WezTerm integration, `integrations/wezterm.lua`, with the same chords as
  the Rex one.
- The `bin` option for the Rex and WezTerm modules. Without it, they look for
  `agent-deck` on `PATH`, then in `/opt/homebrew/bin`, then in
  `~/.cargo/bin`, then next to the module, then in `target/release`. If none is
  found, the pane says so and waits for Enter instead of closing.
- `pick` asks your login shell for its `PATH`, with a 3 second limit, so a
  `PATH` set in `~/.zshrc` or `~/.bashrc` is found when you run it from any
  terminal.
- The `close_key` option, which binds `ctrl+a x` to close the pane by default.
  Set it to `false` to skip it.
- `COLORTERM=truecolor` gives `pick` a 24-bit logo.

### Changed

- Breaking, Rex users: the module is now `integrations/rex.lua`. Link the
  repository as `~/.config/rex/agent-deck` and call
  `require("agent-deck.integrations.rex").setup()`. The old
  `require("rex-agent-launcher")` no longer works.
- Breaking, Rex users: the default chords moved. The popup is `ctrl+a>shift+3`
  (was `shift+y`), the right pane is `ctrl+a>shift+2` (was `shift+u`), and the
  session browser is `ctrl+a>shift+1` (was `shift+[`). The old chords do
  nothing.
- Breaking, Rex users with their own `ctrl+a>x` binding for `pane.close`: the
  module now binds it too. Set `close_key = false` to avoid the duplicate.
- Breaking, anyone who edited the cloned `agents.conf`: Rex and WezTerm no
  longer pass the repository's `agents.conf`. Without the `agents` option, the
  binary reads `~/.config/agent-deck/agents.conf` if it exists and otherwise
  uses its built-in list. Set `agents = "/path/to/agents.conf"` or move your
  file to that path.
- Breaking, everyone: the remembered agent is now stored in
  `~/.local/state/agent-deck/last` (was
  `~/.local/state/rex-agent-launcher/last`). It is not migrated, so the first
  picker after the upgrade has no agent preselected.
- Breaking, Linux users: agent-deck runs on macOS only. It uses `/bin/stty` and
  `pbcopy`. Building needs Rust 1.88 or newer. zsh and `jq` are no longer
  needed. v0.2.0 stays the release for Linux.
- The session browser opens at the far left of the window and the picker at the
  far right, whichever pane has focus. The Rex action is titled
  "Browse Sessions" (was "Browse Claude Code Sessions").
- The picker no longer shows a "(Last used)" tag. It still preselects the agent
  you launched last.
- The Rex and WezTerm docs moved to `docs/integration/` and the Lua modules to
  `integrations/`.

### Removed

- Breaking: the Rex `key` option. `setup({ key = ... })`, including
  `key = false`, now fails with an error that names `popup_key`. Use
  `popup_key`.
- Breaking: the root `init.lua`. It is deleted with no forwarding shim.
- Breaking: the install menu in the picker and its installers (Homebrew, curl
  and npm). Selecting an agent that is not installed does nothing, and
  `agent-deck install` is not a command. agent-deck does not install agents.
  The url field of an `agents.conf` line is still required but nothing shows or
  opens it.
- Breaking: 18 of the 21 agents in the default `agents.conf`. Only Claude Code,
  OpenCode and Pi remain. The removed ones were Aider, Amp, Auggie, Cline,
  CodeBuddy, Codex, Copilot CLI, Crush, Cursor CLI, Droid, Gemini CLI, Goose,
  Kimi Code, Kiro CLI, Mistral Vibe, Qoder CLI, Qwen Code and Trae Agent. To
  keep one, add its line from the v0.2.0 `agents.conf` to your own agents file.
- The shell scripts (`bin/`, `lib/`, `sessions/`), the shell tests, the Linux
  CI job and `CONTRIBUTING.md`. The shell launcher stays available at the
  `shell-final` tag.
- Clipboard tools other than `pbcopy`. The session browser still asks the
  terminal to copy with an OSC 52 sequence.

### Fixed

- The remembered agent is written through a temporary file and a rename, and
  never through a symlink. The v0.2.0 script followed symlinks.
- `handoff` refuses a transcript path that has control characters in it.
- Transcript lines over 1 MiB are capped.
- Only absolute `PATH` entries are searched for commands, so nothing is run from
  the current directory.
- The session list redraws when the terminal is resized.
- Clearer errors when an agent is no longer installed, when copying fails and
  when the terminal cannot be set up.
- The Rex and WezTerm modules refuse to load when they cannot find the
  repository folder, instead of guessing.

### Migrating from v0.2.0

1. Rex: link the repository as `~/.config/rex/agent-deck`, then change the
   `require` line in your Rex `init.lua` to
   `require("agent-deck.integrations.rex").setup()`.
2. If you set `key`, rename it to `popup_key`. If you already bind `ctrl+a>x`
   to `pane.close`, set `close_key = false`.
3. Relearn the chords: `shift+1` for the session browser, `shift+2` for the
   right pane and `shift+3` for the popup.
4. If you edited `agents.conf` in the clone, set the `agents` option to that
   file or move it to `~/.config/agent-deck/agents.conf`.
5. Delete `~/.local/state/rex-agent-launcher` by hand. agent-deck does not read
   it.
6. On Linux, or if you need an agent that was removed from the default list,
   stay on v0.2.0.

Earlier releases, v0.1.0 to v0.2.0, are the shell version and are tagged
`v0.x`. The last shell commit is tagged `shell-final`.
