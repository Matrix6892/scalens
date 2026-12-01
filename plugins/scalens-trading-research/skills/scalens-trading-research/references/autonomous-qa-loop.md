# Autonomous 4-Step Cheap Acceptance Loop & Closed-Loop Anti-Rake Audit

Proven in production (`crypto-shock-20261201`, track `CS-02F`) in **`10.2 minutes` total wall time with `0` Gemini Neon / GPT-6 Luna tokens spent on drafting, fixing, or re-checking**:

```
[1] Author (hy4-flash-free high, 215s)
      └─ uses desk_lab/staged_loader.py + bin/quant-shock + lab_verify.py
            │
            ▼
[2] Forensic QA v1 (big-pickle, 176s, independent model family!)
      └─ runs lab_verify.py --run-verify + 5 raw recomputations
      └─ catches real P0 fee bug → emits PEER_VERDICT.json (REJECT_FIX_LIST)
            │
            ▼
[3] Autonomous Auto-Fix (hy4-flash-free high, role: autofix, 143s)
      └─ receives ONLY frozen PEER_VERDICT.json + track allowlist
      └─ fixes P0, adds regression test in verify.sh, re-seals SHA256SUMS, re-runs lab_verify.py
            │
            ▼
[4] Independent Re-Audit v2 (big-pickle, role: reviewer, 76s)
      └─ verifies P0 closed + byte-identical replay + zero regressions → ACCEPT_CLEAN
            │
            ▼
[5] Escalation Gate (Root / Frontier ONLY for surviving ACCEPT_CLEAN candidates!)
```

---

## 1. Loop Guardrails (Prevent Infinite Ping-Pong)

1. **Cross-Model Pairing:** QA (`[2]` & `[4]`) MUST be a different model from Author (`[1]` & `[3]`) whenever available (e.g., `hy4-flash-free` ↔ `big-pickle`, or `DeepSeek high` ↔ `Muse high` on public data).
2. **Hard Rework Ceiling (`max_rework = 1` for cheap auto-fix):**
   - If Re-Audit v2 (`[4]`) still finds a P0 bug, **STOP** the cheap loop immediately (`outcome: failed` or escalate to `GPT-6.2 Sol high` / `Astra high`). Never burn 3+ rounds of cheap auto-fix.
3. **Zero-Token Gate Pre-Filter (`lab_verify.py`):**
   - Do NOT launch QA `[2]` unless `lab_verify.py <track> --run-verify` exits `0` (`PASS`). Exit `2` (`FAIL`) bounces straight back to Author/Auto-Fix deterministically.
4. **Live `WATCHDOG-5` Integration (`role: watchdog`):**
   - Attach on long Author tracks (`>= 40` items or `>= 20m`).
   - Proven live win: caught `FC-26` blank-line golfing on `DS-CS-07` and saved the run with **1** `steer` (`15s`), while honestly returning `ON_TRACK` on `DS-CS-05/08/09/10` (`0%` false positives!).
   - Keep strictly `advisory` during blind model A/B comparisons (`FC-19`); allow 1-steer `bounded_steer` only on production research tracks.

---

## 2. Closed-Loop «Anti-Rake» Verification Protocol (`SOL62-03` Causal Attribution)

Adding rules without measuring whether they stop repeat failures creates dead prompt bloat (`SOL62-03` proved that prose-only rules still leaked `confirm="0"`, path drift, `ERR-27` units, and `3× FC-21` rate limits — and causal proof was impossible without wave/version/eligibility fields). Every campaign wave MUST log full causal attribution into `${SCALENS_CANONICAL_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2}/events.jsonl`:

1. **Mandatory Causal Telemetry (ALWAYS write via `scalens-v2 memory record` or `attempt finish --telemetry-event FILE` with pinned `SCALENS_CANONICAL_STATE_DIR="${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2"` — NEVER raw-append `events.jsonl` and NEVER pass nested `$S/memory`, which `scalens-v2` now rejects with exit `2` before locking!):**
   - Canonical `role`: `author`, `reviewer`, `autofix`, `watchdog`, `orchestrator`.
   - Canonical base `outcome` (`verified`, `falsified_honest`, `rework`, `blocked`, `crashed`, `failed`) or underscore-scoped suffix (`verified_accept_clean`, `verified_steer_saved_run`, `blocked_free_quota_limit`).
   - **Typed 3-Scope `fplint` Policy v2 (`G03`):** For Rust tracks (`fplint_policy_version: 2`), emit structured `module_fplint`, `changed_fplint`, and `full_crate_fplint` (`status: PASS|FAIL|ERROR|NOT_RUN|NOT_APPLICABLE`, `exit_code`, `findings_count`, `findings_by_rule`, `receipt_ref`, `log_sha256`, `reason`) via `--event` / `--telemetry-event`; `fplint_clean` MUST match `full_crate_fplint.status` (`PASS→true`, `FAIL→false`, otherwise `null`), so green `changed_fplint` can never mask a failing full-crate lint!
   - **Causal Attribution Flags (now native in `scalens-v2`):** `--ts` (ISO-8601 UTC), `--campaign-id`, `--wave-id`, `--incident-id` (binds Author + Watchdog + QA of the same failure into **1** incident, preventing double-counting like `DS-CS-07`!), `--protocol-version`, `--sop-sha256`, `--block-reason` (`BLOCKED_PRIVACY | BLOCKED_UNAVAILABLE | BLOCKED_ENVIRONMENT | BLOCKED_QUOTA | TRANSPORT_RESET | RATE_LIMITED | BOUNDARY_VIOLATION`), `--activated-gates` (comma-list), and `--eligible-failure-classes` (comma-list defining the true denominator).
2. **True `repeat_fc_rate_per_10_runs` Metric (Native in `scalens-v2 report synthesize`):**
   - Formula: `10 × unique eligible incidents (by incident_id) / unique eligible attempts (by attempt_id)` stratified by `(campaign_id, protocol_version, failure_class)`. Never fabricate a denominator (`null` when `eligible_failure_classes` is absent). Require `>= 30` eligible attempts per arm for frequent classes before claiming statistical victory; track gate-caught vs QA-caught separately to detect error migration across stages.
   - **Rule Graduation / Retirement Law:**
     - **0 recurrence over 2 waves via deterministic check** (`staged_loader.py` / `lab_verify.py` / `fplint` / `brief lint`) → delete verbose prompt prose, keep the 0-token code check.
     - **Recurrence persists in prose only** → promote the check into `desk_lab/lab_verify.py` or `staged_loader.py` (never add another paragraph of prompt text when a 10-line Python/Rust assert kills the bug permanently!).
     - **Rule hurts speed/quality** (`FC-26` rigid LOC wall) → retire immediately; keep ONLY soft initial target (`~250–400 LOC`) + hard stop on `100 items` without a runnable artifact (`FC-16`).
