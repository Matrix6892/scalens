#!/bin/zsh
set -euo pipefail

script_dir="${0:A:h}"
repo_root="${script_dir:h}"
server_root="$repo_root/src/delegate-to-opus/scripts/mcp-server"

cd "$server_root"
npm ci

exec "$repo_root/scripts/check.sh"

