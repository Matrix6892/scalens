#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
source_root="$repo_root/src/delegate-to-opus"
source_server="$source_root/scripts/mcp-server"
codex_root="${CODEX_HOME:-$HOME/.codex}"
target_root="$codex_root/skills/delegate-to-opus"
mcp_entry="$source_server/dist/index.js"
mode="${1:---check}"

case "$mode" in
  --check)
    ;;
  --apply)
    ;;
  *)
    print -u2 "Usage: $0 [--check|--apply]"
    exit 2
    ;;
esac

"$repo_root/scripts/check.sh"

if [[ ! -f "$mcp_entry" ]]; then
  print -u2 "Generated MCP entry point is missing: $mcp_entry"
  print -u2 "Run ./scripts/bootstrap.sh, then retry."
  exit 2
fi

source_real="$(realpath "$source_root")"

if [[ -L "$target_root" ]]; then
  if [[ ! -e "$target_root" ]]; then
    print -u2 "Active skill path is a broken symlink: $target_root"
    exit 3
  fi

  target_real="$(realpath "$target_root")"
  if [[ "$target_real" != "$source_real" ]]; then
    print -u2 "Active skill path points to another source: $target_real"
    print -u2 "Expected: $source_real"
    exit 3
  fi

  print "ACTIVE: $target_root -> $source_real"
  print "MCP entry: $mcp_entry"
  exit 0
fi

if [[ -e "$target_root" ]]; then
  print -u2 "Activation target is occupied and was not changed: $target_root"
  print -u2 "Verify and move the existing tree manually before --apply."
  exit 3
fi

if [[ "$mode" == "--check" ]]; then
  print -u2 "INACTIVE: expected symlink is absent: $target_root"
  print -u2 "Run $0 --apply after confirming the path is safe to create."
  exit 3
fi

mkdir -p "${target_root:h}"
ln -s "$source_real" "$target_root"

target_real="$(realpath "$target_root")"
if [[ "$target_real" != "$source_real" ]]; then
  print -u2 "Activation verification failed: $target_real"
  exit 1
fi

print "ACTIVATED: $target_root -> $source_real"
print "MCP entry: $mcp_entry"
print "Restart /Applications/ChatGPT.app before the next live MCP smoke test."
