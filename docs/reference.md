# Reference

Every key, command and guarantee. For setup, start with the
[README](../README.md).

## Picker keys

While browsing:

| Key                         | Action                                              |
| --------------------------- | --------------------------------------------------- |
| `j` / `k` or the arrow keys | Move the selection                                  |
| `enter`                     | Launch the selected agent                           |
| `1` to `9`                  | Launch the Nth installed agent (the first nine)     |
| `ctrl+e`                    | Ask for arguments, then launch                      |
| `/`                         | Start filtering                                     |
| any other letter            | Start filtering with that letter (`j` and `k` move) |
| `?` or `tab`                | Show or hide the "Not installed" list               |
| `ctrl+c`                    | Quit                                                |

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

## Agents file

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

The file that ships with agent-deck is [agents.conf](../agents.conf). When you
run `agent-deck pick` yourself, it reads `~/.config/agent-deck/agents.conf` (or
`$XDG_CONFIG_HOME/agent-deck/agents.conf`) if that file exists, and the built-in
list otherwise. `agent-deck pick --config <path>` reads that file instead.

The Rex and WezTerm modules pass `--config` only when you set the `agents`
option, so by default they read `~/.config/agent-deck/agents.conf` if it exists
and the built-in list otherwise, the same as running `agent-deck pick` yourself.

The agent you launched last is remembered in `~/.local/state/agent-deck/last`
(or under `$XDG_STATE_HOME`).

## Hand off a session

Open the browser with its chord (see
[Default keys](../README.md#default-keys)), or run `agent-deck sessions`. It
lists Claude Code, OpenCode and Pi sessions, grouped by agent and project, with
the project of the current directory first. Each session shows its title, or its
id if it has none.

| Key                         | Action                                        |
| --------------------------- | --------------------------------------------- |
| `j` / `k` or the arrow keys | Move the selection                            |
| `g` / `G`                   | Jump to the first or last session             |
| `space`                     | Show or hide a preview of the latest messages |
| `enter`                     | Copy the handoff prompt                       |
| `q` or `esc`                | Quit (`esc` first closes the preview)         |
| `ctrl+c`                    | Quit                                          |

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
