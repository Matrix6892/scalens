#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
skill_root="$repo_root/src/delegate-to-opus"
server_root="$skill_root/scripts/mcp-server"
codex_root="${CODEX_HOME:-$HOME/.codex}"
validator="$codex_root/skills/.system/skill-creator/scripts/quick_validate.py"

if [[ ! -d "$server_root/node_modules" ]]; then
  print -u2 "Dependencies are missing. Run ./scripts/bootstrap.sh first."
  exit 2
fi

if [[ ! -f "$validator" ]]; then
  print -u2 "Skill validator not found: $validator"
  exit 2
fi

PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_delegation_confidence.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_brief_compiler.py"
"$repo_root/scripts/check-orch-identity.sh"
python3 "$repo_root/plugins/deepseek-harness-orchestrator/scripts/validate_profiles.py"
uv run --with pyyaml python "$validator" \
  "$repo_root/plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"
python3 -m json.tool \
  "$repo_root/plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json" \
  >/dev/null

(
  cd "$server_root"
  npm test
  npm audit --audit-level=low
)

uv run --with pyyaml python "$validator" "$skill_root"
xmllint --noout "$skill_root/references/evals.xml"

eval_count="$(xmllint --xpath 'count(/evals/eval)' "$skill_root/references/evals.xml")"
duplicate_ids="$(rg -o 'id="[0-9]+"' "$skill_root/references/evals.xml" | sort | uniq -d)"
if [[ -n "$duplicate_ids" ]]; then
  print -u2 "Duplicate eval IDs detected:"
  print -u2 "$duplicate_ids"
  exit 1
fi

print "GREEN: Orch confidence/identity/profile/plugin gates, TypeScript tests, npm audit, skill validation, XML, and $eval_count unique evals"
