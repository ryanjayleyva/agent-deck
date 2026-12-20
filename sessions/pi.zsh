# The Pi reader for session-browser: where Pi (https://pi.dev) keeps its
# sessions, and how to read a title, a directory and the latest messages from
# one.
#
# Sourced by bin/session-browser. It only defines functions and constants, and
# provides the same names as sessions/claude.zsh, which lists them. Its REF is
# the path of the session's file.
#
# Pi keeps one folder per project in ~/.pi/agent/sessions, named after the
# directory as --<path>--, with one JSONL file per session in it, named
# <timestamp>_<session-id>.jsonl. The first line is a header with the session's
# "cwd". Every other line is an entry with an "id" and a "parentId", because a
# session is a tree: going back to an earlier message and continuing from it
# adds a branch to the same file. These functions read the file in order, so a
# branch you left shows up in a preview like any other.
# pi_read_session_title and pi_read_latest_messages need jq, and
# session-browser only calls them when it is installed.

pi_browser_title="Pi Sessions"

# Add the sessions in ~/.pi/agent/sessions, newest first. The id is what follows
# the timestamp in <timestamp>_<session-id>.jsonl.
pi_load_sessions() {
  local file stamp

  # (N.om): no error when nothing matches, plain files only, newest first.
  for file in $HOME/.pi/agent/sessions/*/*.jsonl(N.om); do
    zstat -A stamp +mtime $file
    add_session pi ${file:h:t} $file ${${${file:t:r}#*_}//[[:cntrl:]]/ } $stamp[1]
  done
}

# Print the name of the folder Pi keeps a directory's sessions in: the path
# without its leading separator, with every "/", "\" and ":" replaced by a dash,
# between two pairs of dashes. So /Users/me/my.app becomes --Users-me-my.app--.
pi_project_folder_for() {
  local directory=${1#[/\\]}
  print -r -- "--${directory//[\/\\:]/-}--"
}

# Print the name you gave the session in file $1 with /name, which is the last
# one. Prints nothing when it has none, or when the name was cleared.
pi_read_session_name() {
  local line=$(grep -E '"type": ?"session_info"' $1 | tail -n 1)
  [[ -n $line ]] || return 0
  print -r -- $line | jq -r '.name // empty' 2>/dev/null
}

# Print the first message you typed in the session in file $1. Its content is a
# string, or a list of blocks of which the text ones are the message. Only the
# first few candidates are read, so a long session is not.
pi_read_first_prompt() {
  grep -E '"role": ?"user"' $1 | head -n 20 |
    jq -r 'select(.type == "message" and .message.role == "user")
           | .message.content
           | if type == "string" then .
             else [.[]? | select(.type == "text") | .text] | join(" ") end
           | gsub("\\s+"; " ") | select(length > 0)' 2>/dev/null |
    head -n 1
}

# Print the title of the session in file $1: the name you gave it, else the
# first message you typed. Prints nothing when it has neither.
pi_read_session_title() {
  local title=$(pi_read_session_name $1)
  [[ -n $title ]] || title=$(pi_read_first_prompt $1)
  print -r -- $title
}

# Print the directory the session in file $1 ran in, from the "cwd" in its
# header. The folder name alone can't be turned back into a path, because a
# dash in it may have been a slash, a colon or a dash.
pi_read_project_directory() {
  local line dir
  line=$(head -n 1 $1 | grep -o -E '"cwd": ?"[^"]*"')
  dir=${line#*:}
  dir=${${dir# }#\"}
  dir=${dir%\"}
  print -r -- $dir
}

# Print the last $2 messages of the session in file $1: the ones you typed, and
# the text of what Pi answered, as "you: ..." and "ai: ..." lines. Whitespace,
# including newlines, becomes a single space so a message is one line. Each line
# of the file is parsed alone, so a damaged one costs only itself.
pi_read_latest_messages() {
  jq -rR '
    def flat: gsub("\\s+"; " ");
    def blocks: [.[]? | select(.type == "text") | .text] | join(" ");
    fromjson? | select(.type == "message") | .message
    | ((select(.role == "user")
        | (.content | if type == "string" then . else blocks end)
        | select(length > 0) | "you: " + flat),
       (select(.role == "assistant")
        | .content[]? | select(.type == "text") | "ai: " + (.text | flat)))
  ' $1 2>/dev/null | tail -n $2
}

# Print the transcript of the session in file $1, which is the file itself.
pi_transcript() {
  print -r -- $1
}
