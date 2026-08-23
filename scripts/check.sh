#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
skill_root="$repo_root/src/delegate-to-opus"
server_root="$skill_root/scripts/mcp-server"
preview_root="$repo_root/apps/session-command-center-preview"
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
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_delegation_ledger.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_delegation_learning_flow.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_route_fallback.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_critic_boundary_corpus.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_brief_compiler.py"
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_p00_checkpoint.py"
PYTHONDONTWRITEBYTECODE=1 python3 "$repo_root/scripts/test-luna-runner.py"
PYTHONDONTWRITEBYTECODE=1 python3 "$repo_root/scripts/test-opencode-durable.py"
PYTHONDONTWRITEBYTECODE=1 python3 "$repo_root/scripts/test-opencode-provider-key.py"
node --check "$repo_root/scripts/p00-source-epoch.mjs"
node --check "$repo_root/scripts/read-opencode-provider-key.mjs"
"$repo_root/scripts/check-orch-identity.sh"
python3 "$repo_root/plugins/deepseek-harness-orchestrator/scripts/validate_profiles.py"
uv run --with pyyaml python "$validator" \
  "$repo_root/plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"
python3 -m json.tool \
  "$repo_root/plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json" \
  >/dev/null

for script in \
  "$repo_root/scripts/check-orch-identity.sh" \
  "$repo_root/scripts/receipt-write.sh" \
  "$repo_root/scripts/run-deepseek-harness-worker.sh" \
  "$repo_root/scripts/test-receipt.sh" \
  "$repo_root/scripts/test-worker-control-dir.sh"
do
  sh -n "$script"
done
"$repo_root/scripts/test-receipt.sh"
"$repo_root/scripts/test-worker-control-dir.sh"

# The P00 Rust black-box entrypoint calls the generated, digest-bound legacy
# source-epoch adapter. Build and test that adapter before exercising Rust so a
# clean bootstrap cannot depend on stale or absent unversioned dist output.
(
  cd "$server_root"
  npm test
  npm audit --audit-level=low
)

(
  cd "$preview_root"
  cargo fmt --check
  cargo test
  cargo clippy --all-targets -- -D warnings
)
PYTHONDONTWRITEBYTECODE=1 python3 \
  "$repo_root/plugins/deepseek-harness-orchestrator/scripts/test_p00_git_stage.py"

uv run --with pyyaml python "$validator" "$skill_root"
xmllint --noout "$skill_root/references/evals.xml"

eval_count="$(xmllint --xpath 'count(/evals/eval)' "$skill_root/references/evals.xml")"
duplicate_ids="$(rg -o 'id="[0-9]+"' "$skill_root/references/evals.xml" | sort | uniq -d)"
if [[ -n "$duplicate_ids" ]]; then
  print -u2 "Duplicate eval IDs detected:"
  print -u2 "$duplicate_ids"
  exit 1
fi

git -C "$repo_root" diff --check

print "GREEN: Orch confidence/ledger/learning-flow/fallback/Critic-boundary corpus/understanding/P00 checkpoint+Git stage/Luna/OpenCode-durable+auth/identity/profile/plugin gates, shell and receipt checks, Rust Preview/P00 fmt/test/clippy, TypeScript tests, npm audit, skill validation, XML, and $eval_count unique evals"
