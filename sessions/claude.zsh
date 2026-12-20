# The Claude Code reader for session-browser: where Claude Code keeps its
# sessions, and how to read a title, a directory and the latest messages from
# one.
#
# Sourced by bin/session-browser, next to the other readers, so every name here
# starts with the agent's name. It only defines functions and constants. A reader
# for another agent provides the same names with its own prefix:
#   <agent>_browser_title              the heading of its section of the browser
#   <agent>_load_sessions              call add_session for each session, newest
#                                      first, and quietly none when it has none
#   <agent>_project_folder_for DIR     print the project key for a directory
#   <agent>_read_session_title REF     print the title of a session, or nothing
#   <agent>_read_project_directory REF print the directory a session ran in
#   <agent>_read_latest_messages REF N print the last N messages of a session
#   <agent>_transcript REF             print the path of a .jsonl transcript for
#                                      handoff
# REF is what <agent>_load_sessions gave add_session to stand for the session:
# for Claude Code the path of its transcript.
#
# Claude Code keeps one folder per project in $CLAUDE_CONFIG_DIR/projects, or
# ~/.claude/projects, with one JSONL transcript per session in it.
# claude_read_session_title and claude_read_latest_messages need jq, and
# session-browser only calls them when it is installed.

claude_browser_title="Claude Sessions"

# Add the sessions in the projects folder, newest first. Subagent transcripts
# live deeper, in a folder named after their session, so they are not listed.
claude_load_sessions() {
  local directory=${CLAUDE_CONFIG_DIR:-$HOME/.claude}/projects
  local file stamp

  # (N.om): no error when nothing matches, plain files only, newest first.
  for file in $directory/*/*.jsonl(N.om); do
    zstat -A stamp +mtime $file
    add_session claude ${file:h:t} $file ${${file:t:r}//[[:cntrl:]]/ } $stamp[1]
  done
}

# Print the name of the folder Claude Code keeps a directory's sessions in. It
# is the directory with every character that is not a letter or digit replaced
# by a dash. handoff has the same rule in project_directory_for.
claude_project_folder_for() {
  print -r -- ${1//[^a-zA-Z0-9]/-}
}

# Print the last title Claude Code gave the session in file $1, which is the
# current one. Prints nothing when it has none.
claude_read_ai_title() {
  local line=$(grep -E '"type": ?"ai-title"' $1 | tail -n 1)
  [[ -n $line ]] || return 0
  print -r -- $line | jq -r '.aiTitle // empty' 2>/dev/null
}

# Print the first message you typed in the session in file $1. A message you
# typed has a string for its content, and a tool result has a list. Only the
# first few candidates are read, so a long session is not.
claude_read_first_prompt() {
  grep -E '"kind": ?"human"' $1 | head -n 20 |
    jq -r 'select((.message.content | type) == "string") | .message.content' \
      2>/dev/null |
    head -n 1
}

# Print the title of the session in file $1: the one Claude Code gave it, else
# the first message you typed. Prints nothing when it has neither.
claude_read_session_title() {
  local title=$(claude_read_ai_title $1)
  [[ -n $title ]] || title=$(claude_read_first_prompt $1)
  print -r -- $title
}

# Print the directory the session in file $1 ran in, from its first "cwd". The
# folder name alone can't be turned back into a path: dashes in it may have
# been slashes, dots, or dashes.
claude_read_project_directory() {
  local line dir
  line=$(grep -m 1 -o -E '"cwd": ?"[^"]*"' $1)
  dir=${line#*:}
  dir=${${dir# }#\"}
  dir=${dir%\"}
  print -r -- $dir
}

# Print the last $2 messages of the session in file $1: the ones you typed, and
# the text of what Claude answered, as "you: ..." and "ai: ..." lines.
# Whitespace, including newlines, becomes a single space so a message is one
# line. Each line of the transcript is parsed alone, so a damaged one costs
# only itself.
claude_read_latest_messages() {
  jq -rR '
    def flat: gsub("\\s+"; " ");
    fromjson? | (select(.type == "user" and .origin.kind == "human"
                        and ((.message.content | type) == "string"))
                  | "you: " + (.message.content | flat)),
                (select(.type == "assistant")
                  | .message.content[]? | select(.type == "text")
                  | "ai: " + (.text | flat))
  ' $1 2>/dev/null | tail -n $2
}

# Print the transcript of the session in file $1, which is the file itself.
claude_transcript() {
  print -r -- $1
}
