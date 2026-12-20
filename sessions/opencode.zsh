# The OpenCode reader for session-browser: where OpenCode (https://opencode.ai)
# keeps its sessions, and how to read a title, a directory and the latest
# messages from one.
#
# Sourced by bin/session-browser. It only defines functions and constants, and
# provides the same names as sessions/claude.zsh, which lists them. Its REF is
# the id of the session, because OpenCode keeps sessions in a SQLite database,
# not in files.
#
# The database is ${OPENCODE_DB:-${XDG_DATA_HOME:-$HOME/.local/share}/opencode/opencode.db}.
# bin/opencode-export has the same rule. It is opened read-only and never
# written. Every function needs sqlite3, and the ones that read a session need
# jq. Without them, or without the database, the agent just has no sessions.
#
# A session's project is the directory it ran in. Subagent sessions have a
# parent_id and are not listed. The text of an assistant message is in its text
# parts, so reasoning and tool parts are left out of a preview.

opencode_browser_title="OpenCode Sessions"

# Run the SQL $1 against the database, as JSON. Prints nothing and fails when
# sqlite3 or the database is missing.
opencode_query() {
  local database=${OPENCODE_DB:-${XDG_DATA_HOME:-$HOME/.local/share}/opencode/opencode.db}
  (( $+commands[sqlite3] )) && [[ -f $database ]] || return 1
  sqlite3 -readonly -json $database $1 2>/dev/null
}

# Add the top-level sessions, newest first, from one query. The row for a
# session is a tab-separated line, with its tabs and newlines escaped by jq.
opencode_load_sessions() {
  local line id directory stamp rows
  (( $+commands[jq] )) || return 0

  rows=$(opencode_query 'select id, directory, time_updated / 1000 as seconds
    from session_v2 where parent_id is null order by time_updated desc' |
    jq -r '.[] | [.id, .directory, .seconds] | @tsv' 2>/dev/null) || return 0
  for line in ${(f)rows}; do
    id=${line%%$'\t'*}
    directory=${${line#*$'\t'}%$'\t'*}
    stamp=${line##*$'\t'}
    add_session opencode $directory $id $id $stamp
  done
}

# Print the project key for a directory, which is the directory itself. A
# directory with a tab or newline in its name is listed with it escaped, as
# \t or \n, so it is not found as the current one.
opencode_project_folder_for() {
  print -r -- $1
}

# Print the title of session $1. Prints nothing when it has none, or when the id
# is not a plain one, because it goes into the SQL.
opencode_read_session_title() {
  [[ $1 =~ ^[A-Za-z0-9_-]+$ ]] || return 0
  opencode_query "select title from session_v2 where id = '$1'" |
    jq -r '.[0].title // empty' 2>/dev/null
}

# Print the directory session $1 ran in.
opencode_read_project_directory() {
  [[ $1 =~ ^[A-Za-z0-9_-]+$ ]] || return 0
  opencode_query "select directory from session_v2 where id = '$1'" |
    jq -r '.[0].directory // empty' 2>/dev/null
}

# Print the last $2 messages of session $1: the ones you typed, and the text of
# what OpenCode answered, as "you: ..." and "ai: ..." lines. Whitespace,
# including newlines, becomes a single space so a message is one line.
opencode_read_latest_messages() {
  [[ $1 =~ ^[A-Za-z0-9_-]+$ ]] || return 0
  opencode_query "select m.type as role,
    case m.type
      when 'user' then json_extract(m.data, '\$.text')
      else (select group_concat(json_extract(data, '\$.text'), ' ')
        from (select data from session_part
          where message_id = m.id and type = 'text' order by ordinal))
    end as text
    from session_message m
    where m.session_id = '$1' and m.type in ('user', 'assistant')
    order by m.seq desc limit $(( $2 + 0 ))" |
    jq -r 'reverse | .[] | select((.text // "") | test("\\S"))
           | (if .role == "user" then "you: " else "ai: " end)
             + (.text | gsub("\\s+"; " "))' 2>/dev/null
}

# Print the path of a transcript of session $1, written by bin/opencode-export.
opencode_transcript() {
  ${handoff_script:h}/opencode-export $1
}
