#!/usr/bin/env bash
# Install a coding agent from agents.conf, using the installer for this OS.
#
# Usage: install.sh <binary> --options        list the ways to install it here
#        install.sh <binary> --method <name>  install it with one of them
#
# <binary> is the first binary in agents.conf, such as claude or opencode.
# --options prints one "method|command" line per way, such as
# "curl|curl -fsSL https://claude.ai/install.sh | bash". The methods are brew,
# curl, and npm, and which ones appear depends on the OS and on what is
# installed.
#
# This script only picks the installer: mac.sh, linux.sh, or windows.sh, in
# lib/install of this repository. Exit statuses:
#   1  unknown agent (from the installer)
#   2  the agent has no automated install here (from the installer)
#   3  this OS has no installer yet, so the caller should open the docs page

set -euo pipefail

# Print the name used in the installer's file name for this OS, or fail when the
# OS is not supported.
detect_os() {
  case "$(uname -s)" in
  Darwin) echo mac ;;
  Linux) echo linux ;;
  MINGW* | MSYS* | CYGWIN*) echo windows ;;
  *) return 1 ;;
  esac
}

# Print the path of a file with every symlink to it followed, so a symlink to
# this script still finds lib/install next to the real one. readlink -f would do
# it, but older macOS does not have it.
real_path_of() {
  local path=$1
  local target

  while [[ -L $path ]]; do
    target=$(readlink "$path")
    # A relative target is relative to the folder the link is in.
    if [[ $target == /* ]]; then
      path=$target
    else
      path=$(dirname "$path")/$target
    fi
  done
  echo "$path"
}

if ! operating_system=$(detect_os); then
  echo "install.sh: unsupported OS: $(uname -s)" >&2
  exit 3
fi

script_directory=$(cd "$(dirname "$(real_path_of "${BASH_SOURCE[0]}")")" && pwd)
installer=$script_directory/../lib/install/$operating_system.sh

if [[ ! -x $installer ]]; then
  echo "install.sh: no installer for $operating_system yet" >&2
  exit 3
fi

exec "$installer" "$@"
