# Flash Fleet Orchestration & Reasoning-Audit Protocol (`SCOPED-5` · `CLAIM-3` · `DECIDE-4` · `TRACE-5`)

Playbook for **Gemini Neon Root** orchestrating high-concurrency fleets (`10–15` workers) of fast/cheaper reasoning models (e.g., `DeepSeek 4.1 Flash low|high|max`) under `opencode-go-vint-native` or similar air-gapped sandboxes, including **Flash-audits-Flash** reasoning trace evaluation.

---

## 1. Task-Framing Framework (`SCOPED-5`) — Mandatory Before Spawning Any Flash Worker

1. **S — Sandbox Capability Match:** Verify what the worker's sandbox actually has (`python3` stdlib, read/write paths, network, compilers) *before* dispatch. Never put unreachable binaries (`cargo`, `git`, host oracles) or out-of-sandbox paths (`/srv/agents/factory/out/`) in the brief.
2. **C — Clean Single-Truth Brief & SOP (`FC-15`):** Delete contradicted instructions from the SOP and brief completely. Never paste a 5-line override at the top while leaving 40 lines of old contradictory steps below. Never steer a running Flash worker onto a radically different language/runtime — cancel it and respawn cleanly.
3. **O — Oracle-First Output Contract:** Define one exact machine-readable artifact (e.g., `daily_pnl_matrix.json`, `PEER_VERDICT.json`) with exact schema and let Host Root run the cryptographic/authoritative oracle outside the worker's sandbox.
4. **P — Preregistered Corridor + Honest Falsification (`$scalens Амбициозно` on weak models):** Root owns Stage 0 framing, frozen baseline (`input_sha256`), and Ceiling Probe design. Every `ambition-wave` brief must pass `scalens-v2 brief lint --kind ambition-wave` (`two-sided-corridor` + `no-sole-exit-zero` + `empirical-proof-contract`) and explicitly instruct `falsified_honest` FIRST when a hypothesis fails.
5. **E & D — Explicit Hard Caps, Turn-Batching & Disjoint Allowlist (`FC-16`, `FC-17`, `FC-20`):**
   - **Radical Turn-Batching (`FC-20`):** Under concurrent fleet load (`10–15` Flash workers), each `variant: max` LLM turn costs **3–6 minutes**, whereas a `python3` command takes **`~1 second` (`99.7%` of wall time is LLM turns)**. Structure every brief into **`≤ 6` LLM turns**:
     - Turn 1: ONE compound `python3` inspection script printing all input schemas, dates, file sizes, and capability checks at once.
     - Turn 2: Write the complete `~250–350`-line script/artifact (hard cap `450` LOC — **never** code-golf `301→300` or drop preregistered artifacts, `FC-26`!) in one shot AND run all tests + self-verification in the same turn.
     - Turn 3 (only if needed): Fix verified failures (log any post-red `verify.sh` edit as `gate_change:` in `REPORT.md`) and re-run verification.
     - Turn 4: Emit the concise verified handoff.
   - Cap total tool calls (`≤ 15` for authors, `≤ 6` for auditors) and kill+respawn any worker exceeding `100` items without a runnable artifact.
   - **Account Concurrency Cap (`FC-21`):** Target steady-state **`12–13` concurrent OpenCode Go threads across ALL orchestrators** (hard ceiling `15`, stagger launches `≥ 5s`, max 3 per burst; `12–13` ran `70+` min with `0` drops while `14–15` still hit UTC-hour rate-limit spikes). Always record canonical provider-qualified model IDs (e.g. `opencode-go/deepseek-v4.1-flash`, never shorthand aliases) and explicit `effort` (`low`/`high`/`max`) in `scalens-v2 memory`.
   - **Sandbox Hygiene & Cohort Admission (`FC-24`, `FC-25`):** Run Python with `python3 -B` (`PYTHONDONTWRITEBYTECODE=1`), build `SHA256SUMS` from regular files only (`find . -maxdepth 1 -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum`), place replay scratch on the spacious workspace mount with an **absolute path** (`mkdir -p <project>/.tmp && D="$(realpath "$(mktemp -d <project>/.tmp/qa_XXXXXX)")"` + `trap 'rm -rf "$D"' EXIT` so `cd` never strands it, asserting `df --output=avail "$D" | tail -1 >= 65536` KiB — **never** `cp -a` tracks into `/tmp` when `/` is a `16 MiB` tmpfs at `91%`!), and apply the **Eligible-Cohort Admission Rule**: when `eligible_N >= min_N`, transparently exclude young/incomplete edge records (logging exact excluded counts) and proceed without stalling.
   - **Two-Tier Escalation Pattern:** Use `Flash max` (author) + `Flash high` (`DS-QA`, `121/121 = 100.0%` precision across `24/24` consecutive reviews; `19.4–20.2m` under `SOP v2.3`) for high-volume screening, and escalate ONLY surviving `CANDIDATE` tracks to **`GPT-6.2 Sol high`** for scaled multi-hundred-asset torture tests (`t24` 40-listing → `Sol-QA-T24` 326-listing `KILL`; `T45` → `Sol-QA-T45` 35-unseen-perp Rust mega-audit with `0` halts under `FC-24`).
   - **Fail-Closed Sandbox Stop Rule (`FC-17`):** If a required file, binary, or endpoint is absent, STOP within `≤ 3` turns and return `BLOCKED_ENVIRONMENT`. Explicitly **forbid** side-channel probing (`t3_*`, `browser`/`preview_*`, `webfetch`, `/dev/tcp`, proxies, linked machines) and reading unrelated repo files (e.g. `SETUP.md`).

---

## 2. Fact-Checking Framework (`CLAIM-3`)

Every quantitative or behavioral claim in a Flash report or audit must satisfy three links:
1. **Provenance Chain (`Claim → Command / Position → Saved Artifact SHA-256`):** Any headline number without a saved artifact or exact trace `position` is `UNVERIFIED` (`P0` reject).
2. **Four-Bucket Epistemic Separation & Scoped Machine Verdicts:** Separate `Observations` (raw data), `Assumptions` (fees/fills/slippage), `Model Output` (exact script/oracle receipts), and `Verdict` (`falsified_honest / KILL` vs `CANDIDATE`). Every machine-readable verdict (`quant_summary.json`, `PEER_VERDICT.json`, `LEDGER_APPEND`) MUST carry `universe`, `mandate_met`, and `verdict_scope` so a proxy-universe `KILL` never emits a bare unscoped `"verdict": "KILL"` that falsely closes the parent hypothesis family. Run `verify.sh` to green *before* writing `REPORT.md`, and log any post-red gate repair as `gate_change: <old_sha> -> <new_sha> <reason>`.
3. **Non-Trivial Causal, Execution & Accounting Invariants (`FC-22`, `FC-23`, quant `ERR-21..26`):**
   - **Causal invariance (`FC-22`):** mutate **raw input bars/files** strictly after `t` with **non-cancelling additive/bar-varying shocks** (never uniform `*1.37` which cancels in return ratios, and never precomputed rows!) and assert past decisions change `< 1e-12` while future output changes `> 0`. A vacuous mandatory causal test (price-channel delta `< 1e-8`) cannot be graded `CLEAN`/`ACCEPT` until patched and re-sealed.
   - **Execution & accounting (`FC-23`):** verify sign-aware short/long barriers (shorts must not stop on profit), per-asset bar lookup (never indexing `bars[COINS[0]]`), exact daily-vs-trade-ledger + single-count funding reconciliation, entry-bar stop/TP (`range(entry_index, exit_index)`), and enforced horizon spans.
   - **Controls & splits:** compare against an **equal-risk cash/leverage-matched** AND **trade-count-matched additive null control** (`train + holdout == full`), and verify performance on **funded-only** days separately from zero-funding gaps. Never extrapolate short holdouts or unmeasured hardware.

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
