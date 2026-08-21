#!/bin/sh
set -eu

usage() {
  echo "usage: $0 --workspace DIR [--control-dir DIR] [--write] [--code] [--skill NAME] [--brief FILE] [--local-unsafe] [--check] [--project-root DIR] [--] TASK" >&2
}

workspace=
control_dir=
control_dir_explicit=0
project_root=
permission=read-only
tools_mode=native
check_only=0
local_unsafe=0
outer_sandbox=none
selected_skills=
brief_file=

while [ "$#" -gt 0 ]; do
  case "$1" in
    --workspace)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      workspace=$2
      shift 2
      ;;
    --control-dir)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      control_dir=$2
      control_dir_explicit=1
      shift 2
      ;;
    --write)
      permission=workspace-write
      shift
      ;;
    --code)
      tools_mode=code
      shift
      ;;
    --skill)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      case "$2" in
        codebase-design|code-review|diagnosing-bugs|wayfinder)
          selected_skills="$selected_skills $2"
          ;;
        *)
          echo "deepseek-worker: unsupported curated skill: $2" >&2
          exit 2
          ;;
      esac
      shift 2
      ;;
    --brief)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      brief_file=$2
      shift 2
      ;;
    --check)
      check_only=1
      shift
      ;;
    --local-unsafe)
      local_unsafe=1
      shift
      ;;
    --project-root)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      project_root=$2
      shift 2
      ;;
    --)
      shift
      break
      ;;
    -*)
      usage
      exit 2
      ;;
    *)
      break
      ;;
  esac
done

[ -n "$workspace" ] || { usage; exit 2; }
[ -d "$workspace" ] || { echo "deepseek-worker: workspace does not exist: $workspace" >&2; exit 2; }
workspace=$(CDPATH= cd -- "$workspace" && pwd -P)
if [ "$control_dir_explicit" -eq 1 ]; then
  [ -d "$control_dir" ] && [ ! -L "$control_dir" ] || {
    echo "deepseek-worker: control directory must be a real non-symlink directory: $control_dir" >&2
    exit 2
  }
  control_dir=$(CDPATH= cd -- "$control_dir" && pwd -P)
else
  control_dir=$workspace
fi
if [ -n "$brief_file" ]; then
  case "$brief_file" in
    /*) ;;
    *) brief_file=$workspace/$brief_file ;;
  esac
  [ -f "$brief_file" ] && [ ! -L "$brief_file" ] || {
    echo "deepseek-worker: Brief must be a regular non-symlink file" >&2
    exit 2
  }
  brief_file=$(CDPATH= cd -- "$(dirname -- "$brief_file")" && printf '%s/%s' "$PWD" "$(basename -- "$brief_file")")
  case "$brief_file" in
    "$workspace"/*) ;;
    *) echo "deepseek-worker: Brief must be inside the staged cell" >&2; exit 2 ;;
  esac
fi
[ ! -e "$workspace/.env" ] && [ ! -L "$workspace/.env" ] || {
  echo "deepseek-worker: refusing a workspace with .env; stage a secret-free Worker cell" >&2
  exit 2
}

script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd -P)
source_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)
harness_root=${DEEPSEEK_HARNESS_DIR:-/Users/mshkurat/.dsh/harness-checkouts/dsh-v0.1.0-rc.7}
canonical_harness_root=/Users/mshkurat/.dsh/harness-checkouts/dsh-v0.1.0-rc.7
credential_env=/Users/mshkurat/repos/deepseek-harness/.env
expected_commit=99f6f02fecdb7dff40c3fbc9470f5907c29f74ca
cli=$harness_root/apps/cli/lib/bin.js
patch_file=$script_dir/deepseek-harness-pro.patch.yml
nono_profile=$source_root/config/nono/deepseek-harness-worker.json
cell_root=/Users/mshkurat/.dsh/worker-cells
nono_bin=/opt/homebrew/bin/nono
nono_sha256=5c030901120cc32af047086f8a0fd0ab92af113bb7890327a6bf239de1ba0f3a
nono_profile_sha256=279fd725972f3d5df4afd9a463dc0f0a4e8054e8324d23873f0eb104babf9f74
rtk_bin=/Users/mshkurat/.local/bin/rtk
rtk_version='rtk 0.45.0'
rtk_sha256=17d00d61a533a442c61f1be49d8a9321225557f64021d5b70fd8eb75ed8fb0be
ponytail_source=/Users/mshkurat/.codex/skills/ponytail/SKILL.md
rtk_skill_source=$source_root/src/deepseek-worker-skills/rtk-evidence/SKILL.md
orch_worker_source=$source_root/src/deepseek-worker-skills/orch-worker/SKILL.md
skill_capsule_root=/Users/mshkurat/.dsh/worker-skill-capsules
matt_skill_root=/Users/mshkurat/.agents/skills
workspace_id=$(printf '%s\n%s' "$workspace" "$selected_skills" | shasum -a 256 | awk '{print $1}')
worker_skill_dir=$skill_capsule_root/$workspace_id
staged_skills=ponytail,rtk-evidence,orch-worker
node_runtime_root=/Users/mshkurat/.hermes/node
node_sha256=5d9d3872911e2340a43b707962e68143de8a4e8d54628845c0c4f2de1fb7cd5c
scrub_module=$harness_root/packages/subprocess/subprocess/lib/index.js
worker_path=$node_runtime_root/bin:/Users/mshkurat/.local/bin:/opt/homebrew/bin:/opt/homebrew/sbin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin

[ -e "$harness_root/.git" ] || { echo "deepseek-worker: missing Harness checkout: $harness_root" >&2; exit 2; }
actual_commit=$(git -C "$harness_root" rev-parse HEAD)
[ "$actual_commit" = "$expected_commit" ] || {
  echo "deepseek-worker: Harness commit changed; evaluate and repin before use" >&2
  echo "expected: $expected_commit" >&2
  echo "actual:   $actual_commit" >&2
  exit 2
}
[ -z "$(git -C "$harness_root" status --porcelain)" ] || {
  echo "deepseek-worker: Harness checkout is dirty; evaluate or restore it before use" >&2
  exit 2
}
[ -f "$cli" ] || { echo "deepseek-worker: built CLI missing; run pnpm run build:lib in $harness_root" >&2; exit 2; }
[ -f "$credential_env" ] || { echo "deepseek-worker: credential source is missing" >&2; exit 2; }
[ "$(stat -f '%Lp' "$credential_env")" = "600" ] || { echo "deepseek-worker: credential source must have mode 600" >&2; exit 2; }

if [ "$local_unsafe" -eq 0 ]; then
  outer_sandbox=nono
  [ "$harness_root" = "$canonical_harness_root" ] || {
    echo "deepseek-worker: nono profile is pinned to $canonical_harness_root; evaluate another checkout before use" >&2
    exit 2
  }
  [ -x "$nono_bin" ] || { echo "deepseek-worker: nono 0.73.0 is required" >&2; exit 2; }
  [ "$($nono_bin --version)" = 'nono 0.73.0' ] || { echo "deepseek-worker: unexpected nono version" >&2; exit 2; }
  [ "$(shasum -a 256 "$nono_bin" | awk '{print $1}')" = "$nono_sha256" ] || {
    echo "deepseek-worker: nono checksum changed; evaluate and repin before use" >&2
    exit 2
  }
  [ -f "$nono_profile" ] || { echo "deepseek-worker: missing nono profile: $nono_profile" >&2; exit 2; }
  [ "$(shasum -a 256 "$nono_profile" | awk '{print $1}')" = "$nono_profile_sha256" ] || {
    echo "deepseek-worker: nono profile changed; evaluate and repin before use" >&2
    exit 2
  }
  [ -x "$rtk_bin" ] || { echo "deepseek-worker: pinned RTK is required" >&2; exit 2; }
  [ "$($rtk_bin --version)" = "$rtk_version" ] || { echo "deepseek-worker: unexpected RTK version" >&2; exit 2; }
  [ "$(shasum -a 256 "$rtk_bin" | awk '{print $1}')" = "$rtk_sha256" ] || {
    echo "deepseek-worker: RTK checksum changed; evaluate and repin before use" >&2
    exit 2
  }
  [ -f "$ponytail_source" ] || { echo "deepseek-worker: missing Ponytail source" >&2; exit 2; }
  [ -f "$rtk_skill_source" ] || { echo "deepseek-worker: missing RTK skill source" >&2; exit 2; }
  [ -f "$orch_worker_source" ] || { echo "deepseek-worker: missing Orch Worker skill source" >&2; exit 2; }
  for skill in $selected_skills; do
    [ -f "$matt_skill_root/$skill/SKILL.md" ] || {
      echo "deepseek-worker: missing curated skill source: $skill" >&2
      exit 2
    }
  done
  [ -x "$node_runtime_root/bin/node" ] || { echo "deepseek-worker: pinned Node runtime is missing" >&2; exit 2; }
  [ "$(shasum -a 256 "$node_runtime_root/bin/node" | awk '{print $1}')" = "$node_sha256" ] || {
    echo "deepseek-worker: Node checksum changed; evaluate and repin before use" >&2
    exit 2
  }
  [ -f "$scrub_module" ] || { echo "deepseek-worker: Harness environment scrub module is missing" >&2; exit 2; }
  case "$workspace" in
    "$cell_root"/*)
      ;;
    *)
      echo "deepseek-worker: nono mode requires a staged cell under $cell_root" >&2
      exit 2
      ;;
  esac
  if [ "$control_dir_explicit" -eq 1 ]; then
    case "$control_dir" in
      "$cell_root"/*) ;;
      *)
        echo "deepseek-worker: control directory must stay under $cell_root" >&2
        exit 2
        ;;
    esac
    workspace_cell=${workspace#"$cell_root"/}
    workspace_cell=${workspace_cell%%/*}
    control_cell=${control_dir#"$cell_root"/}
    control_cell=${control_cell%%/*}
    [ "$workspace_cell" = "$control_cell" ] || {
      echo "deepseek-worker: workspace and control directory must belong to the same managed cell" >&2
      exit 2
    }
    protected_root=$(git -C "$workspace" rev-parse --show-toplevel 2>/dev/null || printf '%s' "$workspace")
    case "$control_dir" in
      "$protected_root"|"$protected_root"/*)
        echo "deepseek-worker: control directory must be outside the Git task root" >&2
        exit 2
        ;;
    esac
    case "$protected_root" in
      "$control_dir"|"$control_dir"/*)
        echo "deepseek-worker: control directory must not contain the Git task root" >&2
        exit 2
        ;;
    esac
  fi
fi

if [ "$local_unsafe" -eq 1 ] && [ "${DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE:-}" != 1 ]; then
  echo "deepseek-worker: --local-unsafe also requires DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE=1" >&2
  exit 2
fi

if [ "$permission" = workspace-write ]; then
  case "$workspace" in
    "$source_root"|"$source_root"/*)
      echo "deepseek-worker: refusing write access to the primary Orch checkout" >&2
      exit 2
      ;;
    "$cell_root"/*)
      ;;
    /private/tmp/*|/tmp/*)
      [ "$local_unsafe" -eq 1 ] || {
        echo "deepseek-worker: temp cells require explicit --local-unsafe" >&2
        exit 2
      }
      ;;
    *)
      echo "deepseek-worker: local write mode is limited to disposable temp cells" >&2
      exit 2
      ;;
  esac
fi

if [ "$local_unsafe" -eq 0 ]; then
  for trusted_dir in \
    "$control_dir/.tmp" \
    "$control_dir/.dsh-home" \
    "$control_dir/.rtk-raw"
  do
    [ ! -L "$trusted_dir" ] || {
      echo "deepseek-worker: refusing symlinked cell control path: $trusted_dir" >&2
      exit 2
    }
  done
  for trusted_dir in "$skill_capsule_root" "$worker_skill_dir"; do
    [ ! -L "$trusted_dir" ] || {
      echo "deepseek-worker: refusing symlinked skill capsule: $trusted_dir" >&2
      exit 2
    }
  done
  [ ! -d "$worker_skill_dir" ] || chmod -R u+w "$worker_skill_dir"
  mkdir -p "$control_dir/.tmp" "$control_dir/.dsh-home" "$skill_capsule_root" \
    "$worker_skill_dir/ponytail" "$worker_skill_dir/rtk-evidence" \
    "$worker_skill_dir/orch-worker"
  cp "$ponytail_source" "$worker_skill_dir/ponytail/SKILL.md"
  cp "$rtk_skill_source" "$worker_skill_dir/rtk-evidence/SKILL.md"
  cp "$orch_worker_source" "$worker_skill_dir/orch-worker/SKILL.md"
  for skill in $selected_skills; do
    mkdir -p "$worker_skill_dir/$skill"
    cp -R "$matt_skill_root/$skill/." "$worker_skill_dir/$skill/"
    staged_skills="$staged_skills,$skill"
  done
  chmod -R a-w "$worker_skill_dir"
fi

cd "$workspace"

if [ "$local_unsafe" -eq 0 ]; then
  [ -x /usr/bin/security ] || { echo "deepseek-worker: macOS security probe is missing" >&2; exit 2; }
  /usr/bin/security list-keychains >/dev/null 2>&1 || {
    echo "deepseek-worker: trusted parent cannot run the Keychain control probe" >&2
    exit 2
  }
  "$nono_bin" profile validate --strict "$nono_profile" >/dev/null
  probe_link=$control_dir/.tmp/.deepseek-worker-secret-probe
  probe_hardlink=$control_dir/.tmp/.deepseek-worker-secret-hardlink-probe
  probe_write=$control_dir/.tmp/.deepseek-worker-write-probe
  trap 'rm -f "$probe_link" "$probe_hardlink" "$probe_write"' EXIT
  rm -f "$probe_link" "$probe_hardlink" "$probe_write"
  ln -sfn "$credential_env" "$probe_link"
  secret_canary=$(/usr/bin/uuidgen)
  DEEPSEEK_WORKER_SECRET_CANARY=$secret_canary "$nono_bin" --silent run --no-audit \
    --profile "$nono_profile" \
    --workdir "$workspace" \
    --allow-cwd \
    --allow "$control_dir/.tmp" \
    --read "$harness_root" \
    --read "$node_runtime_root" \
    --read "$worker_skill_dir" \
    --read-file "$patch_file" \
    --allow-domain api.deepseek.com \
    -- \
    /usr/bin/env PATH="$worker_path" \
    /bin/bash --noprofile --norc -c '
      set -eu
      /bin/cat /dev/null
      ! /bin/cat "$1" >/dev/null 2>&1
      ! /bin/cat "$2" >/dev/null 2>&1
      ! /bin/ln "$1" "$4" >/dev/null 2>&1
      [ ! -e "$4" ] && [ ! -L "$4" ]
      [ -r "$7/ponytail/SKILL.md" ]
      ! /usr/bin/touch "$7/ponytail/TAMPERED" >/dev/null 2>&1
      [ ! -e "$7/ponytail/TAMPERED" ]
      /usr/bin/security help >/dev/null 2>&1
      ! /usr/bin/security list-keychains >/dev/null 2>&1
      [ "$(rtk --version)" = "rtk 0.45.0" ]
      [ -n "${DEEPSEEK_API_KEY:-}" ]
      case "$DEEPSEEK_API_KEY" in sk-*) exit 7 ;; esac
      node --input-type=module -e "
        import { pathToFileURL } from \"node:url\"
        const { scrubbedParentEnv } = await import(pathToFileURL(process.argv[1]))
        const env = scrubbedParentEnv()
        if (env.DEEPSEEK_WORKER_SECRET_CANARY !== undefined || env.DEEPSEEK_API_KEY !== undefined || !env.PATH) process.exit(8)
      " "$6"
      allowed=$("$5" why --self --json --host api.deepseek.com)
      blocked=$("$5" why --self --json --host example.com)
      case "$allowed" in *"\"status\": \"allowed\""*) ;; *) exit 9 ;; esac
      case "$blocked" in *"\"status\": \"denied\""*) ;; *) exit 10 ;; esac
      printf sandboxed > "$3"
      [ "$(/bin/cat "$3")" = sandboxed ]
    ' sh "$credential_env" "$probe_link" "$probe_write" "$probe_hardlink" "$nono_bin" "$scrub_module" "$worker_skill_dir"
  rm -f "$probe_link" "$probe_hardlink" "$probe_write"
  trap - EXIT
fi

if [ -n "$project_root" ]; then
  # Trusted-parent attribution receipt, written after workspace validation and
  # the security preflight but before any model could run.
  "$script_dir/receipt-write.sh" --workspace "$workspace" \
    --receipt-dir "$control_dir" --project-root "$project_root"
fi

if [ "$check_only" -eq 1 ]; then
  DSH_PERMISSION_MODE="$permission" \
  DSH_OUTER_SANDBOX="$outer_sandbox" \
  DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
  DSH_TELEMETRY_MODE=DISABLED \
  "$node_runtime_root/bin/node" "$cli" \
    --profile headless --patch "$patch_file" --dump-config >/dev/null
  echo "deepseek-worker: ready"
  echo "harness_commit=$actual_commit"
  echo "model=deepseek-v4-pro"
  echo "reasoning=max"
  echo "workspace=$workspace"
  echo "control_dir=$control_dir"
  echo "permission=$permission"
  echo "tools_mode=$tools_mode"
  if [ "$local_unsafe" -eq 0 ]; then
    echo "sandbox_backend=nono"
    echo "harness_inner_sandbox=disabled-under-nono"
    echo "nono_version=$($nono_bin --version)"
    echo "rtk_version=$($rtk_bin --version)"
    echo "skills=$staged_skills"
  else
    echo "sandbox_backend=local-unsafe"
  fi
  exit 0
fi

if [ -n "$brief_file" ]; then
  [ "$#" -eq 0 ] || { echo "deepseek-worker: use either --brief or TASK, not both" >&2; exit 2; }
  task=$(/bin/cat -- "$brief_file")
else
  [ "$#" -gt 0 ] || { usage; exit 2; }
  task="$*"
fi

if [ "$local_unsafe" -eq 0 ]; then
  export DSH_HOME="$control_dir/.dsh-home"
  export TMPDIR="$control_dir/.tmp"
  export RTK_TELEMETRY_DISABLED=1
  export RTK_TEE_DIR="$control_dir/.rtk-raw"
  mkdir -p "$RTK_TEE_DIR"

  tools_env=native
  [ "$tools_mode" = code ] && tools_env=code

  if [ "$permission" = workspace-write ]; then
    set -- \
      --allow "$workspace" \
      --allow "$control_dir/.dsh-home" \
      --allow "$control_dir/.tmp" \
      --allow "$control_dir/.rtk-raw"
  else
    set -- \
      --read "$workspace" \
      --allow "$control_dir/.dsh-home" \
      --allow "$control_dir/.tmp" \
      --allow "$control_dir/.rtk-raw"
  fi

  # nono captures the real credential outside the sandbox and injects a
  # short-lived phantom token. Harness and every Worker process stay secret-free.
  exec "$nono_bin" --silent run \
    --profile "$nono_profile" \
    --workdir "$workspace" \
    --allow-cwd \
    "$@" \
    --read "$harness_root" \
    --read "$node_runtime_root" \
    --read "$worker_skill_dir" \
    --read-file "$patch_file" \
    --allow-domain api.deepseek.com \
    -- \
    env \
      PATH="$worker_path" \
      DSH_HOME="$DSH_HOME" \
      DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
      TMPDIR="$TMPDIR" \
      RTK_TELEMETRY_DISABLED=1 \
      RTK_TEE_DIR="$RTK_TEE_DIR" \
      DSH_PERMISSION_MODE="$permission" \
      DSH_OUTER_SANDBOX=nono \
      DSH_TELEMETRY_MODE=DISABLED \
      DSH_TOOLS_MODE="$tools_env" \
      node "$cli" --profile headless --patch "$patch_file" "$task"
fi

if [ "$tools_mode" = code ]; then
  exec env \
    DSH_PERMISSION_MODE="$permission" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    DSH_TOOLS_MODE=code \
    node --env-file="$credential_env" "$cli" \
      --profile headless --patch "$patch_file" "$task"
fi

exec env \
  DSH_PERMISSION_MODE="$permission" \
  DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
  DSH_TELEMETRY_MODE=DISABLED \
  node --env-file="$credential_env" "$cli" \
    --profile headless --patch "$patch_file" "$task"
