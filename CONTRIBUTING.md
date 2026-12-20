# Contributing

Thanks for wanting to help. This project is small, and the most useful help
right now is session support for more agents.

## Where help is needed

The launcher itself already lists many agents in [`agents.conf`](agents.conf).
What is agent-specific is reading an agent's past sessions. Claude Code and Pi
have a reader, [`sessions/claude.zsh`](sessions/claude.zsh) and
[`sessions/pi.zsh`](sessions/pi.zsh), which
[`bin/session-browser`](bin/session-browser) loads together, one section each, and
[`bin/handoff`](bin/handoff) has its own lookup for each.

| Agent       | Session support | Who                 |
|-------------|-----------------|---------------------|
| Claude Code | Done            | maintainer          |
| Pi          | Done            | maintainer          |
| OpenCode    | In progress     | maintainer          |
| Any other   | Help wanted     | open an issue first |

Please don't start on OpenCode. For any other agent, open an issue
saying which one you'll take, so two people don't build the same thing.

## Other ideas are welcome

Ideas beyond agent support are welcome too, for as long as they fit the
project: a launcher and session tools for terminal coding agents, running in
Rex. If you're unsure whether something fits, open an issue and ask before you
write code.

## Adding session support for an agent

Use the Claude Code reader, [`sessions/claude.zsh`](sessions/claude.zsh), as
the reference. For a new agent, work out:

1. Where its session files live, and how to find the ones for a directory.
2. How a session's title and latest messages can be read from them.
3. What prompt lets another agent pick the task up from that session.

Then add:

- `sessions/<agent>.zsh`, a reader that provides the same names as the Claude
  Code one, each starting with the agent's name because every reader is sourced
  together. Its header lists them:
  - `<agent>_agent_name`, `<agent>_browser_title` and
    `<agent>_default_projects_directory`
  - `<agent>_session_id`, which `session-browser` calls for every
    `<folder>/*.jsonl` file it finds
  - `<agent>_project_folder_for`, `<agent>_read_session_title`,
    `<agent>_read_project_directory` and `<agent>_read_latest_messages`
- A short section in the README, like the one for Claude Code, naming the
  folder the sessions are read from and what the prompt contains.

- `bin/session-browser` picks up every `sessions/<agent>.zsh` by name, in
  alphabetical order. Allow it in `bin/handoff` too.
- `bin/handoff` is a bash script and can't use a zsh reader, so it has its own
  copy of the rule that turns a directory into the agent's project folder, and
  of how a session id maps to a file. Add yours next to the Claude Code and Pi
  ones, and keep the two copies in step.

Showing the sessions of several agents in one browser is still open, so describe
how you would do it in your issue.

## Project layout

| Path                     | What it is                                        |
|--------------------------|---------------------------------------------------|
| `bin/agent-picker`       | the agent list, in a popup or a pane on the right |
| `bin/session-browser`    | the session list, in a pane on the left           |
| `bin/handoff`            | prints and copies the prompt for a session        |
| `bin/install.sh`         | picks the installer for this OS                   |
| `lib/install/core.sh`    | the install steps that every OS shares            |
| `lib/install/mac.sh`     | the macOS installer and its table of agents       |
| `lib/install/linux.sh`   | the Linux installer and its table of agents       |
| `lib/login-path.sh`      | asks your shell for its `PATH`, for the launcher  |
| `tests/test-login-path.sh` | checks that lookup; CI runs it on Linux and macOS |
| `tests/run.sh`           | runs every `tests/test-*.sh`; CI calls this       |
| `lib/tui.zsh`            | `read_key` and `key_hint`, for both terminal UIs  |
| `sessions/claude.zsh`    | the Claude Code reader for `session-browser`      |
| `sessions/pi.zsh`        | the Pi reader for `session-browser`               |
| `agents.conf`            | the agents the picker lists                       |
| `init.lua`               | the Rex plugin: the keys and the panes they open  |

The scripts in `bin/` find the other files from their own path, so they work
from any directory. The installers and `handoff` are bash 3.2, which macOS
ships, and the terminal UIs are zsh.

Nothing is copied out of a session. The prompt only points at the transcript on
the user's machine, so keep it that way.

## Development setup

After cloning, enable the pre-commit hook, which validates `init.lua` with
`rex config check`:

```sh
git config core.hooksPath .githooks
```

The scripts run on macOS and Linux, so please don't use tools that exist on
only one of them without a fallback.

## Submitting changes

- Make one addition per pull request.
- Name the branch and the pull request `add-<addition>`, for example
  `add-claude-code-session-browser` or `add-pi-session-browser`.
- Say in the description how you tried it and on which system.
- Update the README when behavior or keys change.

## Reporting bugs

[Open an issue](https://github.com/ryanjayleyva/rex-agent-launcher/issues) with
what you ran, what you expected, and what happened.
