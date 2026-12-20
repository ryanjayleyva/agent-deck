# rex-agent-launcher

![Rex agent launcher](assets/rex-agent-launcher-preview.png)

Step-by-step setup: [I Built a Rex Launcher for Terminal Coding Agents](https://rjleyva.com/posts/rex/i-built-a-rex-launcher-for-terminal-coding-agents/)

A launcher for [Rex](https://www.superlogical.com/rex/docs) that starts the
terminal coding agent you prefer with one keypress, and hands your work from one
agent to another without starting over. Hit a usage limit or want a second
opinion? Browse your sessions `ctrl+a>shift+[`, press `enter`, and paste the
prompt it copies into any other agent. It reads the earlier transcript and
picks up the task where the last agent stopped.

The picker opens as a popup or as a pane beside your work, filters by name, and
starts the agent in the focused pane's directory. It remembers your last pick
and can pass extra arguments such as `--resume`. 21 agents are supported out of
the box, with a menu to install the ones you don't have yet, and you can add
your own with one line in `agents.conf`.

Runs on macOS and Linux. Requires `zsh` (`apt install zsh`, `dnf install zsh`,
or `pacman -S zsh` on Linux).

The launcher hasn't been tried by hand on a Linux machine. Please
[open an issue][issues] if something is off.

## Features

- Hand a session to any other agent: browse your sessions in a pane on the
  left, preview one, and copy a prompt that points the next agent at it. See
  [Hand off a session to another agent](#hand-off-a-session-to-another-agent).
- Installed agents are listed first. The rest sit in a collapsed "Not installed"
  group.
- Install a missing agent from the picker with Homebrew, curl, or npm.
- Type to filter the list by name.
- The agent you launched last is preselected and tagged `(Last used)`.
- Add your own agents in [`agents.conf`](agents.conf), one line each.

## Get started

Clone the repo into your Rex config directory, add one line to
`~/.config/rex/init.lua`, and reload:

```bash
git clone https://github.com/ryanjayleyva/rex-agent-launcher \
  ~/.config/rex/rex-agent-launcher
```

```lua
require("rex-agent-launcher").setup()
```

```bash
rex config check
rex config reload
```

Press `ctrl+a>shift+y` for the popup or `ctrl+a>shift+u` for the pane, pick an
agent and press `enter`. `ctrl+a>x` closes either one.

If an agent shows as "Not installed" but it is, check that `which <agent>` works
in a fresh terminal. The launcher reads your shell's `PATH`, including
`~/.zshrc`.

## Change the keys

The launcher binds four keys. Each is an option you pass to `setup()`:

| Option         | Default          | Opens                   | Action              |
| -------------- | ---------------- | ----------------------- | ------------------- |
| `popup_key`    | `ctrl+a>shift+y` | picker as a popup       | `launch_agent`      |
| `pane_key`     | `ctrl+a>shift+u` | picker in a right pane  | `launch_agent_pane` |
| `sessions_key` | `ctrl+a>shift+[` | session browser         | `browse_sessions`   |
| `close_key`    | `ctrl+a>x`       | closes the focused pane | `pane.close`        |

Pass any of them to `setup()` to change it, or `false` to skip the binding and
use your own `rex.bind` with the action from the table:

```lua
require("rex-agent-launcher").setup({
  popup_key = "ctrl+space>a",
  close_key = false,
})
rex.bind("ctrl+b>x", "pane.close")
```

`ratio` sets the share of the width the existing pane keeps when the picker or
the session browser opens beside it (0 to 1, default `0.65`):

```lua
require("rex-agent-launcher").setup({ ratio = 0.4 })
```

> [!NOTE]
> `key` was renamed to `popup_key` to describe it better. `key` keeps working
> through February 2027 and is removed in March 2027. If your `init.lua` still
> sets `key`, rename it to `popup_key` before then, or the popup will fall back
> to the default `ctrl+a>shift+y`.

## Picker keys

| Key             | Action                                          |
| --------------- | ----------------------------------------------- |
| `j` / `k`       | move down / up (arrow keys work too)            |
| `enter`         | launch the agent, or choose how to install it   |
| `1`-`9`         | launch the Nth installed agent                  |
| `ctrl+e`        | launch with extra arguments, such as `--resume` |
| `?` / `tab`     | show or hide the agents that are not installed  |
| `/` or a letter | filter the agents by name                       |

Any letter except `j` and `k` starts a filter and becomes its first
character. Press `/` first to filter by a name that starts with one of those.

While you filter:

| Key           | Action                                         |
| ------------- | ---------------------------------------------- |
| any character | add to the filter (digits too)                 |
| `up` / `down` | move (`ctrl+p` / `ctrl+n` work too)            |
| `enter`       | launch the selected agent                      |
| `ctrl+e`      | launch it with extra arguments                 |
| `backspace`   | delete a character, or stop filtering if empty |
| `esc`         | clear the filter and show the full list        |

## Install an agent

Press `enter` on an agent that is not installed to open the install menu. It
lists the ways to install that agent on your OS, and always ends with its
install page. Use `j` / `k` to move, `enter` to install, and `esc` to cancel.
The install runs in the picker, and when it finishes the agent moves to the
"Installed" group, ready to launch.

| Method       | macOS                                        | Linux                                     |
| ------------ | -------------------------------------------- | ----------------------------------------- |
| Homebrew     | formulae and casks, when `brew` is installed | formulae only, when `brew` is on `PATH`   |
| curl         | the vendor's install script                  | the vendor's install script               |
| npm          | `npm install -g`, when `npm` is installed    | `npm install -g`, when `npm` is on `PATH` |
| Install page | opens the docs in your browser               | opens the docs, or prints the URL         |

- Homebrew on Linux has no casks, so the agents that macOS installs with a cask
  are curl-only there.
- Which methods appear depends on the agent. For example, Auggie installs with
  npm only, and Trae Agent only has its install page.
- Some installers change `PATH` for new shells only. If the picker says the
  agent is installed but not on `PATH`, open a new shell.

## Launch with arguments

Press `ctrl+e` on an agent to type extra arguments before it starts, for
example to resume a session. The text is split like a shell would, so quoted
values stay together. A hint line above the prompt lists the arguments that
agent accepts. Press `enter` on an empty line (or `ctrl+d`) to cancel and go
back to the list.

> [!NOTE]
> The picker starts the agent in the focused pane's directory, and a resume
> only works for sessions from that project (or other worktrees of the same
> repo). In Claude Code you can press `ctrl+a` in the `--resume` list to see
> sessions from every project, but selecting one from a different project
> doesn't resume it. Claude Code copies a `cd <dir> && claude --resume <id>`
> command to your clipboard instead, and may exit. To resume it, open the
> picker in that project's directory, or run `claude --resume <session-id>`
> with the ID. Other agents may behave differently.

Arguments go straight to the agent, so what works depends on the agent. The
agents don't share one flag, and Trae Agent can't resume at all. Run
`<agent> --help` to see what yours accepts.

| Agent        | Continue the last session | Pick a session                       | Other examples             |
| ------------ | ------------------------- | ------------------------------------ | -------------------------- |
| Aider        | `--restore-chat-history`  | none                                 | `--model <model>`          |
| Amp          | none                      | `threads continue <thread-id>`       | `--model <provider/name>`  |
| Auggie       | `--continue`              | `--resume`                           | `--model <name>`           |
| Claude Code  | `--continue`              | `--resume`                           | `--model <alias>`          |
| Cline        | none                      | `--id <session-id>`                  | `-m <model-id>`            |
| CodeBuddy    | `--continue`              | `--resume`                           | `--model <model>`          |
| Codex        | `resume --last`           | `resume`                             | `--model <name>`           |
| Copilot CLI  | `--continue`              | `--resume`                           | `--model=<model>`          |
| Crush        | `--continue`              | `--session <id>`                     | `--cwd <dir>`              |
| Cursor CLI   | `--continue`              | `--resume <chatId>`                  | `--model <model>`          |
| Droid        | `--resume`                | `--resume <sessionId>`               | `-m <id>`                  |
| Gemini CLI   | `--resume`                | `--resume <index or uuid>`           | `-m <model>`               |
| Goose        | `session --resume`        | `session --resume --session-id <id>` | `session -n <name>`        |
| Kimi Code    | `--continue`              | `--session` or `--session <id>`      | `--model <model>`          |
| Kiro CLI     | `--resume`                | `--resume-picker`                    | `--model <model>`          |
| Mistral Vibe | `--continue`              | `--resume` or `--resume <id>`        | `--agent <name>`           |
| OpenCode     | `--continue`              | `--session <id>`                     | `--model <provider/model>` |
| Pi           | `--continue`              | `--resume`                           | `--model <pattern>`        |
| Qoder CLI    | `--continue`              | `--resume [id]`                      | `-m <model>`               |
| Qwen Code    | `--continue`              | `--resume <id>`                      | `-m <model>`               |
| Trae Agent   | none                      | none                                 | `--provider <name>`        |

Notes:

- Aider replays the chat history file in the project. It isn't a session
  resume, and you can't choose a session.
- Amp's docs only show `threads continue` with a thread ID.
- Cline has no continue-last flag. Run `cline history` to list sessions.
- Codex's `resume` is a subcommand. On its own it opens a picker. Codex limits
  `--last` to the current directory unless you add `--all`.
- Goose starts sessions with the `session` subcommand, so the arguments include
  it.

This table comes from each agent's official docs and can change between
versions. The Claude Code flags were also checked against `claude --help`.

## Hand off a session to another agent

Resuming only works inside the agent that started the session. To give a
different agent the context of an earlier session, press `ctrl+a>shift+[`. It
opens a browser of your sessions in a pane on the left, the same size as the
picker's pane on the right.

```text
╭───────────────────────────────────────╮
│ Claude Sessions                       │
├─ ~/Developer/my-app (2) ──────────────┤
│ 2m   Add the session browser          │
│ 1d   fix the login redirect           │
├───────────────────────────────────────┤
│ Pi Sessions                           │
├─ ~/Developer/my-app (1) ──────────────┤
│ 2h   Fix login bug                    │
╰───────────────────────────────────────╯
```

Each agent has a section, in alphabetical order. In a section every project folder is a group, with the one for the focused
pane's directory first. Each row shows how long ago the session was last used
and its title: the one the agent gave it, or else your first message. A section
only shows up when that agent has sessions.

| Section     | Sessions are read from                                      | Title                                                      |
| ----------- | ----------------------------------------------------------- | ---------------------------------------------------------- |
| Claude Code | `~/.claude/projects` (`$CLAUDE_CONFIG_DIR/projects` if set) | the one Claude Code gave it, else your first message       |
| Pi          | `~/.pi/agent/sessions`                                      | the name you gave it with `/name`, else your first message |

Claude Code and Pi are the agents whose sessions you can browse today. Any agent
that can read a file can receive the prompt. To add another one, see
[CONTRIBUTING.md](CONTRIBUTING.md).

A Pi session is a tree in one file, so the preview also shows a branch you went
back from.

| Key         | Action                                                      |
| ----------- | ----------------------------------------------------------- |
| `j` / `k`   | move down / up (arrow keys work too)                        |
| `g` / `G`   | jump to the first / last session                            |
| `space`     | show or hide a preview of the session's latest messages     |
| `enter`     | copy the prompt below and keep the browser open             |
| `esc`       | close the preview, or close the browser when it is closed   |
| `q`         | close the browser                                           |

The prompt it copies is:

```text
Read /Users/you/.claude/projects/<project>/<session-id>.jsonl for context on the previous task.
```

For Pi the path is `/Users/you/.pi/agent/sessions/--<project>--/<timestamp>_<session-id>.jsonl`.

A green "Copied" line shows under the preview. The browser stays open, so you
can paste the prompt into any agent that can read files, for example one you
open with `ctrl+a>shift+u`, and come back for another session. Close it with
`q`.

Titles and the preview need [`jq`](https://jqlang.org). Without it the rows show
the session ID and the preview says to install it.

To change the key, see [Change the keys](#change-the-keys). The pane uses the
same `ratio` as the picker.

> [!WARNING]
> The prompt only holds the path, but the transcript it points to has everything
> that was shown in that session, including any tokens or secrets. It never
> leaves your machine unless the agent you paste it into sends it to its model.

Without Rex, [`bin/handoff`](bin/handoff) prints and copies the same prompt. It
uses the Claude Code session it runs in, or else the most recent one for the
current directory, or the session ID or `.jsonl` transcript file you pass. Add
`--agent pi` to look in Pi's sessions instead. Pi sets no session ID in its
environment, so it uses the most recent session for the current directory, or
the ID or file you pass.

## Update

```bash
git -C ~/.config/rex/rex-agent-launcher pull
rex config reload
```

## Uninstall

Remove the `require` line from `~/.config/rex/init.lua` and reload.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, where help is needed, and
how to name a pull request.

## Feedback

Found a bug or have an idea? [Open an issue][issues] or
[send a pull request][pulls].

[issues]: https://github.com/ryanjayleyva/rex-agent-launcher/issues
[pulls]: https://github.com/ryanjayleyva/rex-agent-launcher/pulls

## License

Apache License 2.0](LICENSE)
