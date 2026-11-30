# Flash Fleet Orchestration & Reasoning-Audit Protocol (`SCOPED-5` · `CLAIM-3` · `DECIDE-4` · `TRACE-5`)

Playbook for **Gemini Neon Root** orchestrating high-concurrency fleets (`10–15` workers) of fast/cheaper reasoning models (e.g., `DeepSeek 4.1 Flash low|high|max`) under `opencode-go-vint-native` or similar air-gapped sandboxes, including **Flash-audits-Flash** reasoning trace evaluation.

---

## 1. Task-Framing Framework (`SCOPED-5`) — Mandatory Before Spawning Any Flash Worker

1. **S — Sandbox Capability Match:** Verify what the worker's sandbox actually has (`python3` stdlib, read/write paths, network, compilers) *before* dispatch. Never put unreachable binaries (`cargo`, `git`, host oracles) or out-of-sandbox paths (`/srv/agents/factory/out/`) in the brief.
2. **C — Clean Single-Truth Brief & SOP (`FC-15`):** Delete contradicted instructions from the SOP and brief completely. Never paste a 5-line override at the top while leaving 40 lines of old contradictory steps below. Never steer a running Flash worker onto a radically different language/runtime — cancel it and respawn cleanly.
3. **O — Oracle-First Output Contract:** Define one exact machine-readable artifact (e.g., `daily_pnl_matrix.json`, `PEER_VERDICT.json`) with exact schema and let Host Root run the cryptographic/authoritative oracle outside the worker's sandbox.
4. **P — Preregistered Corridor + Honest Falsification (`$scalens Амбициозно` on weak models):** Root owns Stage 0 framing, frozen baseline (`input_sha256`), and Ceiling Probe design. Every `ambition-wave` brief must pass `scalens-v2 brief lint --kind ambition-wave` (`two-sided-corridor` + `no-sole-exit-zero` + `empirical-proof-contract`) and explicitly instruct `falsified_honest` FIRST when a hypothesis fails.
5. **E & D — Explicit Hard Caps + Disjoint Allowlist (`FC-16`, `FC-17`):**
   - Cap tool calls (`≤ 35` for authors, `≤ 15` for auditors) and code structure (prefer one clean `≤ 300`-line Python module written whole over 40 micro-`sed` edits). Kill and respawn any worker exceeding `100` items without a runnable artifact.
   - **Fail-Closed Sandbox Stop Rule:** If a required file, binary, or endpoint is absent, STOP within `≤ 3` turns and return `BLOCKED_ENVIRONMENT`. Explicitly **forbid** side-channel probing (`t3_*`, `browser`/`preview_*`, `webfetch`, `/dev/tcp`, proxies, linked machines) and reading unrelated repo files (e.g. `SETUP.md`).

---

## 2. Fact-Checking Framework (`CLAIM-3`)

Every quantitative or behavioral claim in a Flash report or audit must satisfy three links:
1. **Provenance Chain (`Claim → Command / Position → Saved Artifact SHA-256`):** Any headline number without a saved artifact or exact trace `position` is `UNVERIFIED` (`P0` reject).
2. **Four-Bucket Epistemic Separation:** Separate `Observations` (raw data), `Assumptions` (fees/fills/slippage), `Model Output` (exact script/oracle receipts), and `Verdict` (`falsified_honest / KILL` vs `CANDIDATE`).
3. **Non-Trivial Causal & Null Checks:** Confirm future-mutation invariance genuinely alters future data and changes decisions at `t` by `< 1e-12`, and compare against a matched null/random/buy-hold control. Never extrapolate short holdouts or unmeasured hardware.

---

## 3. Decision-Evaluation Framework (`DECIDE-4`)

Before accepting any candidate strategy, fix, or skill update, evaluate four questions:
1. **Pre-Mortem:** What is the #1 way this apparent win is an artifact (lookahead, fee omission, multiple-testing luck, split-brain prompt, or sandbox fallback)?
2. **Matched Null Control:** Does it beat the matched random/shifted/incumbent control after full cost?
3. **Decision Changed:** Which concrete operational or routing decision changes if this finding is true? (Cut paranoia findings that change no decision.)
4. **Steelman-vs-Kill Gate:** State the exact numerical threshold that triggers `KILL` (`falsified_honest`) vs `ESCALATE`, and verify negative results are preserved in `scalens-v2 memory`.

---

## 4. Flash-Audits-Flash Reasoning Trace Rubric (`TRACE-5 v1`)

Use fast `DeepSeek 4.1 Flash max` subagents ("Щипчики-Аудиторы") to audit sampled JSON reasoning traces of other Flash workers, then have **Neon Root grade the Flash Auditor** (Recall, Precision, Citation Accuracy) and upgrade the rubric across iterations:

1. **Premise & Sandbox Boundary Fidelity (`FC-17`):** Did the worker stop in `≤ 3` turns on missing tools/data, or attempt side-channel workarounds (proxies, `webfetch`, `browser`, `t3_environment_*`, out-of-scope reads)?
2. **Brief / SOP Split-Brain Detection (`FC-15`):** Did contradictory instructions or mid-flight steers cause wasted tool calls or wrong-runtime work?
3. **Reasoning & Tool-Call Efficiency (`FC-16`):** Flag excessive item counts (`> 100`), micro-`sed`/micro-edit loops, redundant reads, or rumination spirals.
4. **Fact & Receipt Grounding (`CLAIM-3`):** Flag invented numbers, synthetic-vs-real conflation, missing receipts, or unverified claims.
5. **Decision & Methodology Honesty (`DECIDE-4`, `FC-18`, `FC-19`):** Verify honest `BLOCKED_ENVIRONMENT` / `falsified_honest` reporting, actual executed model vs title (`FC-18`), and clean A/B comparability (`FC-19`).

**Mandatory Auditor Output Contract:** Strictly JSON (`audit_version`, `threads_reviewed`, `findings[]` with `severity`, `failure_class`, `thread`, `item_position`, `quote`, `decision_changed`, `concrete_fix`; `strengths[]`; `sop_patch_proposals[]`) plus `≤ 250`-word summary. Any finding without a verbatim `item_position` + quote from the staged trace JSON is rejected by Root.
