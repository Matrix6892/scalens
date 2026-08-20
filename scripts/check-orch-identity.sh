#!/bin/sh
set -eu

repo_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)

require_line() {
  line=$1
  file=$2
  rg -Fqx -- "$line" "$file" || {
    echo "check-orch-identity: missing exact line in $file: $line" >&2
    exit 1
  }
}

require_line '# Orch' "$repo_root/README.md"
require_line '# Orch — development entry point' "$repo_root/AGENTS.md"
require_line 'name: orchestrate-deepseek-harness' \
  "$repo_root/plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/SKILL.md"
require_line '    "name": "Orch project"' \
  "$repo_root/plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json"

test -f "$repo_root/src/delegate-to-opus/SKILL.md" || {
  echo "check-orch-identity: compatibility adapter is missing" >&2
  exit 1
}

if find "$repo_root/plugins/deepseek-harness-orchestrator" \
  -name events.jsonl -print -quit | rg -q .; then
  echo "check-orch-identity: runtime learning ledger must not be committed" >&2
  exit 1
fi

echo "check-orch-identity: OK"
