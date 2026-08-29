#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
command -v cargo >/dev/null || {
  print -u2 "Rust toolchain is required: install rustup, cargo, rustfmt and clippy."
  exit 2
}
exec "$repo_root/scripts/check.sh"
