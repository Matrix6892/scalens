#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
source_root="$repo_root/src/delegate-to-opus"
source_server="$source_root/scripts/mcp-server"
codex_root="${CODEX_HOME:-$HOME/.codex}"
target_root="$codex_root/skills/delegate-to-opus"
target_server="$target_root/scripts/mcp-server"
mode="${1:---dry-run}"

case "$mode" in
  --dry-run)
    ;;
  --apply)
    ;;
  *)
    print -u2 "Usage: $0 [--dry-run|--apply]"
    exit 2
    ;;
esac

"$repo_root/scripts/check.sh"

if [[ "$mode" == "--dry-run" ]]; then
  changed=0

  if ! cmp -s "$source_root/SKILL.md" "$target_root/SKILL.md"; then
    print "DIFF: SKILL.md"
    changed=1
  fi

  for relative_dir in agents references scripts/mcp-server/src scripts/mcp-server/dist; do
    difference="$(diff -qr "$source_root/$relative_dir" "$target_root/$relative_dir" || true)"
    if [[ -n "$difference" ]]; then
      print "$difference"
      changed=1
    fi
  done

  for relative_file in \
    scripts/mcp-server/package.json \
    scripts/mcp-server/package-lock.json \
    scripts/mcp-server/tsconfig.json; do
    if ! cmp -s "$source_root/$relative_file" "$target_root/$relative_file"; then
      print "DIFF: $relative_file"
      changed=1
    fi
  done

  if [[ "$changed" -eq 0 ]]; then
    print "NO CONTENT DIFFERENCES: repository and installed deployment match."
  fi
  print "DRY RUN ONLY. Re-run with --apply to install the validated source."
  exit 0
fi

mkdir -p "$target_root/agents" "$target_root/references"
mkdir -p "$target_server/src" "$target_server/dist"

rsync -a "$source_root/SKILL.md" "$target_root/SKILL.md"
rsync -a --delete "$source_root/agents/" "$target_root/agents/"
rsync -a --delete "$source_root/references/" "$target_root/references/"
rsync -a --delete "$source_server/src/" "$target_server/src/"
rsync -a --delete "$source_server/dist/" "$target_server/dist/"
rsync -a \
  "$source_server/package.json" \
  "$source_server/package-lock.json" \
  "$source_server/tsconfig.json" \
  "$target_server/"

(
  cd "$target_server"
  npm ci
  npm run build
)

print "Installed: $target_root"
print "Restart /Applications/ChatGPT.app before the next live MCP smoke test."
