#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
legacy_source="$repo_root/src/delegate-to-opus"
orch_source="$repo_root/plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"
source_server="$legacy_source/scripts/mcp-server"
codex_root="${CODEX_HOME:-$HOME/.codex}"
legacy_target="$codex_root/skills/delegate-to-opus"
orch_target="$codex_root/skills/orchestrate-deepseek-harness"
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

verify_target() {
  local source="$1"
  local target="$2"
  local source_real="$(realpath "$source")"

  if [[ -L "$target" ]]; then
    if [[ ! -e "$target" ]]; then
      print -u2 "Active skill path is a broken symlink: $target"
      exit 3
    fi
    local target_real="$(realpath "$target")"
    if [[ "$target_real" != "$source_real" ]]; then
      print -u2 "Active skill path points to another source: $target_real"
      print -u2 "Expected: $source_real"
      exit 3
    fi
    print "ACTIVE: $target -> $source_real"
    return
  fi

  if [[ -e "$target" ]]; then
    print -u2 "Activation target is occupied and was not changed: $target"
    print -u2 "Verify and move the existing tree manually before --apply."
    exit 3
  fi

  if [[ "$mode" == "--check" ]]; then
    print -u2 "INACTIVE: expected symlink is absent: $target"
    print -u2 "Run $0 --apply after confirming the path is safe to create."
    exit 3
  fi
}

created=0
create_if_missing() {
  local source="$1"
  local target="$2"
  if [[ -L "$target" ]]; then
    return
  fi
  local source_real="$(realpath "$source")"
  mkdir -p "${target:h}"
  ln -s "$source_real" "$target"
  if [[ "$(realpath "$target")" != "$source_real" ]]; then
    print -u2 "Activation verification failed: $target"
    exit 1
  fi
  print "ACTIVATED: $target -> $source_real"
  created=1
}

# Validate every target before --apply so an occupied second path cannot leave
# a partially applied activation.
verify_target "$orch_source" "$orch_target"
verify_target "$legacy_source" "$legacy_target"

if [[ "$mode" == "--apply" ]]; then
  create_if_missing "$orch_source" "$orch_target"
  create_if_missing "$legacy_source" "$legacy_target"
fi

print "MCP entry: $mcp_entry"
if (( created )); then
  print "Restart /Applications/ChatGPT.app before the next live MCP smoke test."
fi
