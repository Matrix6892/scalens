#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
skill_root="$repo_root/src/delegate-to-opus"
preview_root="$repo_root/apps/session-command-center-preview"
orch_bin="$preview_root/target/release/orch"

(
  cd "$preview_root"
  cargo fmt --check
  cargo test
  cargo clippy --all-targets -- -D warnings
  cargo build --release --bin orch
)

"$orch_bin" profiles validate \
  --manifest "$repo_root/plugins/deepseek-harness-orchestrator/assets/capability-profiles.json"
"$orch_bin" validate skill \
  "$repo_root/plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness"
"$orch_bin" validate skill "$skill_root"
"$orch_bin" validate json \
  "$repo_root/plugins/deepseek-harness-orchestrator/.codex-plugin/plugin.json"
"$orch_bin" validate repository "$repo_root"
"$orch_bin" activate --check --repository-root "$repo_root"

xmllint --noout "$skill_root/references/evals.xml"
eval_count="$(xmllint --xpath 'count(/evals/eval)' "$skill_root/references/evals.xml")"
duplicate_ids="$(rg -o 'id="[0-9]+"' "$skill_root/references/evals.xml" | sort | uniq -d)"
if [[ -n "$duplicate_ids" ]]; then
  print -u2 "Duplicate eval IDs detected:"
  print -u2 "$duplicate_ids"
  exit 1
fi

git -C "$repo_root" diff --check

remaining_runtime="$(find \
  "$repo_root/plugins/deepseek-harness-orchestrator" \
  "$repo_root/src/delegate-to-opus" \
  "$repo_root/scripts" \
  -type f \( -name '*.py' -o -name '*.js' -o -name '*.mjs' -o -name '*.cjs' -o -name '*.ts' -o -name '*.tsx' \) \
  -not -path '*/node_modules/*' -not -path '*/dist/*' -print)"
if [[ -n "$remaining_runtime" ]]; then
  print -u2 "Non-Rust product runtime files remain:"
  print -u2 "$remaining_runtime"
  exit 1
fi

print "GREEN: Rust Orch runtime/CLI/workers/P00/learning/MCP/profile/skill gates, host containment, XML, and $eval_count unique evals"
