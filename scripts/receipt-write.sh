#!/bin/sh
# Writes the trusted-parent project attribution receipt before Harness starts.
set -eu

usage() {
  echo "usage: $0 --workspace DIR [--receipt-dir DIR] [--project-root DIR]" >&2
}

workspace=
receipt_dir=
project_root=
while [ "$#" -gt 0 ]; do
  case "$1" in
    --workspace)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      workspace=$2
      shift 2
      ;;
    --receipt-dir)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      receipt_dir=$2
      shift 2
      ;;
    --project-root)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      project_root=$2
      shift 2
      ;;
    *)
      usage
      exit 2
      ;;
  esac
done

[ -n "$workspace" ] || { usage; exit 2; }
[ -d "$workspace" ] || {
  echo "receipt-write: workspace does not exist: $workspace" >&2
  exit 2
}
[ -n "$project_root" ] || exit 0
[ -d "$project_root" ] || {
  echo "receipt-write: project root does not exist or is not a directory: $project_root" >&2
  exit 2
}

workspace=$(CDPATH= cd -- "$workspace" && pwd -P)
[ -n "$receipt_dir" ] || receipt_dir=$workspace
[ -d "$receipt_dir" ] && [ ! -L "$receipt_dir" ] || {
  echo "receipt-write: receipt directory must be a real non-symlink directory: $receipt_dir" >&2
  exit 2
}
receipt_dir=$(CDPATH= cd -- "$receipt_dir" && pwd -P)
project_root=$(CDPATH= cd -- "$project_root" && pwd -P)
workstream=$(basename "$workspace")

# JSON strings escape backslash and quote. Reject control characters rather
# than emitting an ambiguous or unparsable attribution receipt.
ctrl=$(printf '\001\002\003\004\005\006\007\010\011\012\013\014\015\016\017\020\021\022\023\024\025\026\027\030\031\032\033\034\035\036\037')
for value in "$project_root" "$workstream"; do
  [ "$(printf '%s' "$value" | tr -d "$ctrl")" = "$value" ] || {
    echo "receipt-write: refusing project root or cell name with control characters" >&2
    exit 2
  }
done
escape() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }

receipt="$receipt_dir/.session-command-center-project.json"
temporary="$receipt.tmp.$$"
trap 'rm -f "$temporary"' EXIT
printf '{"schema_version":1,"project_root":"%s","workstream":"%s"}\n' \
  "$(escape "$project_root")" "$(escape "$workstream")" >"$temporary"
mv "$temporary" "$receipt"
