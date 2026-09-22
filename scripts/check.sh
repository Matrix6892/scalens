#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
plugin_root="$repo_root/plugins/scalens"
skill_root="$plugin_root/skills/scalens"
preview_root="$repo_root/apps/session-command-center-preview"
scalens_bin="$preview_root/target/release/scalens"
orch_bin="$preview_root/target/release/orch"

# Fail before the expensive gate if owned product code adds another runtime.
# Third-party/build outputs are not Scalens source.
remaining_runtime="$(find \
  "$repo_root/apps" "$repo_root/src" "$plugin_root" "$repo_root/scripts" \
  -type d \( -name target -o -name node_modules -o -name dist -o -name .git \) -prune -o \
  -type f \( -name '*.py' -o -name '*.js' -o -name '*.jsx' -o -name '*.mjs' -o -name '*.cjs' -o -name '*.ts' -o -name '*.tsx' \) -print)"
if [[ -n "$remaining_runtime" ]]; then
  print -u2 "Non-Rust product runtime files remain:"
  print -u2 "$remaining_runtime"
  exit 1
fi

(
  cd "$preview_root"
  cargo fmt --check
  # A retained target may have been used by another worktree of this package.
  # Force library fingerprints to use this source before accepting a green gate.
  # Only the timestamp changes; Git/source-epoch content remains unchanged.
  touch src/lib.rs
  cargo run --quiet --bin scalens -- doctor --repository-root "$repo_root"
  cargo test
  cargo clippy --all-targets -- -D warnings
  cargo build --release --bin scalens --bin orch
)

"$scalens_bin" profiles validate \
  --manifest "$plugin_root/assets/capability-profiles.json"
"$scalens_bin" validate skill "$skill_root"
"$scalens_bin" validate json "$plugin_root/.codex-plugin/plugin.json"
"$scalens_bin" validate repository "$repo_root"
"$scalens_bin" activate --check --repository-root "$repo_root"
# The orch alias is the same implementation and must stay callable.
"$orch_bin" validate skill "$skill_root"

xmllint --noout "$skill_root/references/evals.xml"
eval_count="$(xmllint --xpath 'count(/evals/eval)' "$skill_root/references/evals.xml")"
duplicate_ids="$(rg -o '<eval id="[^"]+"' "$skill_root/references/evals.xml" | sort | uniq -d)"
if [[ -n "$duplicate_ids" ]]; then
  print -u2 "Duplicate eval IDs detected:"
  print -u2 "$duplicate_ids"
  exit 1
fi

git -C "$repo_root" diff --check

print "GREEN: Rust Scalens runtime/CLI/workers/P00/learning/MCP/profile/skill gates, host containment, XML, and $eval_count unique evals"
