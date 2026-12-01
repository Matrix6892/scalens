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

## 2. Closed-Loop «Anti-Rake» Verification Protocol

Adding rules without measuring whether they stop repeat failures creates dead prompt bloat. Every campaign wave MUST verify anti-rake effectiveness empirically against `/srv/agents/agent-home/.local/state/scalens-v2/memory/events.jsonl`:

1. **Standardized Logging (Zero Dropped Rows):**
   - Use canonical `scalens-v2` roles: `author`, `reviewer`, `autofix`, `watchdog`, `orchestrator`.
   - Use canonical base outcomes (`verified`, `falsified_honest`, `rework`, `blocked`, `crashed`, `failed`) or underscore-scoped suffixes (`verified_accept_clean`, `verified_steer_saved_run`, `blocked_free_quota_limit`).
   - Always record `attempt_id`, `task_class`, exact `model`, `effort`, `wall_secs`, `steps`, `failure_class`, `verified_bugs`, and `paranoia_cut`.
2. **Pre/Post Rule Recurrence Audit (e.g. `SOL62-03` on `GPT-6.2 Sol high`):**
   - For each codified rule (`FC-12..FC-30`, `ERR-16..ERR-27`), compute incident rate **before** rule injection vs **after** rule injection across comparable `task_class` waves.
   - **Rule Graduation / Retirement Law:**
     - **0 recurrence over 2 waves via deterministic check** (`staged_loader.py` / `lab_verify.py` / `fplint` / `brief lint`) → delete verbose prompt prose, keep the 0-token code check.
     - **Recurrence persists in prose only** → promote the check into `desk_lab/lab_verify.py` or `staged_loader.py` (never add another paragraph of prompt text when a 10-line Python/Rust assert kills the bug permanently!).
     - **Rule hurts speed/quality** (like rigid `≤ 300 LOC` causing `FC-26`) → retire immediately and replace with the calibrated bound (`250–400` soft, no blank-line golfing).
