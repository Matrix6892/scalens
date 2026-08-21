#!/bin/sh
set -eu

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
helper=$script_dir/receipt-write.sh
test_root=$(mktemp -d "${TMPDIR:-/tmp}/receipt-test.XXXXXX")
trap 'rm -rf "$test_root"' EXIT

check_receipt() {
  python3 - "$1" "$2" "$3" <<'PYEOF'
import json, sys
with open(sys.argv[1]) as receipt:
    data = json.load(receipt)
assert data == {
    "schema_version": 1,
    "project_root": sys.argv[2],
    "workstream": sys.argv[3],
}, data
PYEOF
}

mkdir -p "$test_root/project" "$test_root/cells/cell-one"
project=$(CDPATH= cd -- "$test_root/project" && pwd -P)
cell=$test_root/cells/cell-one
"$helper" --workspace "$cell" --project-root "$project"
check_receipt "$cell/.session-command-center-project.json" "$project" cell-one

# A trusted controller may keep attribution beside, rather than inside, the
# task checkout. The workstream still comes from the task workspace.
mkdir -p "$test_root/cells/task-split" "$test_root/control/task-split"
split_workspace=$test_root/cells/task-split
split_receipts=$test_root/control/task-split
"$helper" --workspace "$split_workspace" --receipt-dir "$split_receipts" \
  --project-root "$project"
[ ! -e "$split_workspace/.session-command-center-project.json" ]
check_receipt \
  "$split_receipts/.session-command-center-project.json" \
  "$project" \
  task-split

mkdir -p "$test_root/control/real"
ln -s "$test_root/control/real" "$test_root/control/link"
if "$helper" --workspace "$split_workspace" \
  --receipt-dir "$test_root/control/link" --project-root "$project"; then
  echo "symlinked receipt directory was accepted" >&2
  exit 1
fi

mkdir -p "$test_root/cells/no-option"
"$helper" --workspace "$test_root/cells/no-option"
[ ! -e "$test_root/cells/no-option/.session-command-center-project.json" ]

quote_cell="$test_root/cells/cell-quote\"x"
mkdir -p "$quote_cell"
"$helper" --workspace "$quote_cell" --project-root "$project"
check_receipt "$quote_cell/.session-command-center-project.json" "$project" 'cell-quote"x'

control_cell="$test_root/cells/cell-newline
x"
mkdir -p "$control_cell"
if "$helper" --workspace "$control_cell" --project-root "$project"; then
  echo "control-character cell name was accepted" >&2
  exit 1
fi
[ ! -e "$control_cell/.session-command-center-project.json" ]

# A racing reader must observe only absence or complete JSON during rewrites.
mkdir -p "$test_root/cells/atomic"
atomic=$test_root/cells/atomic
(
  index=0
  while [ "$index" -lt 100 ]; do
    "$helper" --workspace "$atomic" --project-root "$project"
    index=$((index + 1))
  done
) &
writer=$!
while kill -0 "$writer" 2>/dev/null; do
  python3 - "$atomic/.session-command-center-project.json" <<'PYEOF'
import json, sys
try:
    with open(sys.argv[1]) as receipt:
        json.load(receipt)
except FileNotFoundError:
    pass
PYEOF
done
wait "$writer"
check_receipt "$atomic/.session-command-center-project.json" "$project" atomic
[ "$(find "$atomic" -maxdepth 1 -name '.session-command-center-project.json*' | wc -l | tr -d ' ')" -eq 1 ]

echo "test-receipt.sh: all checks passed"
