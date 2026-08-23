#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
runner=$script_dir/run-deepseek-harness-worker.sh
cell_root=/Users/mshkurat/.dsh/worker-cells
test_root=$(mktemp -d "$cell_root/p00-control-layout-test.XXXXXX")
trap 'rm -rf "$test_root"' EXIT

workspace_id=81000000-0000-4000-8000-000000000001
workspace=$test_root/worktrees/$workspace_id
control_dir=$test_root/control/$workspace_id
mkdir -p "$workspace" "$control_dir"
chmod 700 "$control_dir"

git -C "$workspace" init --quiet
printf 'baseline\n' >"$workspace/tracked.txt"
git -C "$workspace" add tracked.txt
git -C "$workspace" \
  -c user.name='Control Layout Test' \
  -c user.email='control-layout@invalid' \
  commit --quiet -m baseline

before=$(git -C "$workspace" status --porcelain=v1 -z | shasum -a 256 | awk '{print $1}')
output=$(
  "$runner" \
    --workspace "$workspace" \
    --control-dir "$control_dir" \
    --project-root "$workspace" \
    --check
)
after=$(git -C "$workspace" status --porcelain=v1 -z | shasum -a 256 | awk '{print $1}')

[ "$before" = "$after" ]
for artifact in .dsh-home .tmp .rtk-raw .session-command-center-project.json; do
  [ ! -e "$workspace/$artifact" ] && [ ! -L "$workspace/$artifact" ]
done
[ -d "$control_dir/.dsh-home" ]
[ -d "$control_dir/.tmp" ]
[ -f "$control_dir/.session-command-center-project.json" ]
printf '%s\n' "$output" | grep -F "workspace=$workspace" >/dev/null
printf '%s\n' "$output" | grep -F "control_dir=$control_dir" >/dev/null

python3 - "$control_dir/.session-command-center-project.json" "$workspace" <<'PYEOF'
import json, os, sys
with open(sys.argv[1], encoding="utf-8") as receipt:
    data = json.load(receipt)
assert data == {
    "schema_version": 1,
    "project_root": os.path.realpath(sys.argv[2]),
    "workstream": os.path.basename(sys.argv[2]),
}, data
PYEOF

concurrent_one=$control_dir/.tmp/concurrent-one.out
concurrent_two=$control_dir/.tmp/concurrent-two.out
concurrent_one_err=$control_dir/.tmp/concurrent-one.err
concurrent_two_err=$control_dir/.tmp/concurrent-two.err
"$runner" --workspace "$workspace" --control-dir "$control_dir" \
  --project-root "$workspace" --check >"$concurrent_one" 2>"$concurrent_one_err" &
concurrent_one_pid=$!
"$runner" --workspace "$workspace" --control-dir "$control_dir" \
  --project-root "$workspace" --check >"$concurrent_two" 2>"$concurrent_two_err" &
concurrent_two_pid=$!
concurrent_one_status=0
concurrent_two_status=0
wait "$concurrent_one_pid" || concurrent_one_status=$?
wait "$concurrent_two_pid" || concurrent_two_status=$?
if [ "$concurrent_one_status" -ne 0 ] || [ "$concurrent_two_status" -ne 0 ]; then
  echo "concurrent runner checks sharing one control directory failed" >&2
  /bin/cat "$concurrent_one_err" "$concurrent_two_err" >&2
  exit 1
fi
probe_residue=$(find "$control_dir/.tmp" -maxdepth 1 \
  -name '.deepseek-worker-*-probe.*' -print)
if [ -n "$probe_residue" ]; then
  echo "process-scoped sandbox probes were not cleaned up" >&2
  echo "$probe_residue" >&2
  exit 1
fi

mkdir "$workspace/nested-control"
if "$runner" --workspace "$workspace" \
  --control-dir "$workspace/nested-control" --check >/dev/null 2>&1; then
  echo "control directory inside the Git task root was accepted" >&2
  exit 1
fi

mkdir -p "$test_root/real-control"
ln -s "$test_root/real-control" "$test_root/control-link"
if "$runner" --workspace "$workspace" \
  --control-dir "$test_root/control-link" --check >/dev/null 2>&1; then
  echo "symlinked control directory was accepted" >&2
  exit 1
fi

for reserved_dir in .tmp .dsh-home .rtk-raw; do
  escaped_control=$test_root/escaped-control-${reserved_dir#.}
  mkdir "$escaped_control"
  ln -s "$workspace" "$escaped_control/$reserved_dir"
  if "$runner" --workspace "$workspace" \
    --control-dir "$escaped_control" --check >/dev/null 2>&1; then
    echo "symlinked reserved control path was accepted: $reserved_dir" >&2
    exit 1
  fi
done

other_cell=$(mktemp -d "$cell_root/p00-control-layout-other.XXXXXX")
trap 'rm -rf "$test_root" "$other_cell"' EXIT
if "$runner" --workspace "$workspace" \
  --control-dir "$other_cell" --check >/dev/null 2>&1; then
  echo "control directory from another managed cell was accepted" >&2
  exit 1
fi

echo "test-worker-control-dir.sh: all checks passed"
