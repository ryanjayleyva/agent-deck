# shellcheck shell=bash
# shellcheck disable=SC2154  # installer_name is set by mac.sh/linux.sh, which source this
# The part of installing an agent that is the same on every OS: check the
# arguments, find the ways this agent can be installed here, then list them or
# run one.
#
# Sourced by lib/install/mac.sh and lib/install/linux.sh, which set
# installer_name and define install_sources_for and make_temporary_file before
# they call run_installer. It only defines functions.
#
# install_command_for and run_install read $brew_package and $curl_url, which
# run_installer sets for the agent.

# Print the usage text from the header comment of the script that was run.
print_usage() {
  sed -n '2,/^[^#]/{/^#/s/^# \{0,1\}//p;}' "$0"
}

# Print the command that installs the agent with a method, as shown to the user.
# Only the macOS table has casks, so on Linux the cask branch is never taken.
install_command_for() {
  local method=$1

  case $method in
  brew)
    if [[ $brew_package == cask:* ]]; then
      echo "brew install --cask ${brew_package#cask:}"
    else
      echo "brew install $brew_package"
    fi
    ;;
  curl) echo "curl -fsSL $curl_url | bash" ;;
  esac
}

# Run the install for one method. $installer_script is not local, because the
# EXIT trap that removes the downloaded installer runs after this function has
# returned, and with set -u a variable that is gone by then is an error.
run_install() {
  local method=$1

  case $method in
  brew)
    if [[ $brew_package == cask:* ]]; then
      brew install --cask "${brew_package#cask:}"
    else
      brew install "$brew_package"
    fi
    ;;
  curl)
    # Download first, so a dropped connection can't run half a script.
    installer_script=$(make_temporary_file)
    trap 'rm -f "$installer_script"' EXIT
    curl -fsSL "$curl_url" -o "$installer_script"
    bash "$installer_script"
    ;;
  esac
}

# Run the installer with the script's arguments: "<binary> --options" lists
# the ways to install the agent, and "<binary> --method <name>" installs it.
# Exits with the statuses in the header of the script that was run.
run_installer() {
  local binary=${1:-}
  local action=${2:-}
  local chosen_method=${3:-}
  local install_sources brew_package curl_url method
  local available_methods=()

  if [[ -z $binary || ($action != --options && $action != --method) ]]; then
    print_usage
    exit 1
  fi

  if ! install_sources=$(install_sources_for "$binary"); then
    echo "$installer_name: unknown agent: $binary" >&2
    exit 1
  fi
  IFS='|' read -r brew_package curl_url <<<"$install_sources"

  # The ways to install it here. Brew only counts when it is installed.
  [[ -n $brew_package ]] && command -v brew >/dev/null && available_methods+=(brew)
  [[ -n $curl_url ]] && available_methods+=(curl)

  if ((${#available_methods[@]} == 0)); then
    echo "$installer_name: no automated install for $binary" >&2
    exit 2
  fi

  if [[ $action == --options ]]; then
    for method in "${available_methods[@]}"; do
      echo "$method|$(install_command_for "$method")"
    done
    exit 0
  fi

  if [[ " ${available_methods[*]} " != *" $chosen_method "* ]]; then
    echo "$installer_name: $binary cannot be installed with '$chosen_method' (try: ${available_methods[*]})" >&2
    exit 1
  fi

  if command -v "$binary" >/dev/null; then
    echo "$binary is already installed: $(command -v "$binary")"
    exit 0
  fi

  echo "==> $(install_command_for "$chosen_method")"
  run_install "$chosen_method"

  # Some installers only change PATH for new shells, so a miss is a hint, not an
  # error.
  if command -v "$binary" >/dev/null; then
    echo "==> $binary installed: $(command -v "$binary")"
  else
    echo "==> Finished, but $binary is not on PATH yet. Open a new shell." >&2
  fi
}
