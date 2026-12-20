#!/usr/bin/env bash
# Install a coding agent from agents.conf on Linux, with Homebrew, curl, or npm.
#
# Usage: linux.sh <binary> --options        list "method|command" lines
#        linux.sh <binary> --method <name>  install with brew, curl, or npm
#
# <binary> is the first binary in agents.conf, such as claude or opencode.
# Run it through install.sh, which picks the script for the OS. Exit statuses:
#   1  unknown agent, or a method this agent does not offer
#   2  the agent has no automated install
#
# Homebrew on Linux has formulae but no casks, so an agent that macOS installs
# with a cask is installed here with curl. The names below were checked against
# Homebrew, npm, and each vendor's installer on 2026-11-30. Don't guess Homebrew
# names.

set -euo pipefail

# The name messages start with: the file name, as in the usage text above.
installer_name=linux.sh

# Print "brew formula|curl installer url|npm package" for an agent, or fail when
# the agent is unknown. A part that is empty means the agent is not offered that
# way.
install_sources_for() {
  local binary=$1

  case $binary in
  claude) echo "|https://claude.ai/install.sh|" ;;
  opencode) echo "opencode|https://opencode.ai/install|" ;;
  pi) echo "pi-coding-agent|https://pi.dev/install.sh|" ;;
  *) return 1 ;;
  esac
}

# Print the path of a new temporary file for a downloaded installer. GNU mktemp
# needs the X's, and without them it fails on Linux.
make_temporary_file() {
  mktemp "${TMPDIR:-/tmp}/install-agent.XXXXXX"
}

# The rest of the installer is the same on every OS.
script_directory=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source-path=SCRIPTDIR source=core.sh
source "$script_directory/core.sh"

run_installer "$@"
