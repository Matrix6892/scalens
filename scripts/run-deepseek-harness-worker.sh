#!/bin/sh
set -eu

usage() {
  echo "usage: $0 --workspace DIR [--route ROUTE_ID] [--control-dir DIR] [--write] [--code] [--skill NAME] [--brief FILE] [--local-unsafe] [--check] [--project-root DIR] [--] TASK" >&2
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
route_id=dsh-pro-native
route_explicit=0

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
    --route)
      [ "$#" -ge 2 ] || { usage; exit 2; }
      route_id=$2
      route_explicit=1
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

if [ "$route_explicit" -eq 0 ] && [ "$tools_mode" = code ]; then
  route_id=dsh-pro-code
fi
case "$route_id" in
  dsh-pro-native)
    [ "$tools_mode" = native ] || {
      echo "deepseek-worker: explicit dsh-pro-native is incompatible with --code" >&2
      exit 2
    }
    ;;
  dsh-pro-code)
    tools_mode=code
    ;;
  dsh-flash-native|dsh-openrouter-ox-alpha-max|dsh-opencode-go-ox-alpha-free-max)
    [ "$tools_mode" = native ] || {
      echo "deepseek-worker: flat DSH Worker routes require native tools mode" >&2
      exit 2
    }
    ;;
  *)
    echo "deepseek-worker: unsupported exact route: $route_id" >&2
    exit 2
    ;;
esac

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
deepseek_credential_env=/Users/mshkurat/repos/deepseek-harness/.env
opencode_auth_file=/Users/mshkurat/.local/share/opencode/auth.json
expected_commit=99f6f02fecdb7dff40c3fbc9470f5907c29f74ca
cli=$harness_root/apps/cli/lib/bin.js
base_patch=$script_dir/deepseek-harness-pro.patch.yml
flash_patch=$script_dir/deepseek-harness-flash-flat.patch.yml
flat_ox_patch=$script_dir/deepseek-harness-ox-flat.patch.yml
openrouter_patch=$script_dir/deepseek-harness-ox-openrouter.patch.yml
opencode_go_patch=$script_dir/deepseek-harness-ox-opencode-go.patch.yml
auth_helper=$script_dir/read-opencode-provider-key.mjs
base_patch_sha256=026b1139a0ae36d7130b611c9cfc72ff8d3ce22fafefb56c7de8a2b4fc26fa69
flash_patch_sha256=3e98a90c7132d4d402b7d98b27eb92e8beb60d114ca65cdc6cddb1de49b309cc
flat_ox_patch_sha256=0b2af1f2db28c331234384b17a98089345f32c1a1f6d4089b6442781c9456008
openrouter_patch_sha256=b6cc084133404de84602e5f12a4a454ae6a7f9ad97836e449ebe6e3ad3890325
opencode_go_patch_sha256=2a4c5b8ad36e4203894688c2c6fa24cfbe6d7b0aa5ffa7721511d94ec1573b4c
auth_helper_sha256=aac53abf3d88d0728996a9d0e22956581ffb03845d21ea68daa1d151e3580075
nono_deepseek_profile_sha256=279fd725972f3d5df4afd9a463dc0f0a4e8054e8324d23873f0eb104babf9f74
nono_openrouter_profile_sha256=53bdbbe197b267d95d6996406cd9ad634dbb91e5007c968a34ef7a50796306ff
nono_opencode_go_profile_sha256=9ff7708e1adfc805bef6019d94375a05d0bb84af8e4ac5a95ec66d3c358872f6

route_family=deepseek
provider_patch=$base_patch
route_overlay=
model_provider=deepseek-official
model=deepseek-v4-pro
credential_source=$deepseek_credential_env
credential_env_name=DEEPSEEK_API_KEY
allowed_domain=api.deepseek.com
nono_profile=$source_root/config/nono/deepseek-harness-worker.json
nono_profile_sha256=$nono_deepseek_profile_sha256
case "$route_id" in
  dsh-pro-native|dsh-pro-code)
    ;;
  dsh-flash-native)
    route_overlay=$flash_patch
    model=deepseek-v4-flash
    ;;
  dsh-openrouter-ox-alpha-max)
    route_family=ox
    provider_patch=$openrouter_patch
    model_provider=openrouter
    model=stealth/ox-alpha
    credential_source=$opencode_auth_file
    credential_env_name=OPENROUTER_API_KEY
    allowed_domain=openrouter.ai
    nono_profile=$source_root/config/nono/dsh-openrouter-ox-worker.json
    nono_profile_sha256=$nono_openrouter_profile_sha256
    ;;
  dsh-opencode-go-ox-alpha-free-max)
    route_family=ox
    provider_patch=$opencode_go_patch
    model_provider=opencode-go
    model=ox-alpha-free
    credential_source=$opencode_auth_file
    credential_env_name=OPENCODE_API_KEY
    allowed_domain=opencode.ai
    nono_profile=$source_root/config/nono/dsh-opencode-go-ox-worker.json
    nono_profile_sha256=$nono_opencode_go_profile_sha256
    ;;
esac
cell_root=/Users/mshkurat/.dsh/worker-cells
nono_bin=/opt/homebrew/bin/nono
nono_sha256=bfbd42bf6d428a491aa0381fa0f6a06f4c5d62ada9735cb91653855510b6e7e4
rtk_bin=/Users/mshkurat/.local/bin/rtk
rtk_version='rtk 0.45.0'
rtk_sha256=17d00d61a533a442c61f1be49d8a9321225557f64021d5b70fd8eb75ed8fb0be
ponytail_source=/Users/mshkurat/.codex/skills/ponytail/SKILL.md
rtk_skill_source=$source_root/src/deepseek-worker-skills/rtk-evidence/SKILL.md
orch_worker_source=$source_root/src/deepseek-worker-skills/orch-worker/SKILL.md
skill_capsule_root=/Users/mshkurat/.dsh/worker-skill-capsules
matt_skill_root=/Users/mshkurat/.agents/skills
workspace_id=$(printf '%s\n%s\n%s' "$workspace" "$selected_skills" "$route_id" | shasum -a 256 | awk '{print $1}')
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
[ -f "$credential_source" ] && [ ! -L "$credential_source" ] || {
  echo "deepseek-worker: credential source must be a regular non-symlink file" >&2
  exit 2
}
[ "$(stat -f '%Lp' "$credential_source")" = "600" ] || { echo "deepseek-worker: credential source must have mode 600" >&2; exit 2; }
for pinned_file in "$base_patch" "$flash_patch" "$flat_ox_patch" "$openrouter_patch" \
  "$opencode_go_patch" "$auth_helper"
do
  [ -f "$pinned_file" ] && [ ! -L "$pinned_file" ] || {
    echo "deepseek-worker: pinned route input is missing or symlinked: $pinned_file" >&2
    exit 2
  }
done
[ "$(shasum -a 256 "$base_patch" | awk '{print $1}')" = "$base_patch_sha256" ] || { echo "deepseek-worker: base patch changed; evaluate and repin" >&2; exit 2; }
[ "$(shasum -a 256 "$flash_patch" | awk '{print $1}')" = "$flash_patch_sha256" ] || { echo "deepseek-worker: Flash patch changed; evaluate and repin" >&2; exit 2; }
[ "$(shasum -a 256 "$flat_ox_patch" | awk '{print $1}')" = "$flat_ox_patch_sha256" ] || { echo "deepseek-worker: flat Ox patch changed; evaluate and repin" >&2; exit 2; }
[ "$(shasum -a 256 "$openrouter_patch" | awk '{print $1}')" = "$openrouter_patch_sha256" ] || { echo "deepseek-worker: OpenRouter patch changed; evaluate and repin" >&2; exit 2; }
[ "$(shasum -a 256 "$opencode_go_patch" | awk '{print $1}')" = "$opencode_go_patch_sha256" ] || { echo "deepseek-worker: OpenCode Go patch changed; evaluate and repin" >&2; exit 2; }
[ "$(shasum -a 256 "$auth_helper" | awk '{print $1}')" = "$auth_helper_sha256" ] || { echo "deepseek-worker: auth helper changed; evaluate and repin" >&2; exit 2; }

if [ "$route_family" = ox ] && [ "$local_unsafe" -eq 1 ]; then
  echo "deepseek-worker: Ox routes require the credential-proxy sandbox" >&2
  exit 2
fi

if [ "$local_unsafe" -eq 0 ]; then
  outer_sandbox=nono
  [ "$harness_root" = "$canonical_harness_root" ] || {
    echo "deepseek-worker: nono profile is pinned to $canonical_harness_root; evaluate another checkout before use" >&2
    exit 2
  }
  [ -x "$nono_bin" ] || { echo "deepseek-worker: nono 0.74.0 is required" >&2; exit 2; }
  [ "$($nono_bin --version)" = 'nono 0.74.0' ] || { echo "deepseek-worker: unexpected nono version" >&2; exit 2; }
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
  probe_run_id=$(/usr/bin/uuidgen)
  probe_link=$control_dir/.tmp/.deepseek-worker-secret-probe.$probe_run_id
  probe_hardlink=$control_dir/.tmp/.deepseek-worker-secret-hardlink-probe.$probe_run_id
  probe_write=$control_dir/.tmp/.deepseek-worker-write-probe.$probe_run_id
  trap 'rm -f "$probe_link" "$probe_hardlink" "$probe_write"' EXIT
  ln -s "$credential_source" "$probe_link"
  secret_canary=$(/usr/bin/uuidgen)
  ORCH_WORKER_SECRET_CANARY=$secret_canary "$nono_bin" --silent run --no-audit \
    --profile "$nono_profile" \
    --workdir "$workspace" \
    --allow-cwd \
    --allow "$control_dir/.tmp" \
    --read "$harness_root" \
    --read "$node_runtime_root" \
    --read "$worker_skill_dir" \
    --read-file "$base_patch" \
    --read-file "$flat_ox_patch" \
    --read-file "$provider_patch" \
    --allow-domain "$allowed_domain" \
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
      credential_value=$(/usr/bin/printenv "$8")
      [ -n "$credential_value" ]
      case "$credential_value" in sk-*) exit 7 ;; esac
      node --input-type=module -e "
        import { pathToFileURL } from \"node:url\"
        const { scrubbedParentEnv } = await import(pathToFileURL(process.argv[1]))
        const env = scrubbedParentEnv()
        const credentialName = process.argv[2]
        if (env.ORCH_WORKER_SECRET_CANARY !== undefined || env[credentialName] !== undefined || !env.PATH) process.exit(8)
      " "$6" "$8"
      allowed=$("$5" why --self --json --host "$9")
      blocked=$("$5" why --self --json --host example.com)
      case "$allowed" in *"\"status\": \"allowed\""*) ;; *) exit 9 ;; esac
      case "$blocked" in *"\"status\": \"denied\""*) ;; *) exit 10 ;; esac
      printf sandboxed > "$3"
      [ "$(/bin/cat "$3")" = sandboxed ]
    ' sh "$credential_source" "$probe_link" "$probe_write" "$probe_hardlink" "$nono_bin" "$scrub_module" "$worker_skill_dir" "$credential_env_name" "$allowed_domain"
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
  if [ "$route_family" = ox ]; then
    DSH_PERMISSION_MODE="$permission" \
    DSH_OUTER_SANDBOX="$outer_sandbox" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    "$node_runtime_root/bin/node" "$cli" \
      --profile headless --patch "$base_patch" --patch "$flat_ox_patch" \
      --patch "$provider_patch" --dump-config >/dev/null
  elif [ -n "$route_overlay" ]; then
    DSH_PERMISSION_MODE="$permission" \
    DSH_OUTER_SANDBOX="$outer_sandbox" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    "$node_runtime_root/bin/node" "$cli" \
      --profile headless --patch "$base_patch" --patch "$route_overlay" \
      --dump-config >/dev/null
  else
    DSH_PERMISSION_MODE="$permission" \
    DSH_OUTER_SANDBOX="$outer_sandbox" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    "$node_runtime_root/bin/node" "$cli" \
      --profile headless --patch "$base_patch" --dump-config >/dev/null
  fi
  echo "deepseek-worker: ready"
  echo "route_id=$route_id"
  echo "harness_commit=$actual_commit"
  echo "provider=$model_provider"
  echo "model=$model"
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
  if [ "$route_family" = ox ]; then
    exec "$nono_bin" --silent run \
      --profile "$nono_profile" \
      --workdir "$workspace" \
      --allow-cwd \
      "$@" \
      --read "$harness_root" \
      --read "$node_runtime_root" \
      --read "$worker_skill_dir" \
      --read-file "$base_patch" \
      --read-file "$flat_ox_patch" \
      --read-file "$provider_patch" \
      --allow-domain "$allowed_domain" \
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
        node "$cli" --profile headless --patch "$base_patch" \
          --patch "$flat_ox_patch" --patch "$provider_patch" "$task"
  fi

  if [ -n "$route_overlay" ]; then
    exec "$nono_bin" --silent run \
      --profile "$nono_profile" \
      --workdir "$workspace" \
      --allow-cwd \
      "$@" \
      --read "$harness_root" \
      --read "$node_runtime_root" \
      --read "$worker_skill_dir" \
      --read-file "$base_patch" \
      --read-file "$route_overlay" \
      --allow-domain "$allowed_domain" \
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
        node "$cli" --profile headless --patch "$base_patch" \
          --patch "$route_overlay" "$task"
  fi

  exec "$nono_bin" --silent run \
    --profile "$nono_profile" \
    --workdir "$workspace" \
    --allow-cwd \
    "$@" \
    --read "$harness_root" \
    --read "$node_runtime_root" \
    --read "$worker_skill_dir" \
    --read-file "$base_patch" \
    --allow-domain "$allowed_domain" \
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
      node "$cli" --profile headless --patch "$base_patch" "$task"
fi

if [ "$tools_mode" = code ]; then
  exec env \
    DSH_PERMISSION_MODE="$permission" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    DSH_TOOLS_MODE=code \
    node --env-file="$deepseek_credential_env" "$cli" \
      --profile headless --patch "$base_patch" "$task"
fi

if [ -n "$route_overlay" ]; then
  exec env \
    DSH_PERMISSION_MODE="$permission" \
    DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
    DSH_TELEMETRY_MODE=DISABLED \
    node --env-file="$deepseek_credential_env" "$cli" \
      --profile headless --patch "$base_patch" --patch "$route_overlay" "$task"
fi

exec env \
  DSH_PERMISSION_MODE="$permission" \
  DSH_WORKER_SKILL_DIR="$worker_skill_dir" \
  DSH_TELEMETRY_MODE=DISABLED \
  node --env-file="$deepseek_credential_env" "$cli" \
    --profile headless --patch "$base_patch" "$task"
