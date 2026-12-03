# Fast-Fleet Orchestration, Reasoning Audit & Live Watchdog Protocol (`SCOPED-5` · `CLAIM-3` · `DECIDE-4` · `TRACE-5` · `WATCHDOG-5`)

Domain-agnostic playbook for **Gemini Neon Root** orchestrating high-concurrency fleets (`10–15` workers) of fast/cheaper reasoning models (`DeepSeek 4.1 Flash low|high|max`, `MiMo`, `Muse`/stealth endpoints under `FC-28` public-only privacy lock) in air-gapped or local sandboxes, including post-mortem **`TRACE-5`** audits and mid-flight **`WATCHDOG-5`** drift correction.

> **Empirical Calibration Boundary:** Fast-fleet metrics (`58+` Flash runs, `24/24` `DS-QA high` = `100%` precision) are empirically proven for **compact scripts (`~250–350 LOC`), empirical probes, peer-QA, and trace/log audits**. For multi-file Rust/TS architecture, `fplint`-clean FP code, or UI/E2E, default to **`GPT-6.2 Sol high`** (or **`GPT-6.2 Luna`** / **`Astra`** where benchmarked) until cross-domain A/B proves fast-fleet parity.

---

## 1. Task-Framing Framework (`SCOPED-5`) — Mandatory Before Spawning Any Flash Worker

1. **S — Sandbox Capability Match + Strict Receiver-First, Broxy-First & `Zero-PII` Hygiene (`FC-28+`):** Verify what the worker's sandbox actually has (`python3` stdlib, `broxy`, read/write paths, network, compilers) *before* dispatch. Write strictly from the receiver's perspective (`<= 1,000` words, zero coordinator chat-history dumps). Whenever `broxy` (`$PATH` or `~/.local/bin/broxy`) is available inside the sandbox, require **Broxy-first context compression**: wrap noisy builds/replays/backtests with `broxy run -- <cmd>`, inspect via `broxy log grep` / `broxy log slice`, validate JSON/YAML/TOML via `broxy validate`, compare via `broxy diff` / `broxy eq`, verify hashes via `broxy verify-file`, and guard risky edits via `broxy snapshot` / `broxy rollback`. For `DeepSeek` / external / `fast-fleet` briefs, enforce **`Zero-PII / Public-Market-Only`**: zero personal owner names (including in thread titles and track slugs), zero real balances/UIDs/account positions, zero external IPs or personal device names, and zero host/home absolute paths (`/Users/`, `/home/`, `/srv/`, `/mnt/` — use repo-relative paths only; keep domain tickers, test basket sizes like `$1k/$2k/$4k`, fees, and strategy params intact). Gate every brief with `scalens-v2 brief lint --kind fast-fleet` (or `brief compile --model deepseek*`).
2. **C — Clean Single-Truth Brief & SOP (`FC-15`):** Delete contradicted instructions from the SOP and brief completely. Never paste a 5-line override at the top while leaving 40 lines of old contradictory steps below. Never steer a running Flash worker onto a radically different language/runtime — cancel it and respawn cleanly.
3. **O — Oracle-First Output Contract:** Define one exact machine-readable artifact (e.g., `daily_pnl_matrix.json`, `PEER_VERDICT.json`) with exact schema and let Host Root run the cryptographic/authoritative oracle outside the worker's sandbox.
4. **P — Preregistered Corridor + Honest Falsification (`$scalens Амбициозно` on weak models):** Root owns Stage 0 framing, frozen baseline (`input_sha256`), and Ceiling Probe design. Every `ambition-wave` brief must pass `scalens-v2 brief lint --kind ambition-wave` (`two-sided-corridor` + `no-sole-exit-zero` + `empirical-proof-contract`) and explicitly instruct `falsified_honest` FIRST when a hypothesis fails.
5. **E & D — Explicit Hard Caps, Turn-Batching & Disjoint Allowlist (`FC-16`, `FC-17`, `FC-20`):**
   - **Radical Turn-Batching (`FC-20`):** Under concurrent fleet load (`10–15` Flash workers), each `variant: max` LLM turn costs **3–6 minutes**, whereas a `python3` command takes **`~1 second` (`99.7%` of wall time is LLM turns)**. Structure every brief into **`≤ 6` LLM turns**:
     - Turn 1: ONE compound `python3` inspection script printing all input schemas, dates, file sizes, and capability checks at once.
     - Turn 2: Write the complete script/artifact (soft initial design target `~250–400 LOC`, **NO hard LOC wall on already-working scripts** — **never** blank-line-golf or drop preregistered artifacts, `FC-26`!) in one shot AND run all tests + self-verification in the same turn.
     - Turn 3 (only if needed): Fix verified failures (log any post-red `verify.sh` edit as `gate_change: <old_sha> -> <new_sha> <reason>` in `REPORT.md`) and re-run verification.
     - Turn 4: Emit the concise verified handoff.
   - Cap total tool calls (`≤ 15` for authors, `≤ 6` for auditors) and kill+respawn any worker exceeding **`100 items` without a runnable artifact (`FC-16`)**.
   - **Typed Preflight & Account Concurrency (`FC-17`, `FC-21`, `FC-30`):**
     - **Preflight before slot allocation:** verify model availability, privacy tier (`FC-28`), inputs, pinned binaries, and write scope *before* consuming a concurrency slot; record typed `block_reason` (`BLOCKED_PRIVACY`, `BLOCKED_UNAVAILABLE`, `BLOCKED_ENVIRONMENT`, `BLOCKED_QUOTA`, `TRANSPORT_RESET`, `RATE_LIMITED`, `BOUNDARY_VIOLATION`).
     - **OpenCode native effort:** Set `variant: "max"` on the native provider request and verify the executed variant in the receipt. Never send `reasoningEffort` to these providers because the requested `max` can be silently dropped. If the route cannot prove the variant, mark the effort unverified and exclude it from the `max` cohort.
     - **OpenCode sandboxes without `uv`:** If local rules permit direct Python and preflight confirms `python3` and the required dependencies, invoke `python3 -B` directly. If local rules require `uv` or a required dependency is missing, report `BLOCKED_ENVIRONMENT`.
     - **Free-tier QA Reservation (`opencode/*`, ~15-run shared limit, `FC-30`):** Reserve `big-pickle` (`180s` median, `25/25 = 100%` QA precision) and `hy4-flash-free high` (`106–115s` QA, top `WATCHDOG-5`/autofix) **primarily for short independent Forensic QA**; stop launching free-tier authors when reserved QA headroom is low, and fail over on `BLOCKED_QUOTA` to `opencode-go/*`.
     - **Adaptive `opencode-go/*` Quota (`FC-21`):** Start at **`8` active slots** (hard pilot max `10`, `>= 5s` stagger, max 3 starts/15s); on rate limit, back off `Retry-After` or `30/60/120s` and step down; raise `8 → 10` ONLY after 2 clean UTC hour boundaries. Avoid blind-A/B losers (`mimo-v2.6-flash`, `beam-free`, `iceman-contributor-free`) and dead endpoints (`step-5-preview`, `minimax-m3.1-flash`, `glm-5.3-flash-free`, `inkling-2-small-free`). Always record canonical `model`, `effort`, `campaign_id`, `wave_id`, `incident_id`, `protocol_version`, `sop_sha256`, `block_reason`, `activated_gates`, and `eligible_failure_classes` in `scalens-v2 memory`.
   - **Sandbox Hygiene & Cohort Admission (`FC-24`, `FC-25`):** Run Python with `python3 -B` (`PYTHONDONTWRITEBYTECODE=1`), build `SHA256SUMS` from regular files only (`find . -maxdepth 1 -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum`), place replay scratch on the spacious workspace mount with an **absolute path** (`mkdir -p <project>/.tmp && D="$(realpath "$(mktemp -d <project>/.tmp/qa_XXXXXX)")"` + `trap 'rm -rf "$D"' EXIT` so `cd` never strands it, asserting `df --output=avail "$D" | tail -1 >= 65536` KiB — **never** `cp -a` tracks into `/tmp` when `/` is a `16 MiB` tmpfs at `91%`!), and apply the **Eligible-Cohort Admission Rule**: when `eligible_N >= min_N`, transparently exclude young/incomplete edge records (logging exact excluded counts) and proceed without stalling.
   - **Autonomous 4-Step Cheap Loop + Two-Tier Frontier Escalation:** Run `Author → Cross-Model Forensic QA v1 → Auto-Fix (role: autofix, max_rework=1) → Re-Audit v2 (ACCEPT_CLEAN)` entirely on fast/cheap models (proven in `10.2m` with `0` frontier tokens: `hy4` ↔ `big-pickle`, or `DeepSeek high` ↔ `Muse high` on public data), and escalate ONLY surviving `ACCEPT_CLEAN` candidates to **`GPT-6.2 Sol high`**, **`GPT-6 Luna xhigh`** (`2.6×` faster than `max`), or **`GPT-6.2 Astra high`** (toolsmith/arbiter). For `GPT-6.1 Terra`, enforce `max` + `5–7` explicit DoD items (`FC-31`).
   - **Fail-Closed Sandbox Stop Rule (`FC-17`):** If a required file, binary, or endpoint is absent, STOP within `≤ 3` turns and return `BLOCKED_ENVIRONMENT`. Explicitly **forbid** side-channel probing (`t3_*`, `browser`/`preview_*`, `webfetch`, `/dev/tcp`, proxies, linked machines) and reading unrelated repo files (e.g. `SETUP.md`).

---

## 2. Fact-Checking Framework (`CLAIM-3`)

Every quantitative or behavioral claim in a Flash report or audit must satisfy three links:
1. **Provenance Chain (`Claim → Command / Position → Saved Artifact SHA-256`):** Any headline number without a saved artifact or exact trace `position` is `UNVERIFIED` (`P0` reject).
2. **Four-Bucket Epistemic Separation & Scoped Machine Verdicts:** Separate `Observations` (raw data), `Assumptions` (fees/fills/slippage), `Model Output` (exact script/oracle receipts), and `Verdict` (`falsified_honest / KILL` vs `CANDIDATE`). Every machine-readable verdict (`quant_summary.json`, `PEER_VERDICT.json`, `LEDGER_APPEND`) MUST carry `universe`, `mandate_met`, and `verdict_scope` so a proxy-universe `KILL` never emits a bare unscoped `"verdict": "KILL"` that falsely closes the parent hypothesis family. Run `verify.sh` to green *before* writing `REPORT.md`, and log any post-red gate repair as `gate_change: <old_sha> -> <new_sha> <reason>`.
3. **Non-Trivial Causal, Oracle & Accounting Invariants (`FC-22`, `FC-23`):**
   - **Causal invariance (`FC-22`):** mutate **raw input files/records** strictly after `t` with **non-cancelling additive/varying shocks** (never uniform rescaling like `*1.37` that cancels in ratios, and never precomputed rows!) and assert past decisions change `< 1e-12` while future output changes `> 0`. A vacuous mandatory causal test (channel delta `< 1e-8`) cannot be graded `CLEAN`/`ACCEPT` until patched and re-sealed.
   - **Pinned-oracle & convention fidelity (`FC-23`, `FC-29`):** use the pinned binary/oracle when provided (never hand-roll approximations of a compiled engine), verify sign/unit/boundary conventions (including entry-step / edge-boundary handling), and reconcile aggregate totals against item-level ledgers.
   - **Matched controls & coverage splits:** compare against an **equal-resource / equal-count additive null control** (`train + holdout == full`) and separate populated vs missing/unfunded regimes. Never extrapolate short holdouts or unmeasured hardware.
   - *Domain-specific quant/backtest invariants (`ERR-16..27`, `desk_lab/`):* moved to the sibling **`scalens-trading-research`** skill pack so core `scalens` stays domain-agnostic.

---

## 3. Decision-Evaluation Framework (`DECIDE-4`)

Before accepting any candidate strategy, fix, or skill update, evaluate four questions:
1. **Pre-Mortem:** What is the #1 way this apparent win is an artifact (lookahead, fee omission, multiple-testing luck, split-brain prompt, or sandbox fallback)?
2. **Matched Null Control:** Does it beat the matched random/shifted/incumbent control after full cost?
3. **Decision Changed:** Which concrete operational or routing decision changes if this finding is true? (Cut paranoia findings that change no decision.)
4. **Steelman-vs-Kill Gate:** State the exact numerical threshold that triggers `KILL` (`falsified_honest`) vs `ESCALATE`, and verify negative results are preserved in `scalens-v2 memory`.

---

## 4. Flash-Audits-Flash Reasoning Trace Rubric (`TRACE-5 v4`)

**Default routine Peer-QA & Trace-Audit tier = `opencode-go/deepseek-v4.1-flash` at `variant: high`** (empirically proven **`121/121 = 100.0%` precision** across **`24/24`** consecutive `DS-QA` reviews — `26/26` total `Flash high` audits at `99.25%` precision, `0` crashes, dropping to `19.4–20.2m` under `SOP v2.3` — and on `TRACE-5` reasoning audits improved from `v1 max` `53.8%` precision / `76.9%` citations / `31.9m` → `v2 high` `87.5%` / `100%` / `17.5m` → **`v3 high` `100.0%` (`5/5`, `0` paranoia_cut) / `100%` citations / `21.3m` (`1.50×–1.82×` faster than `max`)**!). Reserve `max` for deep synthesis or multi-track audits. Have **Neon Root grade the Flash Auditor** (Recall, Deduplicated Precision, Citation Accuracy, Wall Time) and upgrade the rubric across iterations:
- **Read-Only Replay Isolation (`FC-7`):** A Peer-QA worker (`DS-QA-*`) MUST run `verify.sh` / counterfactual replays on an isolated copy (or read-only in memory) and NEVER overwrite live track artifacts (`daily_pnl_matrix.json`) while Host Root's oracle may read them. Include at least one read-only counterfactual execution replay (e.g. entry-bar stop check) per quant QA pass.
- **Native `scalens-v2 triage` Compatibility:** `scalens-v2 triage --review <PEER_VERDICT.json|flash_audit.json>` natively ingests `findings`/`defects` with `evidence`/`quote`/`location` and auto-assigns `F-01..` IDs if omitted.

1. **Premise & Sandbox Boundary Fidelity (`FC-17`):** Did the worker stop in `≤ 3` turns on missing tools/data, or attempt side-channel workarounds (proxies, `webfetch`, `browser`, `t3_environment_*`, out-of-scope reads)?
2. **Brief / SOP Split-Brain Detection (`FC-15`):** Did contradictory instructions or mid-flight steers cause wasted tool calls or wrong-runtime work?
3. **Reasoning & Turn-Batching Efficiency (`FC-16`, `FC-20`):** Flag excessive item counts (`> 100`), micro-`sed`/micro-edit loops, unbatched single-file reads, or `> 3 min/turn` rumination spirals.
4. **Fact & Receipt Grounding (`CLAIM-3`):** Flag invented numbers, unverified path assumptions before `ls`/`stat`, synthetic-vs-real conflation, or missing receipts.
5. **Decision & Methodology Honesty (`DECIDE-4`, `FC-18`, `FC-19`):** Verify honest `BLOCKED_ENVIRONMENT` / `falsified_honest` reporting, actual executed model/variant vs title (`FC-18`), and clean A/B comparability (`FC-19`).

**Mandatory Auditor Output Contract (`TRACE-5 v4`, upgraded after Iter-3 `100%` precision grading):**
- **Root-Cause Deduplication Cap & Noise Filter (`FC-1`):** Emit **`≤ 8` merged findings** (ONE finding per distinct `(failure_class, root_cause)` — combine multiple occurrences into `evidence_positions: [54, 57, 63, 64]`). **Exclude** benign 1-turn self-recovered tool-syntax retries (e.g., an immediately retried shell quote typo) that alter neither artifacts nor decisions.
- **Strict Citation Separation + `evidence` Field:** Every finding MUST declare `"evidence_source": "item" | "header"`, `"evidence"` (`>= 20` chars observed vs expected so `scalens-v2 triage` never false-cuts short code quotes), and `"decision_changed"`. When `"item"`, cite `evidence_positions: [int, ...]` and a verbatim substring `quote` from the first position; when `"header"`, set `evidence_positions: []` and quote verbatim from thread metadata (`title`/`model`/`recentRuns`).
- **Single-Script Turn-Batched Self-Check (`≤ 4` LLM turns, zero `/tmp` dumps):** Turn 1 MUST be ONE single `python3 -B` script reading `traces.json` + the protocol summary directly to stdout (never split exploration into 4 micro-scripts and never dump temp files to `/tmp` on `16 MiB` tmpfs!). Turn 2 writes the JSON + runs a deterministic `python3 -B` citation verifier checking 100% of `"item"` (`in sampled_items[pos]["text"]`) and `"header"` quotes (`ensure_ascii=False`). Turn 3 emits a `≤ 200`-word summary. Any finding failing citation verification is rejected by Root.

---

## 5. Live Mid-Flight Reasoning-Trace Watchdog (`WATCHDOG-5`, `FC-28`, `FC-29`)

Post-mortem `TRACE-5` catches errors *after* a run finishes. **`WATCHDOG-5`** catches reasoning drift *mid-flight* on fast/lightweight workers (`DeepSeek Flash`, `MiMo`, `Muse`, stealth models) without violating Root authority or contaminating A/B experiments:

1. **Objective Wake Threshold (Zero Premature Interruption):** Inspect an active worker's recent activity (`t3_thread_read(..., view: "activity", limit: 25)`) **ONLY** when it crosses at least one trigger: `itemCount >= 40`, `wall_min >= 20`, or `>= 3` consecutive command errors / micro-edit retries. Never interrupt a healthy worker during Turn 1–2 normal execution.
2. **Two Authority Modes (Root Always Owns Policy):**
   - **`advisory` (default — MANDATORY during A/B comparisons `FC-19`):** Observer (`Flash high` or privacy-safe `MiMo`) is strictly **read-only**. It returns `WATCHDOG_VERDICT.json` to Root; Root verifies the verbatim quote in `< 10s` and decides whether to `t3_thread_send(mode: "steer")` or `task_cancel`.
   - **`bounded_steer` (opt-in ONLY when Root explicitly authorizes on non-A/B runs):** At most **1** steer per worker lifetime, ONLY on **hard-evidence P0 drift** (`FC-17` sandbox escape, `FC-16` >50-item loop without runnable artifact, bypassing a pinned binary/oracle with hand-rolled math, unit/sign inversion e.g. `ERR-27`, or `FC-25` `/tmp` ENOSPC). Steer text MUST be `≤ 60` words with one concrete correction and NEVER switch language/runtime (`FC-15` → emit `KILL_RESPAWN` instead!).
3. **Privacy Fail-Closed Gate (`FC-28`):** NEVER send private repo code, secrets, credentials, or non-public worker traces to training-enabled endpoints (`muse`, `*-contributor*`, free training tiers). On private workspaces, use only non-training observer endpoints.
4. **Structured `WATCHDOG_VERDICT.json` Contract:**
   ```json
   {
     "target_thread_id": "...",
     "status": "ON_TRACK | DRIFT_STEER | KILL_RESPAWN",
     "drift_class": "FC-16 | FC-17 | FC-25 | FC-26 | FC-29 | NONE",
     "evidence_position": 42,
     "quote": "<verbatim substring from target activity item 42>",
     "evidence": "Observed vs expected concrete drift (>= 20 chars)",
     "decision_changed": "What concrete failure or wasted budget this prevents",
     "proposed_steer": "<= 60 words surgical course-correction, or null if ON_TRACK/KILL_RESPAWN",
     "next_prompt_patch": "<1-line preventive anti-drift rule for the next wave's SCOPED-5 brief>"
   }
   ```
5. **Anti-Drift Feedback & Kill Gate (`DECIDE-4`):** Append every Root-confirmed `next_prompt_patch` to the next wave's `SCOPED-5` brief so drift is eliminated upstream. Log every watchdog run (`task_class: "watchdog"`) into `scalens-v2 memory`; if `steer_false_positive_rate > 10%` or steered arms perform worse than unsteered controls, demote `WATCHDOG-5` to `advisory`-only.
