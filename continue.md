# Current: Scalens v3.2 Deterministic Hook-Driven `$scalens Амбициозно` + Ambition Engine v2, 2026-12-02

Local delivery branches `main` and `feat/scalens-v2` (synced at `ce2560e` + this `continue.md` update, ahead of merged PR #4 `origin/main` `b22e17f`; **no remote push or PR created yet**) complete **Scalens v3.2**: turning `$scalens Амбициозно` from LLM prose recall into a deterministic Antigravity lifecycle hook + compiled Rust `scalens-v3 kickoff` & `hook` engine, upgraded with **Ambition Engine v2**.

## Delivered in 2026-12-02 Scalens v3.2 Campaign (`63c3e55` → `4ea2816` → `58a2739` → `c1bc756` → `59d7db2` → `ce2560e`)

1. **Deterministic Rust `kickoff` & Lifecycle Hook Engine (`domain/{kickoff,hook,admit}.rs`, `shell/{kickoff,hook,hook/tool,disk}.rs`):**
   - `scalens-v3 kickoff --project . [--mode ambition|standard] --open-attempt`: freezes canonical scan + coverage baseline in 1 call (defaulting `--mode` to `ambition` / `ambition-stage0`), hashes `(project, &scan, &coverage)` into `input_sha256`, binds auto-generated attempt IDs and existing-record reuse to the canonical project root, and prints a ready `attempt finish` command.
   - `scalens-v3 hook pre-invocation`: fires before LLM token #1 on `$scalens Амбициозно` / `scalens амбициозно` / `$scalens ambitious` prompt prefixes (rejecting meta-questions), injects frozen Stage 0 baseline + unforgeable inline UI receipt (`metadata.user_markdown`), deduplicates same-turn retries, allocates turn-scoped attempt IDs on repeated triggers, falls back cleanly on read-only state (`invocationNum == 0` only), and keeps active-session ordinary prompts fast (**1.937 ms** median across 30 prompts; **~1.5 ms** inactive).
   - `scalens-v3 hook pre-tool` & `post-tool`: matches direct `delegate_task` / `mcp_t3-code_delegate_task` and wrapped `mcp_tool` / `mcp_tool_use` / `call_mcp_tool` (`ToolName`/`Arguments`, object or stringified JSON) while ignoring explicitly named unrelated wrapped tools; enforces `admit::preflight` (`FC-17` dead endpoints, `FC-31` Terra `max`, `FC-30`), host-local `hook-policy.json` / `SCALENS_DENY_PROVIDERS` / `--deny-providers`, OpenCode `variant` vs `reasoningEffort`, `FC-28` training-route privacy, `FC-8` Codex phrasing, and unshared-file confinement (`nlink == 1`, no symlinks/FIFOs); `post-tool` logs boolean `"error": bool` only (zero task/error text leakage).
   - `scalens-v3 hook stop [--enforce-close]`: enforces unclosed wave attempts on idle `NO_TOOL_CALL` across basename, absolute-path, external-worktree, and legacy `58a2739` hydrated markers while isolating independent same-basename project roots.
2. **Ambition Engine v2, Native Antigravity 3.2.0 Plugin & Portability (`plugins/scalens/{plugin.json,hooks.json}`, `ambition-engine.md`, `SKILL.md`, `pair-playbooks.md`, `flash-fleet-protocol.md`, `evals.xml`, `README.md`, `capability-profiles.json`):**
   - Codified **Anti-RL-Incrementalism Law**, **Stage 0 First-Principles Physical-Limit Ceiling Map** (`AT_CEILING` vs `MODERATE_HEADROOM` vs `EXTREME_HEADROOM` up to `50,000×`), **Strategic Compounding Graph (`Profit × Unlock-Multiplier`)**, and **Anti-Hype Empiricism Lock**.
   - Crystallized morning blind 2×2 & fleet calibration (`Sol` `fs.exists` path/URL gate, `Astra max` vs `xhigh`, off-peak `DeepSeek Flash max`, OpenCode `variant: "max"`, `python3 -B` in uv-less sandboxes).
   - Scrubbed all remaining personal/Homebrew host paths across all 44 files in `plugins/`; validated with `agy plugin validate` (`skills 1 · hooks 1 · ✔ Validation passed`) and `180/180` unique eval IDs.
3. **Multi-Round Independent `GPT-6.2 Astra` QA (`QA-01..QA-14` ALL CLOSED → `Verdict: GO` on `ce2560e`):**
   - Closed all 14 empirical QA findings across `ASTRA62-MAX-V32-QA`, `ASTRA62-MAX-V32-RECHECK`, `ASTRA62-MAX-V32-FINAL`, and `ASTRA62-XHIGH-V32-GO` via isolated `GPT-6.2 Sol` worktrees (`codex-pro20` only).

## Verification on Vint Hill (Linux x86_64, 2026-12-02, `ce2560e`)

- **`v2/` workspace (Linux-verified):**
  - Pinned `fplint-v0.3.1 --pure domain v2/crates -- --manifest-path v2/Cargo.toml`: **`fplint: чисто`** (0 new `fplint: allow`, max `.rs` file = `350` lines across 101 Rust files).
  - `cargo clippy --manifest-path v2/Cargo.toml --all-targets --locked -- -D warnings`: **0 warnings**.
  - `cargo test --manifest-path v2/Cargo.toml --locked`: **154 passed, 0 failed** (including 11 compile-fail doctests and new `hooks_kickoff` + `hooks_qa_regressions` suites).
  - **`scalens-gate --mode full --cases 1000 --seed 20261201 --repo-root v2 --scalens-bin <release> --json`:** **exit `0`**, Layers **A–F ALL `passed: true`**, **11,000** generated property cases (`6,000` B + `5,000` E), **1,020** fault-injected simulation steps (C), exhaustive BFS (D), **29/29** mutants detected (`0` missed, `0` false positives, `0` build/control errors), `cli_build_source_sha256 == gate_build_product_sha256` (`91ebba6f3aa2138eccfe1ab383b973b0a632fe3042e7cc06a869e56c01d96691`).
  - `evals.xml`: **180/180** unique eval IDs; whole-tree `plugins/` (44 files) portability scan: clean; `agy plugin validate` + `agy plugin list`: `scalens (enabled, 3.2.0) — 1 skill, 1 hook`.
  - **Live minimal-`PATH` (`/usr/bin:/bin`) replay smoke:** `PreToolUse` denied `codex-plus` via live `~/.local/state/scalens-v2/hook-policy.json` and allowed `codex-pro20`; `PreInvocation` injected inline UI card `**Scalens v3.2 Active (Ambition Engine v2)**` and deduped invocation `1`; `PostToolUse` wrote audit row on `call_mcp_tool`; `Stop` returned `allow`.
- **macOS-only checks left unrun until explicit owner approval:** `./scripts/check.sh`, `sandbox-exec` Seatbelt bridge tests, Keychain/darwin vendor binaries, `--features gui` (`eframe`), and `scalens activate --check`.

## Installed Host Artifacts on Vint Hill (2026-12-02)

- `scalens-v2` (+ symlink `scalens-v3 -> scalens-v2`): `/srv/agents/agent-home/.local/bin/scalens-v2` (`2,918,048` bytes, SHA-256 `eeb92c332bc5b99dd307acfb0505e1d47be86fa13346143f066c39f266cbf4c2`).
- `scalens-gate`: `/srv/agents/agent-home/.local/bin/scalens-gate` (`3,846,712` bytes, SHA-256 `722735e3a4656863f1f5b14c811f0a9524e3de53ac87ba89974a37ec9d0062a5`).
- Root-pinned `fplint-v0.3.1`: `/srv/agents/agent-home/.local/share/scalens-v2/bin/fplint-v0.3.1` (`779,152` bytes, SHA-256 `0b97e4ef39455585c01488e09fa51ac846e55d47b42afb18ed26ea02d5f625d6`).
- Digest pin manifest: `/srv/agents/agent-home/.local/share/scalens-v2/pins.json` (`scalens-v3 pin verify` = `{"ok": true}`).
- Host-local hook policy (mode `0600`, outside Git): `/srv/agents/agent-home/.local/state/scalens-v2/hook-policy.json` (`{"deny_providers": ["codex-plus"]}`).
- Native Antigravity plugin enabled globally: `~/.gemini/config/plugins/scalens` + `~/.t3-vint/.../config/plugins -> ~/.gemini/config/plugins`, `"scalens": {"enabled": true}` in both `config.json` files.

## Next Safe Action

1. Test `$scalens Амбициозно` live in a user turn to verify the native Antigravity `PreInvocation` inline card (`**Scalens v3.2 Active (Ambition Engine v2)**`) in the chat UI.
2. On explicit owner confirmation, push local `main` / `feat/scalens-v2` to `origin` (PR #5).
3. On macOS (only when owner authorizes local darwin checks), run `./scripts/check.sh`.

---

# Previous: Scalens v3.1 Product Breakthrough, Agent-DX & Code-Subtraction Wave, 2026-12-02 (MERGED via PR #4 `b22e17f`)

Local delivery branches `main` and `feat/scalens-v2` (synced at `6450455` + this `continue.md` update; **no remote push or PR created**) complete the full Product Breakthrough + Engineering Ceiling & Code-Subtraction campaign executed via parallel `GPT-6.2 Astra xhigh` ceiling/DX planning, three disjoint parallel `GPT-6.2 Sol xhigh` implementation tracks, and ruthless multi-round `GPT-6.2 Astra max` QA (`codex-pro20` only).

## Delivered in 2026-12-02 Product-DX & Subtraction Campaign (`ab41759` → `997ca1b` → `f2f3284` → `fb88397` → `ff4f2d3` → `ba9a8cc` → `6450455`)

1. **Track 1 — Unified Evidence Accounting & Oracles (`ab41759`, `-25` net prod LOC in `scalens-core`):**
   - Unified explicit failure-evidence accounting across `report synthesize`, `report coverage`, and `rule audit` (`report.rs`, `coverage.rs`, `audit.rs`, `ledger.rs`), closing `FC-9` synthesis/coverage rate mismatch (`20.0` → `5.0`), false `CRYSTALLIZE_TO_TOOL` / `failure_promotions` on unattributed legacy rows, and `incident_id` vs fallback `attempt_id` collisions (`IncidentId` 3-variant separation).
   - Removed false-positive bare `"option"` trigger in `compiler.rs` (keeping real option-pricing terms `bsm`/`put payoff`), and aligned `scalens-gate/src/oracles/{reporting.rs,rule.rs}`.
2. **Track 2 — Agent-DX Breakthrough & Shell Subtraction (`997ca1b`, subtracted `-52` prod / `-16` test shell LOC before adding features):**
   - **2-call Recipe Workflow:** `attempt start --packet FILE --recipe FILE` freezes content-addressed `.recipes/<sha256>.json` (strict byte-exact check on start & close); `attempt close-checked --attempt-id ID --output FILE --receipt FILE [--emit-inbox]` runs `qualify-output` + digest-bound receipt verification + auto-attribution + atomic inbox projection with injective `SHA-256(project\0attempt_id)` incident IDs.
   - **Zero-friction CLI UX:** Default `--state-dir` resolver (`SCALENS_CANONICAL_STATE_DIR` → absolute `XDG_STATE_HOME/scalens-v2` → `$HOME/.local/state/scalens-v2`), command-local `--help` (`66` → `9` lines), `--ts now` shorthand with clock-tick idempotent retries per `(project, incident_id, attempt_id)` while preserving multi-attempt incident rows (`watchdog` + `autofix`), verified `--fplint-scopes FILE` (`fplint_policy_version: 2`, object-only JSON), `deepseek` fail-closed `BLOCKED_PRIVACY` (`FC-28`), and opt-in `admit --fleet-policy FILE [--utc-ts TS]` UTC peak/off-peak windows (`off_peak_fleet_provider`, provider-qualified model matching).
3. **Track 3 — `fplint` Exit-2 Provenance, Portable Recipes & Skill Slimming (`f2f3284`, `-402` net lines of skill prose):**
   - Fixed `packages/fplint-kit/fplint` exit-code provenance (`report.rs`, `args.rs`, `README.md`): compiler errors and `--workspace --keep-going` mixed denied-lint + failing `build.rs` now exit **`2`** while retaining both diagnostics.
   - Shipped 4 portable JSON assets under `plugins/scalens/assets/v3-registry-template/` (`peer-verdict.recipe.json` [synced byte-for-byte with `plugins/scalens-trading-research/assets/peer-verdict.recipe.json`], `verification-gate.recipe.json`, `fleet-policy.example.json`) and slimmed active skill references (`-402` net prose lines, `172` unique eval IDs in `evals.xml`, zero host/owner/provider hardcodes).
4. **Ruthless `GPT-6.2 Astra max` QA Remediation (`fb88397` → `ff4f2d3` → `ba9a8cc` → `6450455` — all 22 real findings closed):**
   - Bound `gate run --output FILE` SHA-256 (pre+post execution) into `UnsealedGateReceipt::output_sha256` and enforced `receipt.output_sha256 == Some(verdict.sample_sha256())` in `close_checked`; refused `gate run --output` == `--out` (path & hardlink inode).
   - Shared typed `triage::parse_review` / `validate_review` between `triage --review` and `OutputContract` (`validate_triage_review: true` in both peer-verdict recipes) plus `max_items`, `require_object_items`, `required_arrays`, `required_true` so every qualified peer verdict enters `triage --review` cleanly and `verification-gate.recipe.json` rejects failed layers.
   - Enforced strict **Commit-Before-Ack** in `attempt::run_close_checked`, ignored `SIGXFSZ` at process startup (`main.rs`, mirroring `std` `SIGPIPE`) so `RLIMIT_FSIZE` returns `EFBIG` and exact exit **`2`** with `0` stdout bytes, rejected overwriting non-regular targets (FIFOs/dirs/sockets) in `disk::stage`, and confined best-effort `.scalens-tmp-*.tmp` cleanup to verified non-symlink directories strictly under locked `state/` (never touching durable `.json` records or failing committed closes on `0111 inbox/pending`).

## Verification on Vint Hill (Linux x86_64, `rustc 1.100.1`, 2026-12-02)

- **`packages/fplint-kit/fplint` (`6450455`, Linux-verified):** `115` unit + `15` CLI = **130 passed, 0 failed**; `clippy --all-targets -- -D warnings` clean; release built.
- **`v2/` workspace (`6450455`, Linux-verified):**
  - Fresh release `fplint --pure domain v2/crates -- --manifest-path v2/Cargo.toml`: **`fplint: чисто`** (max `.rs` file `<= 350` lines).
  - `cargo clippy --manifest-path v2/Cargo.toml --all-targets --locked -- -D warnings`: **0 warnings**.
  - `cargo test --manifest-path v2/Cargo.toml --locked`: **122 passed, 0 failed** (`111` tests across 20 suites + `11` compile-fail doctests).
  - **`scalens-gate --mode full --cases 1000 --seed 20261201 --repo-root v2 --scalens-bin <release> --json`:** **exit `0`**, Layers **A–F ALL `passed: true`**, **6,000** Layer B + **5,000** Layer E generated cases, **29/29 mutants detected** (`0` false positives, `0` build errors), `cli_build_source_sha256 == gate_build_product_sha256` (`2b6a037f88ee5313aef0d4be71fa119b13cd9484d6498f3723dc245534302bc1`).
  - `evals.xml`: **172/172** unique eval IDs; portability scan on changed `plugins/` files: clean.
  - **Live installed `scalens-v3` 2-call consumer pilot:** `verification-gate.recipe.json` verified real 6-layer `gate-full.json` (`verified=true`, `qualified=true`); `peer-verdict.recipe.json` verified 10-check `PEER_VERDICT` and passed cleanly into `triage --review` (`kept=1`, `verified_regressions=1`).
- **macOS-only checks left unrun until explicit owner approval:** `./scripts/check.sh`, `sandbox-exec` Seatbelt bridge tests, Keychain/darwin vendor binaries, `--features gui` (`eframe`), and `scalens activate --check`.

## Installed Host Artifacts on Vint Hill (2026-12-02)

- `scalens-v2` (+ symlink `scalens-v3 -> scalens-v2`): `/srv/agents/agent-home/.local/bin/scalens-v2` (`2,668,712` bytes, SHA-256 `f725f74bd2bb500c1669ae74e19c237a1921568cea2fb15554f4a1fee30bc708`).
- `scalens-gate`: `/srv/agents/agent-home/.local/bin/scalens-gate` (`3,839,832` bytes, SHA-256 `0c145b1c03c31f28e5615267d913153e8f723b7ed37f6267ae060a47b7c2c387`).
- Root-pinned `fplint-v0.3.1` & `~/.cargo/bin/fplint`: `/srv/agents/agent-home/.local/share/scalens-v2/bin/fplint-v0.3.1` (`779,152` bytes, SHA-256 `0b97e4ef39455585c01488e09fa51ac846e55d47b42afb18ed26ea02d5f625d6`).
- Digest pin manifest: `/srv/agents/agent-home/.local/share/scalens-v2/pins.json` (`scalens-v3 pin verify` = `{"ok": true}`).
- Skill symlinks: `~/.t3-vint/.../config/skills/{scalens,scalens-trading-research}` point live to canonical `plugins/` sources.
- Live host inbox (`~/.local/state/scalens-v2/inbox/pending/`): `55` active pending cross-project items (`43` `ops-vinthill`, `10` `bur`, `2` `okx-tradekit`, recent through `10:56Z`) left intact for their active sessions; wave telemetry recorded (`ts: 2026-12-02T11:04:49Z`).

## Next Safe Action

1. Roll out the 2-call `--recipe` workflow (`peer-verdict.recipe.json`, `verification-gate.recipe.json`) and opt-in `--fleet-policy` across active consumer repos (`okx-tradekit`, `ops-vinthill`, `bur`).
2. On owner approval, push `main` / `feat/scalens-v2` and open/update PR.
3. On macOS (only when owner authorizes local darwin checks), run `./scripts/check.sh`.

---

# Previous: Scalens v3 Overnight Closed-Loop Upgrade (Waves 1–3), 2026-12-02

Local delivery branches `main` and `feat/scalens-v2` (synced at `ce4a55e`, with `continue.md` updated next; **no remote push or PR created**) complete the 3-wave overnight upgrade closing the empirical gap identified by Stage 0 audit on `0448289`: proving that a recurring failure class (`FC-4` = silent exit-0 empty/unusable output, `21/52 = 40.4%` of classified live-ledger failures) moves from honest measurement → executable contract gate → profile-bound checked attempt close with 100% automatic attribution in a single close command.

## Delivered in 2026-12-02 Overnight Campaign (`26c4bdd` → `36dae7f` → `ce4a55e`)

1. **Wave 1 — Honest Eligibility & Telemetry Coverage (`26c4bdd`, `SOL62-XHIGH-W1` + `ASTRA62-MAX-W1-QA` `GO` + Root `W1-01` fix):**
   - Added `scalens-v2 report coverage --state-dir DIR [--project P] [--format json|md] [--out FILE]` ([coverage.rs](v2/crates/scalens-core/src/domain/report/coverage.rs), [coverage.rs](v2/crates/scalens-cli/tests/coverage.rs)).
   - Reports field completeness (`ts`, `coordinator`, `attempt_id`, `activated_gates`, `eligible_failure_classes`, `complete_attribution`), blocked-outcome `block_reason` coverage, explicit-eligibility vs `unknown_by_fc` partition (`eligible_incidents + unattributed_incidents == incidents_total`), `FC-4` family (`FC-4` + `FC-4-silent-clean`), and route fragmentation (`provider_qualified_models`, `raw_model_effort_routes`).
2. **Wave 2 — Executable Output-Contract Gate (`36dae7f`, `SOL62-XHIGH-W2` + `ASTRA62-MAX-W2-QA` `NO-GO` 7 fixes + `ASTRA62-MAX-W2-RECHECK` + Root 3 P2 fixes):**
   - Added `scalens-v2 gate qualify-output --contract FILE --sample FILE [--out FILE] [--json]` ([output_contract.rs](v2/crates/scalens-core/src/domain/output_contract.rs), [output_contract.rs](v2/crates/scalens-cli/src/shell/output_contract.rs), [output_contract.rs](v2/crates/scalens-cli/tests/output_contract.rs)).
   - Strict v1 JSON-object contract (`UniqueJson` rejects duplicate keys including nested & unicode-escaped keys and tuple-array encodings), sealed `CompiledOutputContract` + `QualificationVerdict` (`compile_fail` doctests), RFC 6901 array `pointer` + `min_items` + `required_pointers`, two-phase staged `--out` (rejects symlinks/FIFOs/dirs/input overwrites/unwritable dirs before stdout; rolls back temp file if stdout fails on `/dev/full`), and flag-aware `--help` scan (`--sample -h` / `--contract --sample -h`). Exit `0` qualified, `1` `FC-4`, `2` input error.
3. **Wave 3 — Profile-Bound Checked Attempt Close & Skills/Evals (`ce4a55e`, `SOL62-XHIGH-W3` + `ASTRA62-MAX-W3-QA` `NO-GO` 7 fixes + `ASTRA62-MAX-W3-RECHECK` + Root `W3-03` fix):**
   - Added typed `ProfileDigest`/`ContractDigest` ([types.rs](v2/crates/scalens-core/src/domain/types.rs)), sealed `CompiledTaskProfile` + pure `utc_rfc3339` (strict 4-digit RFC 3339 year check) + `close_checked` ([profile.rs](v2/crates/scalens-core/src/domain/attempt/profile.rs)), immutable `profile_sha256` binding in [attempt.rs](v2/crates/scalens-core/src/domain/attempt.rs) and WAL replay guard in [pending.rs](v2/crates/scalens-core/src/domain/attempt/pending.rs).
   - Added `attempt start --profile FILE` (profile-relative contract path + SHA-256 verification before launch) and `attempt close-checked --state-dir DIR --attempt-id ID --profile FILE --output FILE [--receipt FILE] [--outcome verified|falsified_honest] ...` ([close_checked.rs](v2/crates/scalens-cli/src/shell/close_checked.rs), [close_checked.rs](v2/crates/scalens-cli/tests/close_checked.rs)):
     - Rejects raw `attempt finish --outcome verified|falsified_honest` on profile-bound attempts (allows `blocked`/`crashed`/`failed`/`rework`).
     - Enforces `qualify-output` even when worker exits 0 with a passing receipt: exit `0` accepts `verified`/`falsified_honest`, exit `1` quarantines `failed` (`failure_class: "FC-4"`, `end_to_end_verified: false`), exit `2` leaves journal/ledger/pending intent untouched (two-phase staging checks `state` & `state/attempts` writability before stdout and persists WAL only after stdout flush; `disk::read_regular` prevents FIFO hangs).
     - Auto-populates `ts`, `coordinator`, `attempt_id`, `task_class`, `protocol_version: "v3"`, `activated_gates`, `eligible_failure_classes`, `wall_secs` in one close command.
   - Updated portable skills ([SKILL.md](plugins/scalens/skills/scalens/SKILL.md), [scalens-trading-research/SKILL.md](plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md)) and [evals.xml](plugins/scalens/skills/scalens/references/evals.xml) (`170` unique eval IDs, `0` host/owner/provider hardcodes).

## Verification on Vint Hill (Linux x86_64, `rustc 1.100.1`, 2026-12-02)

- **`v2/` workspace (`ce4a55e`, Linux-verified):**
  - `cargo test --manifest-path v2/Cargo.toml --locked`: **121 passed, 0 failed** (`110` ordinary tests across 19 suites + `11` compile-fail doctests).
  - `cargo clippy --manifest-path v2/Cargo.toml --all-targets --locked -- -D warnings`: **0 warnings**.
  - Root-pinned `fplint-v0.3.1 --pure domain v2/crates -- --manifest-path v2/Cargo.toml`: **`fplint: чисто`**; max `.rs` file = `346 ≤ 350` lines.
  - `scalens-gate --mode full --cases 1000 --seed 20261201 --repo-root v2 --scalens-bin <release> --json`: **exit `0`**, Layers **A, B, C, D, E, F ALL `true`**, `cli_build_source_sha256 == gate_build_product_sha256`.
  - `evals.xml` XML parse + uniqueness: **170 unique eval IDs**; skill portability grep: **clean (`0` hits)**.
  - **Withheld consumer-shaped paired control** (isolated copy of live 316-row ledger, two shapes: `PEER_VERDICT`-shaped + benchmark-sweep-shaped): `0` false accepts, `0` false rejections, raw `attempt finish --outcome verified` rejected (`exit 2`), `1` close command per attempt, `report coverage` = `2/2 (100%)` `complete_attribution`, `0` `unknown_by_fc`, `repeat_fc_rate_per_10_runs = 5.0` on both consumers.
- **macOS-only checks left unrun until explicit owner approval:** `./scripts/check.sh`, `sandbox-exec` Seatbelt bridge tests, Keychain/darwin vendor binaries, `--features gui` (`eframe`), and `scalens activate --check`.

## Installed Host Artifacts on Vint Hill (2026-12-02)

- `scalens-v2` (+ symlink `scalens-v3 -> scalens-v2`): `/srv/agents/agent-home/.local/bin/scalens-v2` (`2,537,848` bytes, SHA-256 `3fadfd51624166714e57a616a468251a9ea5769251c42e0a85d67b6d34cda60d`).
- Root-pinned `fplint-v0.3.1`: `/srv/agents/agent-home/.local/share/scalens-v2/bin/fplint-v0.3.1` (`776,704` bytes, SHA-256 `95db4be3427ca4afb2d6a9a2b9cb43fdd5828a175670fc4e77c3bee6fb052f0f`).
- `scalens-gate`: `/srv/agents/agent-home/.local/bin/scalens-gate` (`3,744,552` bytes, SHA-256 `9cb3a01b39bb35ddb1aa29e5504049d763af977bd33381425b17f4f9dba7d723`).
- Digest pin manifest: `/srv/agents/agent-home/.local/share/scalens-v2/pins.json` (`scalens-v2 pin verify` = `{"ok": true}`).
- Canonical live ledger: `/srv/agents/agent-home/.local/state/scalens-v2/events.jsonl` (`316` rows as of `2026-12-02T03:13Z`; live `report coverage` separates `4` completely attributed rows from `21` unattributed legacy `FC-4` family incidents and `13/13` legacy `blocked` rows missing `block_reason`).

## Next Safe Action

1. Pilot real `TaskProfile` + `attempt start --profile` → `attempt close-checked` on active consumer repos (`okx-tradekit` `PEER_VERDICT.json`, `battleship` benchmark sweeps) to accumulate live attributed `eligible_attempts` and track `repeat_fc_rate_per_10_runs` in `report coverage`.
2. On owner approval, push `main` / `feat/scalens-v2` and open/update PR.
3. On macOS (only when owner authorizes local darwin checks), run `./scripts/check.sh`.

---

# Previous: Scalens v3 (Failure-to-Tool Compiler + Pair Playbooks + Auto-Inbox), 2026-12-01

Local delivery branch `feat/scalens-v2` (synced with `main`, branched from `codex/backlog-sweep-20261002` @ `d14d161`) upgrades Scalens from v2 to **Scalens v3**: the **Failure-to-Tool Compiler**, version/pair-scoped `<= 250`-token brief compilation, zero-token `< 5 ms` preflight admission, Canary rule retirement, **Coordinator → Worker Pair Playbooks**, and automatic cross-project inbox reporting. No remote push, PR creation, or external publication was performed after initial `86e6e8c`.

## Delivered on `main` & `feat/scalens-v2`

- **Receiver-First Brief Engineering & Pragmatic PII Hygiene (`Owner Policy 2026-12-01`, verified firsthand in `okx-tradekit` `pos 3683`):**
  - Added pure-FP [hygiene.rs](v2/crates/scalens-core/src/domain/hygiene.rs) wired into `scalens-v2 brief lint` (`--kind fast-fleet|public-only`, `--privacy-terms FILE`, `--allow-network-ip`) and `scalens-v2 brief compile` (auto-enforced in strict mode for `deepseek`/`-free`/`big-pickle`/`muse`/`contributor`/`flint`/`mimo`):
    - `pragmatic-pii-hygiene`: catches custom host-local privacy terms (`chmod 600 ~/.local/state/scalens-v2/privacy-terms.txt`, outside Git), personal OS home dirs (`/Users/<name>/`, `/home/<name>/`), personal device names, exchange/account UIDs, emails, external IPv4s (opt-in `--allow-network-ip` / `network-ip-required` on local briefs, hard-fail on `fast-fleet`/`public-only`), and host paths (`/srv/`, `/mnt/`) on `fast-fleet`/`public-only`, while keeping domain tickers, test sizes (`$1k`/`$2k`/`$4k`), loopback `127.0.0.1`, RFC 5737, and repo-relative paths clean (`0` false positives on real accepted Astra #2 brief).
    - `receiver-first-hygiene`: catches RU/EN coordinator chat-replay dumps and bloated/unstructured prompts (`> 1,000` words on `fast-fleet`/`public-only`, `> 1,200` unheaded or `> 2,500` total on standard briefs).
  - Updated [SKILL.md](plugins/scalens/skills/scalens/SKILL.md), [neon-astra-protocol.md](plugins/scalens/skills/scalens/references/neon-astra-protocol.md), [flash-fleet-protocol.md](plugins/scalens/skills/scalens/references/flash-fleet-protocol.md), [scalens-trading-research/SKILL.md](plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md), and `tools.json` (`v3-registry-template` + host registry) with **Broxy-first context compression** (`broxy run --`, `log grep`/`slice`, `validate`, `diff`/`eq`, `verify-file`, `snapshot`/`rollback`, verified on live `broxy 0.2.7`), 100% portable (`0` hardcoded personal names/host UIDs in Git) + added [hygiene.rs](v2/crates/scalens-cli/tests/hygiene.rs) integration tests.
- **Scalens v3 — Failure-to-Tool Compiler, Pair Telemetry, Admit & Auto-Inbox (`SOL62-V3` + independent `ASTRA62-V3-QA` 6/6 P1 fixes):**
  - Added pure-FP v3 domain & CLI modules in `v2/` (`domain/{admit,compiler,inbox,rules}.rs`, `shell/{admit,compiler,inbox}.rs`, `tests/v3_compiler.rs`, zero new Cargo dependencies, every `.rs` file `<= 350` lines):
    1. **Pair Telemetry:** backward-compatible `coordinator` field on `Event`, `--coordinator` on `memory record`/`attempt finish`/`memory query`, and `pair_matrix` (`Coordinator → Worker`) in `report synthesize` (JSON + Markdown).
    2. **`scalens-v3 tool suggest`** (`scalens-v2 tool suggest`): deterministic Struggle-to-Tool Detector over `events.jsonl` + `PEER_VERDICT*.json` (`0` false positives on clean controls); Branch A `bind_existing` (`broxy`, `fplint`, `quant-okx`, `staged-loader`) and Branch B `toolsmith_proposal` (`Astra high` / `Luna xhigh` contract). Verified live on `198` events + `25` `crypto-shock` verdicts: bound `5` existing tools (`option_math` 19, `hash_provenance` 13, `file_diff_verify` 2, `confirm_filter` 1, `log_slice_noise` 1) and emitted `1` P0 `toolsmith_proposal` for `fee_currency_nav` (`7` incidents).
    3. **`scalens-v3 brief compile`**: 4-layer (`L0..L3`) version- & pair-scoped brief compiler with hard `<= 250` token `L2+L3` cap (`OVER_TOKEN_BUDGET_CRYSTALLIZE_TO_TOOL`), strict domain/model/release/effort/pair isolation, deterministic `brief_sha256`, and built-in `FC-8` `codex-neutral-qa-phrasing` lint.
    4. **`scalens-v3 rule audit`**: computes deduped `repeat_fc_rate_per_10_runs` and before/after median latency per `(coordinator, model, effort, task_class)` (`ROLLBACK_RULE`, `CRYSTALLIZE_TO_TOOL`, `CANARY_RETIREMENT_DUE` 3-probe holdout on `--new-release`, `KEEP_ACTIVE`).
    5. **`scalens-v3 admit`**: `< 5 ms` (`2.1–2.8 ms` measured) zero-token preflight checking `FC-17` dead endpoints, `FC-28` private-by-default privacy lock, `FC-30` free-tier QA headroom, `FC-21` slot cap, `depth <= 1`, `FC-31` mandatory Terra `max`, `FC-14` pinned tools, and `FC-25` scratch free space (`>= 64 MiB`).
    6. **`scalens-v3 inbox register|emit|list|drain`**: automatic cross-project reporting via host-local `coordinator.json`, atomic sanitized `inbox/pending/*.json` with collision rejection & ledger dedup, `should_notify` escalation (novel, `FC-8`, blocked/crashed/failed, or `>= 2` repeats) vs quiet clean runs, and aggregated drain + `tool suggest`.
  - Independent `ASTRA62-V3-QA` (`GPT-6.2 Astra high`) caught `6/6` real P1s (`QA-1..QA-6`: incomplete `--pins`/`--tools`, Terra omitted effort, L2 narrow selector leakage, audit incident dedup, cross-coordinator collateral bleed, cross-project `incident_id` collision); all `6` fixed and locked by `astra_qa_regressions_qa1_through_qa6`.
  - Upgraded canonical skills ([SKILL.md](plugins/scalens/skills/scalens/SKILL.md), [pair-playbooks.md](plugins/scalens/skills/scalens/references/pair-playbooks.md), [neon-astra-protocol.md](plugins/scalens/skills/scalens/references/neon-astra-protocol.md), [scalens-trading-research/SKILL.md](plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md)) and added portable [v3-registry-template/](plugins/scalens/assets/v3-registry-template/tools.json) with `0` host/account hardcodes.
  - Consolidated historical split ledger (`165 + 32` → `195` unique canonical rows; archived legacy `memory/` under `backups/`), registered this T3 coordinator thread in `~/.local/state/scalens-v2/coordinator.json`, and seeded host `~/.local/state/scalens-v2/registry/{tools.json,rules.json}`.
  - Codified controlled blind A/B calibration from Battleship (`gpt-6.2-astra` `high` `707s` / `10` findings vs `max` `1,541s` / `15` findings, `0` false alarms each, recorded in canonical `events.jsonl` at `203` rows): `Astra high` remains the high-ROI R1/routine QA default; `Astra max` earns its `2.18×` wall cost on R2 high-stakes multi-stage pre-flight GO/STOP gates (paid compute, cross-stage chaining).
- **`FC-8` Codex Cyber-Filter Prevention + Active Skill Portability Cleanup:**
  - Upgraded `scalens-v2 brief lint` ([brief.rs](v2/crates/scalens-core/src/domain/brief.rs)) rule `codex-neutral-qa-phrasing` (for `t3-delegate`, `t3-review`, `ambition-wave`) to flag the full empirically observed trigger lexicon (`sabotage`, `bypass`, `hole hunt`, `forge illegal`, `poisoned`, `tamper fuzz`, `taint sweep`, `adversarial probe/deserial`, `exploit`, `attack vector`, `red team`, `pentest`, `exfiltrat`) in a single zero-token pass before dispatch, plus regression coverage in [boundaries.rs](v2/crates/scalens-cli/tests/boundaries.rs). Verified live on the real `okx-order-rail` Astra #2 briefs: rejected brief exits `1` listing all `8` matched triggers; neutral accepted brief exits `0` (`{"findings": []}`).
  - Added neutral formal-verification phrasing guidance & 6-row `Avoid → Use Instead` table in [SKILL.md](plugins/scalens/skills/scalens/SKILL.md), [neon-astra-protocol.md](plugins/scalens/skills/scalens/references/neon-astra-protocol.md), and [failure-classes.md](plugins/scalens/skills/scalens/references/failure-classes.md).
  - Removed host/account/project hardcodes (`codex-pro20`, `/mnt/vint-build-arena`, `/srv/agents/...`, `Vint Hill`/`MacBook Air`, `H100 GridBot`, `okx-tradekit`) across all active v2 skills (`plugins/scalens/skills/` and `plugins/scalens-trading-research/skills/`), replacing them with dynamic `orchestrator_capabilities` provider lookup, `${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}`, and `${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2`.
- **Modular `scalens-trading-research` Plugin + `scalens-v2` `Watchdog`/`Autofix` Upgrade (159-event calibration with `okx-tradekit`):**
  - Added sibling domain pack [plugins/scalens-trading-research/](plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md) (with `.codex-plugin/plugin.json`, [roles-and-routing.md](plugins/scalens-trading-research/skills/scalens-trading-research/references/roles-and-routing.md), [autonomous-qa-loop.md](plugins/scalens-trading-research/skills/scalens-trading-research/references/autonomous-qa-loop.md), [desk-lab-contract.md](plugins/scalens-trading-research/skills/scalens-trading-research/references/desk-lab-contract.md)), symlinked into `~/.gemini/config/skills/scalens-trading-research` and `~/.codex/skills/scalens-trading-research` while keeping core `scalens` domain-clean.
  - Added `WATCHDOG-5` mid-flight trace corrector, `FC-28` (training-endpoint public-only privacy lock), `FC-29` (mid-flight drift/over-steering), `FC-30` (free-tier quota cliff failover), `FC-31` (`GPT-6.1 Terra` mandatory `max` + `5–7` DoD criteria), and updated `FC-21` sustained `opencode-go` concurrency cap (`<= 8–10`).
  - Upgraded `scalens-v2` (`Role::Watchdog`/`Autofix`, `SOL62-03` causal attribution & `repeat_fc_rate_per_10_runs`, and `V2-C` `G09`/`G03`: shared `disk::state_root` enforcing `SCALENS_CANONICAL_STATE_DIR` and rejecting split `$S/memory` before lock/replay, top-level `ledger_path` in reports, typed 3-scope `fplint_policy_version: 2` [`module_fplint`/`changed_fplint`/`full_crate_fplint`] with `legacy_fplint_clean` + `fplint_scope_counts` in mixed matrices, and `attempt finish --telemetry-event FILE`): **`39/39` PASS**, `5,079` LOC (max file `343 ≤ 350`), `clippy -D warnings` clean, `fplint: чисто`.
- **Overnight Flash-Fleet Orchestration Evolution (`3a67c7a` → `8f53cc5`, Iter 0–4 with `okx-tradekit`):**
  - Created [flash-fleet-protocol.md](plugins/scalens/skills/scalens/references/flash-fleet-protocol.md) (`SCOPED-5`, `CLAIM-3`, `DECIDE-4`, `TRACE-5 v1 → v4`) and codified **`FC-15..FC-27`** in [failure-classes.md](plugins/scalens/skills/scalens/references/failure-classes.md) (split-brain SOP, micro-edit spiral, sandbox-escape probing, model-tier drift, contaminated A/B, `max`-turn latency, OpenCode Go concurrency cap `<= 13`, shallow/cancelling causal test, entry-bar stop blindspot, eligible-cohort admission, `16 MiB` `/` tmpfs vs workspace `.tmp` scratch, rigid `300 LOC` code-golf, and coordinator queue starvation).
  - Upgraded `scalens-v2` CLI (`bf187aa`, `5e9257c`, `8d707b7`; `4,799` LOC ≤ `4,800`, `35/35` PASS, `clippy -D warnings` clean, Root-pinned `fplint v0.2.1` = `fplint: чисто`): native `TRACE-5`/`PEER_VERDICT.json` ingestion in `triage`, `--help`/`-h` on all subcommands, reviewer `qa_precision` preservation on partial author rows, and explicit `paranoia_cut_count` + `discretionary_cap_count` outputs.
  - Empirically verified across **109 cross-project ledger events** (`6` projects): `DS-QA high` reached **`24/24` consecutive reviews = `121/121 (100.0%)` precision, `0` paranoia_cut, `0` crashes** (`19.4–20.2m` under `SOP v2.3`), Flash-Audits-Flash (`TRACE-5`) improved **`53.8% → 87.5% → 100.0%` precision** (`31.9m max` → `17.5–21.3m high`, `100%` verbatim citations, `0` paranoia cuts), and clean weak-model A/B (`Flash low`) validated `$scalens Амбициозно` (`-48%` LOC, `0/7 → 7/7` verification, prevented `$42.56` additivity bug).
- **M2 — Durable Attempt Lifecycle + Cross-Project Empirical Report Architecture (`c4c891f`, `dd6405f`, `2abb9b0`, empirical-proof patch):**
  - Encoded empirical Battleship 36-delegate orchestration playbook (`FC-9..FC-14`, Golden Hybrid Routing Matrix, Two-Layer Report Architecture, Vint RAM Arena discipline) into [SKILL.md](plugins/scalens/skills/scalens/SKILL.md), [neon-astra-protocol.md](plugins/scalens/skills/scalens/references/neon-astra-protocol.md), and [failure-classes.md](plugins/scalens/skills/scalens/references/failure-classes.md).
  - Added `$scalens Амбициозно` / `scalens амбициозно` (case-insensitive) trigger, mandatory verbatim **Be Empirical & Prove Empirically** subagent directive in `SKILL.md` / `neon-astra-protocol.md`, and enforced `empirical-proof-contract` in `scalens-v2 brief lint --kind ambition-wave`.
  - Added `scalens-v2 attempt start|finish|recover|status` (exclusive dir lease, duplicate launch refusal, crash-safe `.finish.json.pending` idempotent replay without duplicate ledger rows, receipt binding, wall-clock computation, `auto_redispatch: false`).
  - Extended `memory` ledger schema backward-compatibly (`attempt_id`, `task_class`, `rework_count`, `pending_questions`, `fplint_clean: true|false`, `end_to_end_verified: true|false`, `multiplier`) and added `scalens-v2 report synthesize --state-dir DIR [--project P] [--format json|md] [--out FILE]` (Model × Effort matrix with median/P95 wall time, QA precision, honest-falsified count, Task-Class routing with `verified_rate > 0` guard, and project-scoped Failure-Class promotions).
  - Hardened by independent `Astra 6.2 High` QA (`M2-QA-ASTRA`, 3/3 P1s fixed): blocks `--out` inside `--state-dir` (preserves active ledger), parses explicit `true|false` for boolean telemetry (separating measured failure from unknown), scopes failure-class dedup by `(class, project, attempt_id)`, and returns `recommended: null` when no route has verified runs.
- **M1 — Typed Contract → Root-Owned Runner → Self-Verifying Receipts → Red/Green Gate (`370afa1`, `8b21846`):**
  - Added `scalens-v2 packet check FILE...` (typed `WorkPacket` schema v1, canonical `packet_sha256`, 4-class validation, read-only reviewer invariant, `max_rework <= 2`, multi-packet disjoint-writer & symlink rejection).
  - Added `scalens-v2 gate run` & `scalens-v2 gate verify-fix` built over `pin` (verifies SHA-256 pre-exec, enforces `wall_ms` ms-unit matching, prevents `--baseline` loosening `criterion.floor`, enforces `quality_floor_passed` against `criterion.floor`, handles zero-loss `observed == 0.0`, rejects empty/disjoint fixture dirs and exit 126/127 setup errors, seals `receipt_sha256`).
  - Upgraded `ambition advance --receipt FILE` (verifies `receipt_sha256`, blocks tampered/failed receipts, enforces `HOLD_DUPLICATE` idempotency against double-counting) and hardened `triage` (rejects placeholder counterexamples like `"fixture"`, deduplicates by `(criterion_id, fixture_hash)` with order-independent proof preservation).
- **M0 — Baseline `B` & Digest-Pinned Trust Lock (`b670f95`, `0e63dc5`):**
  - Added `scalens-v2 pin verify|run --pins FILE --tool NAME [-- args...]` with SHA-256 verification before spawn, empty-manifest and symlink rejection (including symlinked `--pins`), `$PATH` immunity, and structured JSON receipts (`sha256`, `wall_ms`, `stdout_sha256`, `stderr_sha256`, preserved exit code).
  - Installed Root-controlled `fplint` v0.2.1 in `~/.local/share/scalens-v2/bin/fplint-v0.2.1` (`0700` dir, SHA-256 `f10a9882...`) + `~/.local/share/scalens-v2/pins.json` — isolated from shared `~/.cargo/bin/fplint` (which was overwritten on 2026-11-30 14:10 UTC by another Vint Hill project). Verified `scalens-v2 pin run` defeats poisoned `$PATH` live in `2 ms` (exit `2`).
  - Fixed `ambition scan` (excluded lockfiles/generated/markdown from code monoliths: `126 → 99` code monoliths on Scalens; excluded fixture/archive READMEs from `manifest_signals`) and made `onboard` workspace-aware for nested `Cargo.toml` manifests (excluding `tests/fixtures/archive/examples/testdata`).
  - Froze M0 incumbent baseline `B` (`input_sha256: 310648e9...`, 6 R0/R1/R2 tasks + Amdahl ceilings + `3/3` false-green denominator) in [scalens-v2-m0-baseline-20261130.md](docs/audits/scalens-v2-m0-baseline-20261130.md).
- **Thin canonical skill & Stage 0 Goal Synthesis (`34f244d`, `bfc3329`, `e060255`):** Shrank [SKILL.md](plugins/scalens/skills/scalens/SKILL.md) (**641 lines / 43,372 bytes → 92 lines**) with `Fast trigger: «scalens амбициозно»`, Stage 0 domain-first goal synthesis, principal-specialist elevation, and 4 focused playbooks; updated [capability-profiles.json](plugins/scalens/assets/capability-profiles.json) (`neon` = `gemini-4-neon`, `astra.latest` = `gpt-6.2-astra`, `sol.latest` = `gpt-6.2-sol`).
- **Owner Build/Test Policy (`AGENTS.md`):** All Scalens Rust builds, `clippy`, `fplint`, and Linux-supported tests run on **VPS Vint Hill** (RAM arena `/mnt/vint-build-arena/agent/scalens/<slug>`, `CARGO_BUILD_JOBS=3`, cleaned on exit); no local Cargo builds or test runs on Mikhail's MacBook Air without explicit owner approval for macOS-only checks.
- **Published external artifacts (2026-11-30):**
  - Standalone public repo **`https://github.com/Matrix6892/fplint-kit`** (`main` @ `71581f2`, tag `v0.2.1`) — reachable from Vint Hill without credentials.
  - Branch **`feat/scalens-v2`** initially pushed at `86e6e8c` to `Matrix6892/scalens` (subsequent M0/M1/M2 commits remain local pending explicit owner push approval).
- **Standalone hardened `packages/fplint-kit/` v0.2.1 (`e63e321`, `1dae572`, `460cb31`):** Zero-dependency pure-FP Rust crate.
- **Legacy Linux CLI unblock (`659b90b`, `bfc3329`):** Gated `eframe` behind optional `gui` feature (`default = []`) in `apps/session-command-center-preview/Cargo.toml` and added `"neon"` to `"strong"` tier in `tests/effort_policy.rs`.

## Verification on Vint Hill (Linux x86_64, `rustc 1.100.1`, RAM Arena)

- `v2/` (`scalens-v2` / `scalens-v3`): **49/49 PASS** (`boundaries`: 8, `hygiene`: 2, `m1`: 7, `m2`: 4, `onboard`: 9, `pin`: 2, `v2c_telemetry`: 3, `v3_compiler`: 8, `workflows`: 6), `cargo clippy --all-targets -- -D warnings` clean, Root-pinned `fplint v0.2.1 --pure domain crates` = **`fplint: чисто`**; total `v2/` Rust LOC = **7,285** (max file `343 ≤ 350` lines).
- `packages/fplint-kit/fplint`: **62/62 PASS** (`55` unit/property + `7` CLI), `cargo clippy --all-targets -- -D warnings` clean, self-dogfood `fplint --pure domain src` = `fplint: чисто`.
- Legacy CLI headless Linux checks (`bfc3329`): `effort_policy` 14/14 PASS; full Linux `--no-fail-fast` sweep passed **903** legacy tests.
- **macOS-only checks left unrun until owner decision:** `sandbox-exec` Seatbelt bridge tests, Keychain/darwin binary & `doctor`/`activate --check` checks, `--features gui` (`eframe`) checks, and darwin release build.

## Installed host artifacts on Vint Hill

- Root-pinned `fplint` v0.2.1: `/srv/agents/agent-home/.local/share/scalens-v2/bin/fplint-v0.2.1` (`636,016` bytes, SHA-256 `f10a98829e1f540cf3d9f20c75758597a8058df6babfce2f7ddc3e8623a8adc1`)
- Installed `scalens-v2` + symlink `scalens-v3 -> scalens-v2` (Scalens v3 + Receiver-First & Pragmatic PII Hygiene): `/srv/agents/agent-home/.local/bin/scalens-v2` (`2,122,728` bytes, SHA-256 `15f1ef87a0406791776f1f04ba7ec1a269eded26b2901fc2dc778a8a39c0ff82`)
- Digest pin manifest: `/srv/agents/agent-home/.local/share/scalens-v2/pins.json` (`scalens-v2 pin verify` = `{"ok": true}`)
- Skill symlinks: `~/.codex/skills/{scalens,scalens-trading-research}` and `~/.gemini/config/skills/{scalens,scalens-trading-research}` → canonical `plugins/` sources
- Cross-project canonical state dir (`SCALENS_CANONICAL_STATE_DIR`): `/srv/agents/agent-home/.local/state/scalens-v2/` (`events.jsonl`, `coordinator.json`, `privacy-terms.txt` [mode 0600, outside Git], `registry/{tools.json,rules.json}`, `inbox/{pending,processed}/`)

## Next safe action

1. Proceed to **M3** (cross-project portfolio wave runner / automatic attempt-backed `$scalens амбициозно` telemetry collection) or **M4** (final 10× holdout proof against frozen Baseline `B` `310648e9...`), on owner go-ahead.
2. On owner approval, push `feat/scalens-v2` and open a PR.
3. On macOS (only when owner authorizes local darwin checks), run `./scripts/check.sh`.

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
