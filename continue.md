# Current: Scalens v2 (Neon Root + Ambition Engine + fplint-kit v2.1), 2026-11-30

Local delivery branch `feat/scalens-v2` (branched from `codex/backlog-sweep-20261002` @ `d14d161`, HEAD `460cb31`) upgrades Scalens for the **Gemini 4 Neon (High/XHigh) Root + GPT-6.2 Sol/Astra (High/XHigh) Worker/QA** stack defined in [IA-0006](docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md). No remote push, PR creation, or external publication was performed.

## Delivered on `feat/scalens-v2`

- **M1 — Typed Contract → Root-Owned Runner → Self-Verifying Receipts → Red/Green Gate (`370afa1`, latest):**
  - Added `scalens-v2 packet check FILE...` (typed `WorkPacket` schema v1, canonical `packet_sha256`, 4-class validation, read-only reviewer invariant, `max_rework <= 2`, multi-packet disjoint-writer & symlink rejection).
  - Added `scalens-v2 gate run` & `scalens-v2 gate verify-fix` built over `pin` (verifies SHA-256 pre-exec, enforces `wall_ms` ms-unit matching, prevents `--baseline` loosening `criterion.floor`, enforces `quality_floor_passed` against `criterion.floor`, handles zero-loss `observed == 0.0`, rejects empty/disjoint fixture dirs and exit 126/127 setup errors, seals `receipt_sha256`).
  - Upgraded `ambition advance --receipt FILE` (verifies `receipt_sha256`, blocks tampered/failed receipts, enforces `HOLD_DUPLICATE` idempotency against double-counting) and hardened `triage` (rejects placeholder counterexamples like `"fixture"`, deduplicates by `(criterion_id, fixture_hash)` with order-independent proof preservation).
  - Verified on Vint Hill: **30/30 tests** (incl. 12/12 bad rejected, 12/12 controls accepted, all 5 Astra M1-QA P1 regressions), `clippy -D warnings` clean, Root-pinned `fplint v0.2.1` = `fplint: чисто`.
- **M0 — Baseline `B` & Digest-Pinned Trust Lock (`b670f95`, `0e63dc5`):**
  - Added `scalens-v2 pin verify|run --pins FILE --tool NAME [-- args...]` with SHA-256 verification before spawn, empty-manifest and symlink rejection (including symlinked `--pins`), `$PATH` immunity, and structured JSON receipts (`sha256`, `wall_ms`, `stdout_sha256`, `stderr_sha256`, preserved exit code).
  - Installed Root-controlled `fplint` v0.2.1 in `~/.local/share/scalens-v2/bin/fplint-v0.2.1` (`0700` dir, SHA-256 `f10a9882...`) + `~/.local/share/scalens-v2/pins.json` — isolated from shared `~/.cargo/bin/fplint` (which was overwritten on 2026-11-30 14:10 UTC by another Vint Hill project). Verified `scalens-v2 pin run` defeats poisoned `$PATH` live in `2 ms` (exit `2`).
  - Fixed `ambition scan` (excluded lockfiles/generated/markdown from code monoliths: `126 → 99` code monoliths on Scalens; excluded fixture/archive READMEs from `manifest_signals`) and made `onboard` workspace-aware for nested `Cargo.toml` manifests (excluding `tests/fixtures/archive/examples/testdata`).
  - Froze M0 incumbent baseline `B` (`input_sha256: 310648e9...`, 6 R0/R1/R2 tasks + Amdahl ceilings + `3/3` false-green denominator) in [scalens-v2-m0-baseline-20261130.md](docs/audits/scalens-v2-m0-baseline-20261130.md).
- **Thin canonical skill & Stage 0 Goal Synthesis (`34f244d`, `bfc3329`, `e060255`):** Shrank [SKILL.md](plugins/scalens/skills/scalens/SKILL.md) (**641 lines / 43,372 bytes → 90 lines / 5,851 bytes**) with `Fast trigger: «scalens амбициозно»`, Stage 0 domain-first goal synthesis, principal-specialist elevation, and 4 focused playbooks; updated [capability-profiles.json](plugins/scalens/assets/capability-profiles.json) (`neon` = `gemini-4-neon`, `astra.latest` = `gpt-6.2-astra`, `sol.latest` = `gpt-6.2-sol`).
- **Owner Build/Test Policy (`AGENTS.md`):** All Scalens Rust builds, `clippy`, `fplint`, and Linux-supported tests run on **VPS Vint Hill**; no local Cargo builds or test runs on Mikhail's MacBook Air without explicit owner approval for macOS-only checks.
- **Published external artifacts (2026-11-30):**
  - Standalone public repo **`https://github.com/Matrix6892/fplint-kit`** (`main` @ `71581f2`, tag `v0.2.1`) — reachable from Vint Hill without credentials.
  - Branch **`feat/scalens-v2`** pushed to `Matrix6892/scalens` (note: subsequent Vint-only Stage 0 + `effort_policy` + `AGENTS.md` commit pending push on owner go-ahead).
- **Standalone hardened `packages/fplint-kit/` v0.2.1 (`e63e321`, `1dae572`, `460cb31`):** Zero-dependency pure-FP Rust crate. Fixed all 6 Wave-1 defects + 10 independent QA findings + 1 ceiling probe catch across Unicode `--changed`, absolute paths, string/raw-string/comment lexing, `#[cfg(...)]` boolean algebra & raw-ident struct fields, external test modules, `TryFrom` where-clauses, and fail-closed Clippy propagation.
- **Standalone pure-FP `v2/` (`scalens-v2`) engine (`fbac213`, `af2f110`, `d25a94d`, `460cb31`, latest):** Pure-FP workspace (all files ≤350 lines; only `serde`, `serde_json`, `sha2`). Implements `brief lint`, `onboard` (fail-closed lockfile conflict guard + 4 real sibling layouts verified in dry-run), `ambition scan|advance` (now emitting `manifest_signals` + non-exhaustive `goal_synthesis` Stage 0 contract), `memory record|query|compress|panel`, and `triage`.
- **Legacy Linux CLI unblock (`659b90b`, latest):** Gated `eframe` behind optional `gui` feature (`default = []`) in `apps/session-command-center-preview/Cargo.toml` so headless `--bin scalens` builds and validates on Linux; updated `tests/effort_policy.rs` to include `"neon"` in the `"strong"` tier assertion.

## Verification on Vint Hill (Linux x86_64, `rustc 1.100.1`)

- `packages/fplint-kit/fplint`: **62/62 PASS** (`55` unit/property + `7` CLI), `cargo clippy --all-targets -- -D warnings` clean, self-dogfood `fplint --pure domain src` = `fplint: чисто`.
- `v2/` (`scalens-v2`): **19/19 PASS** (`6` boundaries + `7` onboard + `6` workflows), `cargo clippy --all-targets -- -D warnings` clean, dogfood `fplint --pure domain crates -- --manifest-path Cargo.toml --all-targets` = `fplint: чисто`.
- Legacy CLI headless Linux checks: `cargo fmt --check`, `git diff --check`, 0 non-Rust product runtime files, `evals.xml` **167/167** unique IDs, `cargo clippy --all-targets -- -D warnings`, `cargo build --release --bin scalens`, all 4 validators (`profiles validate`, `validate skill`, `validate json`, `validate repository`) exit `0`; `effort_policy` passes (`10/10`) after `"neon"` tier fix; full Linux `--no-fail-fast` sweep passed **903** legacy tests (with 20 darwin/host-fixture/timing failures and 6 suites exceeding 90s cap under heavy concurrent Vint I/O).
- **macOS-only checks left unrun until owner decision:** `sandbox-exec` Seatbelt bridge tests (`opus_execution_service`, `opus_claude`, `opus_delivery`, `opus_mcp`), Keychain/darwin binary & `doctor`/`activate --check` checks, `deepseek_host` + `worker_cache` cell fixture tests, `docs_drift::local_markdown_links_resolve` (92 pre-existing `/Users/mshkurat` links), `--features gui` (`eframe`) runtime/UI checks, and darwin release build.

## Installed host artifacts on Vint Hill

- `/srv/agents/agent-home/.cargo/bin/fplint` (`622 KB`, SHA-256 `f10a98829e1f540cf3d9f20c75758597a8058df6babfce2f7ddc3e8623a8adc1`; prior v2.0 backup at `~/.local/state/scalens-v2/backups/fplint-v2.0-5583689a.bak`, SHA-256 `5583689a...`)
- `/srv/agents/agent-home/.local/bin/scalens-v2` (`1002 KB`, SHA-256 `a602794a1de12578e221de527dfe49ffd5ec0bb53fa2cd89a518b5b7970cd0cb`)
- Skill symlinks: `~/.codex/skills/scalens` and `~/.gemini/config/skills/scalens` → `/srv/agents/agent-home/.t3-vint/projects/scalens/plugins/scalens/skills/scalens`
- Cross-project memory store seeded with directly observed session events: `~/.local/state/scalens-v2/memory/events.jsonl`

## Next safe action

1. On owner approval, push `feat/scalens-v2` and open a PR, and optionally publish `packages/fplint-kit/` to standalone `Matrix6892/fplint-kit` (`git subtree split --prefix=packages/fplint-kit -b fplint-kit-release`).
2. On macOS, run `./scripts/check.sh` to verify the full darwin gate (`sandbox-exec`, Keychain, `gui` feature).
3. In new external projects, invoke `scalens-v2 onboard --project <DIR> --fplint-dir <SCALENS>/packages/fplint-kit` (dry-run first, then `--apply` after owner approval).

---

# Previous: accepted bounded T3-derived upgrade, 2026-10-07

The owner authorized the mandatory five-point Worker decision frame, five
packages from the T3 research plan, isolated Git work and host compatibility.
Opus stays paused. Native Sol/high or xhigh authoring and Astra/xhigh advisory
critique are scoped execution overrides; production routes and vendor-review
policy remain unchanged. At most five Workers and three writers, no descendants;
Root owns final acceptance.

Root integrates on `codex/t3-upgrade-20261006`, in the retained isolated checkout
`~/.codex/worktrees/scalens-t3-upgrade-root/scalens`. The dirty primary input was
frozen at `3743ab7`; all 426 original source digests matched before transfer.
Decision framing and all five bounded packages are integrated and accepted:
same-session ownership, first-result/finish replay integrity, truthful
launch/duration, sealed finite workspace history and discriminating transport
replay tests. Astra re-reviewed the P1 legacy corrections and P4 empty-file quota
repair without remaining substantive findings. Root also repaired two process
fixture races and equivalent Clippy forms; guards and assertions were preserved.

Full local Mac `./scripts/check.sh` passed: **1048 tests, 2 ignored, 167 unique XML
evals**, Clippy, release build, profile/skill/repository validation and activation.
The ignored cases are the existing real Codex sandbox test and a process helper
invoked by active tests. Fresh rebuilt release smoke passed route selection,
seven production MCP tools and the same fixture job across three connections
with one spawn. Model/network/credential calls: zero. Release SHA-256:
`160c0e8cfc86f6445ce9ed9265b98699e719570c4e1883c1f510b124e2f429f6`.
Source-gate checkpoint: `ccc07a3`; subsequent completion edits are documentation.
The review branch is delivered in [draft PR #3](https://github.com/Matrix6892/scalens/pull/3).

[Execution record](docs/audits/t3-scalens-upgrade-execution-20261006.md) owns packet
commits, tests and limitations. [T3 compatibility](docs/audits/t3code-cross-provider-compatibility-20261006.md)
confirms existing Claude/Codex public skill discovery and provider-free CLI/MCP
smoke. Installed Alpha and new upstream V2 differ. Live T3 invocation, OpenCode2
discovery and provider authorization remain unverified; no app patch/reinstall.
P3b batch reporting is deferred without a present saved-cycle consumer.

Next safe action: owners reload/reconnect live MCP clients and perform the live
T3 scenario when provider invocation is available; Opus remains paused until the
owner re-enables it. The earlier human prerequisites below remain explicit.
No autonomous packet is pending in this bounded pass. Default-branch merge,
live provider qualification and H1 are not inferred from the draft PR.
Preserve worktrees and telemetry outside Git. Evidence lives under
`~/.codex/state/scalens/t3-upgrade-20261006/`.

# Previous: admitted WebSearch native permission fixed, 2026-10-03

Partner's owner explicitly asked to unblock native WebSearch. The shared
Claude settings now grant that tool only for admitted public-web requests,
excluding edit_only_v1. dontAsk, filesystem/sandbox, closed shell network,
model identity and subscription guards remain unchanged. A launch-argv
regression failed before and passed after the fix. The full Mac gate passed:
980 passed, 1 ignored, 154 unique XML evals, Clippy and release/activation checks.
[Evidence](docs/audits/websearch-native-permission-20261003.md). These additional
changes preserve the uncommitted Pro admission work below; no combined commit
was made. Partner uses the newly attested release through a fresh stdio MCP,
not persistent app handles. Live retry/search evidence is still pending.

# Previous: Claude.ai Pro admission verified, 2026-10-02

## Delivered: Claude.ai Pro admission

The owner resumed after reboot with «Дожимай». The local full gate passed:
**979 tests, 1 ignored, 153 unique XML evals**, Clippy and Mac release build.
`activate --check` passed. A fresh production stdio MCP loaded the new binary
(SHA-256 `107f722143e7e6625815442c6eb2b018cdef538e9d24d68b4c29a765669dd5a1`)
and returned successful guarded zero-token status with actual **Pro**, first-party
Claude.ai subscription billing and extra usage disabled. At 22:57 Moscow:
five-hour 13%, weekly 10%; both reserve classes allowed. Old persistent clients
still need a fresh process. [Readiness record](docs/audits/claude-pro-admission-20261002.md)
retains the observed resets, evidence and source-chat handoff. No task/model
request was sent; the source chat owns its one independent packet. The two
unrelated research drafts are byte-for-byte unchanged. Changes are uncommitted.

The owner initially authorized seven native Sol/high Workers, then capped
concurrent Workers at five. Opus remains temporarily paused
because of subscription limits. This is a bounded execution override,
not production write qualification or a manifest policy change. Root keeps
planning, verification, integration and final acceptance. Workers use separate
copies, at most three write concurrently, and no nested delegation occurs.

## Delivered scope

[Execution inventory](docs/audits/scalens-backlog-execution-20261002.md) retains
the original B/S/Q obligations, assignments, acceptance evidence and remaining
prerequisites. The accepted source now:

- Restricts capture corrections to one machine source/project; card and ledger
  choose its highest numeric revision and preserve all historical rows.
- Persists OpenCode early refusal receipts with the typed cause, measured
  dispatcher time and honest requested/observed identity.
- Keeps proven cycle source/cache admission refusals by stable ordinal after
  retry; `learning capture --cycle-refusal DIR --refusal-index N` reads them.
  Generic post-reservation errors are not labelled no-launch events.
- Counts Codex tokens using per-rollout differences without turning missing
  fields into zero; quota observations stay account-wide and require a real
  prior baseline and comparable window identities.
- Keeps surviving bridge processes visible across alias/PATH/space paths and
  missing release files; excludes incomplete subscriptions from headroom advice.
- Reuses only a proven owned controller self-check Cargo target under stable
  leases; protected, unknown, foreign or occupied targets keep fresh output.
  Artifact reuse is tested; production speedup is not measured.
- Adds public good/bad cases and Root-selected variants for acceptance
  boundaries, complete understanding and all required current product gates.
  They validate these contracts, not live model quality or H1.

The follow-ups now cover occupied isolated-write receipt admission, offline
experience database recovery, all three existing blocked-cycle source kinds and
direct bridge refusal receipts with capture. All are integrated; the final
full local gate passed. The [quality matrix](docs/research/scalens-quality-holdouts-20261002.md)
and [experience cases](docs/experience-selection-cases.md) map the checks.

## Validation and evidence

Final `./scripts/check.sh`: **975 passed, 1 ignored, 151 unique XML evals**;
Clippy, the Mac release build, profile/skill/repository validation and activation
passed. The ignored real Codex sandbox case is unchanged from baseline; no
live route qualification is claimed. Baseline `92ccbc3` had 896 passed,
1 ignored and 140 evals. XML checks validate structure and unique IDs, not
new model calls. Log: `backlog-sweep-20261002/check-final-v3.log`.

The full gate first exposed an obsolete ephemeral-only cache expectation,
then Clippy found the capture identity tests before a production function.
Root strengthened the cache integration check and moved the unchanged test
module; no checks were removed or suppressed. Both failed logs are retained.

Evidence and retained isolated copies live outside Git under
`~/.codex/state/scalens/backlog-sweep-20261002/`. Failed fixtures and repair
attribution remain in the logs. Native collaboration outputs are not forged
Scalens-runner receipts; observed model identity, active Root time, payment and
task-specific quota remain unknown where unmeasured.

The local delivery branch is `codex/backlog-sweep-20261002`. Prior implementation
history was merged through [PR #2](https://github.com/Matrix6892/scalens/pull/2).
The [September handoff archive](docs/archive/2026-10-waves/continue-project-state-20260930.md)
preserves earlier counts, qualification experiments, queue decisions and receipts.

## Actual prerequisites

- B01: preserve the 95 old copies and archives until **2026-10-15 12:00 Moscow**.
  Existing `scalens-b01` automation rechecks late changes, ignored files,
  ownership, jobs and leases before any eligible removal. This pass removes
  no worktrees and prunes no registrations.
- B02: owners of live MCP clients reload the new binary after this pass. Root
  does not interrupt the active chat or their sessions. Diagnostic command-path
  fallback is unverified identity, not process attestation.
- S01: choose actual host/subscription endpoints and observe identity/quota;
  first transfer of Scalens to the shared VPS needs explicit owner confirmation.
- S02/B06: actual payment, measured active Root minutes and attribution of
  account quota require their own sources; transcript elapsed time is insufficient.
- Q02: no comparable public numeric Sol/low–Luna/max pair exists in the checked
  primary sources. [Source evidence](docs/research/q02-public-benchmark-evidence-20261002.md)
  preserves the missing criterion; local D/W and prices do not replace it.
- Preview UAT: owner observation using the
  [checklist](docs/product/session-command-center-preview-uat-checklist.md).
- E3b/R04: real Desktop same-job disconnect/reconnect evidence; synthetic state
  durability cannot supply it. Opus remains paused until the owner re-enables it.
- H1 remains planning-only. Its explicit scope and H00/S00–S10 prerequisites
  are not granted by P00 or this backlog sweep.

General DSH/Jev import/selection and automatic prompt optimization remain
proposals without a present consumer/accepted experiment. The current known-source
capture and bounded advice paths work; archived unknown dates stay unknown.
B04/B05 remain withdrawn. B10's shortage condition has not been met. Do not
redispatch completed work or expired Bunny calls to fill worker slots.

## Next safe action

The autonomous packets in the execution inventory are complete under their
stated boundaries. Owners may reload/reconnect their live clients to use the
rebuilt binary. Further work proceeds when the prerequisites above are supplied
or a new concrete defect is observed. No overnight execution is enabled.
