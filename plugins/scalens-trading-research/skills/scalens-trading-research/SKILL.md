---
name: scalens-trading-research
description: "Quantitative trading, derivatives, risk, and backtest research module for Scalens. Orchestrates narrow cheap-model roles (Data/JSON Harvester, Rust-Engine Sweep Runner, Forensic QA Sniper, WATCHDOG-5 Observer, Autonomous Auto-Fixer) over deterministic desk_lab/ loaders, compiled Rust oracles (quant-okx, quant-shock, empirical-mc), and offline lab_verify.py gates, plus empirically calibrated frontier routing (Sol 6.2 high, Luna xhigh, Astra high toolsmith, Terra max + 5-7 DoD)."
---

# Scalens Trading Research (`scalens-trading-research`)

Modular quantitative research pack built on top of core **`scalens`** (`SCOPED-5`, `CLAIM-3`, `DECIDE-4`, `TRACE-5`, `WATCHDOG-5`, `FC-1..FC-31`). Load this skill ONLY in quantitative trading, options/derivatives, risk-simulation, or backtest campaigns so non-trading projects stay domain-clean.

## Non-Negotiable Trading Safety Invariants

1. **ZERO LIVE ORDERS / ZERO SECRETS:** Line 1 of every `REPORT.md`, `PEER_REVIEW.md`, and handoff MUST read:
   `0 live orders executed. No live exchange funds, keys, or production trading-bot files were touched.` (Projects may append their specific bot name in local `AGENTS.md`.)
2. **Public-Only & Receiver-First PII Hygiene (`FC-28+`, Owner Policy 2026-12-01):** Training-enabled and external fast-fleet endpoints (`deepseek*`, `muse-spark-1.3-contributor`, `*-contributor*`, free tiers) run **`Zero-PII / Public-Market-Only`**: zero personal owner names in thread titles, crate/directory names, track slugs, or briefs (use neutral domain names like `bb15_trend_tp_lab_rs`), zero real account balances/UIDs/positions/keys, zero external IPs or personal device names, zero host/home absolute paths (use repo-relative paths), and zero coordinator chat-history dumps (`receiver-first-hygiene`). Keep domain signal intact: tickers (`BTC`, `SPCX`, `ANTHROPIC`, `GOOGL`), synthetic test deposit sizes (`$1k`, `$2k`, `$4k`), fees, and strategy parameters. Gate via `scalens-v2 brief lint --kind fast-fleet` / `brief compile`.
3. **Deterministic Local Tooling & Broxy-First Context Compression (`desk_lab/` + Rust CLI + `broxy`):** Cheap models assemble inputs and requests; compiled Rust engines (`bin/quant-okx`, `bin/quant-shock`, `bin/empirical-mc`) and `desk_lab/staged_loader.py` compute exact stats, option geometry, and candle filtering. Never hand-roll approximations of a compiled engine. Whenever `broxy` (`$PATH` or `~/.local/bin/broxy`) is available, enforce **Broxy-first context compression**: wrap noisy commands (`cargo build/test/clippy`, long backtests, replays) via `broxy run -- <cmd>` and inspect via `broxy log grep` / `broxy log slice` instead of dumping hundreds of lines into context; use `broxy validate <json|yaml|toml>`, `broxy diff` / `broxy eq`, `broxy verify-file`, and `broxy snapshot` / `broxy rollback`.
4. **Offline Gate Before Review (`lab_verify.py`):** Every cheap-model track MUST pass `desk_lab/lab_verify.py <track> --run-verify` (exit `0` inside offline bubblewrap, `/lab/.tmp` `<= 64 MiB`, `150s` cap, verified `SHA256SUMS` + `INPUT_SHA256SUMS` + replayed `resultSha256`) BEFORE human/frontier synthesis.

## Narrow Role Routing (Quick Map)

Full 159-event empirical matrix, fallback rules, and dead-endpoint blacklist: [roles-and-routing.md](references/roles-and-routing.md).

| Narrow Role | Primary Executor | Fallback / Escalation | Contract & Output |
| --- | --- | --- | --- |
| **Data / JSON Harvester** | `opencode/big-pickle` or `hy4-flash-free` (`high`) while free quota lasts | `opencode-go/deepseek-v4.1-flash` (`high`, `<= 8–10` cap) | Uses `desk_lab/staged_loader.py` (`confirm="1"` only, explicit `OptionQuote` currency/multiplier, `INPUT_SHA256SUMS`) |
| **Rust-Engine Sweep Runner** | `opencode-go/deepseek-v4.1-flash` (`high`; `max` for deep framing) or `hy4-flash-free` | `opencode/flint-40b-free` (`high`); avoid `mimo`/`beam`/`iceman` | Batched JSON calls to `bin/quant-okx`, `bin/quant-shock`, `bin/empirical-mc`; seals `request`/`args` + `resultSha256` |
| **Forensic QA Sniper** | `opencode/big-pickle` or `hy4-flash-free` (`high`) → `opencode-go/muse-spark-1.3-contributor` (`high`, public-only) or `deepseek-v4.1-flash` (`high`) | Escalate surviving candidates / disputes to **`GPT-6.2 Sol high`** or **`GPT-6.2 Astra high`** | Runs `desk_lab/lab_verify.py --run-verify`, recomputes `>= 5` raw numbers, attacks `ERR-16..27`, writes `PEER_VERDICT.json` |
| **WATCHDOG-5 Observer** | `opencode/hy4-flash-free` (`high`) or `deepseek-v4.1-flash` (`high`) | Root (`Gemini Neon`) adjudicates | Wakes at `items >= 40` / `wall >= 20m` / `>= 3` error loops; `advisory` during A/B (`FC-19`), opt-in 1-steer `bounded_steer` otherwise |
| **Rust Engine & Ground Truth** | **`GPT-6 Luna xhigh`** (`2.6×` faster than `max`, identical `fplint`-clean Rust) | `Luna max` only for huge multi-module engine expansions | Builds in isolated build arena (`${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}`), `clippy -D warnings`, `fplint`, deterministic receipts |
| **Lead Architect / Toolsmith (Auto `Astra → Luna`)** | **`GPT-6.2 Astra xhigh`** for strategic/architecture/statistics sweeps + bounded child **`GPT-6 Luna high/xhigh`** | `Astra max` reserved for R2 cross-crate financial invariants and paid-compute GO/STOP | Astra owns architecture, math, strict invariants, `desk_lab/` & synthesis; delegates volume Rust/harvesters/sweeps to leaf `Luna` (`depth=1`, disjoint paths, isolated build arena, explicit `delegate_task` brief clause using host provider from `orchestrator_capabilities`) |
| **Complex Backtests & Integration** | **`GPT-6.2 Sol high`** (`100%` `fplint` & QA precision) | — | Heavy non-Wiener MC, multi-track integration, anti-rake telemetry audits |
| **Controlled Pilot (`Terra`)** | **`GPT-6.1 Terra max`** + **6 receipted DoD checkpoints** (`FC-31`) | Never accept closeout missing any of the 6 checkpoints; A/B verify `max vs high` | Explicit fallback behavior for missing fields; typed `BLOCKED_*` exit valid at any stage |

## Execution Loop

1. **Freeze `desk_lab/` & Inputs:** Verify `desk_lab/SHA256SUMS`, staged Rust binaries (`bin/quant-okx`, `bin/quant-shock`, `bin/empirical-mc`), and immutable `staged_data/` hashes. Details: [desk-lab-contract.md](references/desk-lab-contract.md).
2. **Run Autonomous 4-Step Cheap Acceptance Loop (Zero Frontier Tokens):**
   `Author (narrow role + SOP) → Forensic QA v1 (lab_verify.py + 5 raw recomputations) → Autonomous Auto-Fix (role: autofix) → Re-Audit v2 (ACCEPT_CLEAN)`.
   Proven end-to-end in **`10.2 min`** (`215s + 176s + 143s + 76s`). Details: [autonomous-qa-loop.md](references/autonomous-qa-loop.md).
3. **Guard Concurrency & Mid-Flight Drift:** Run preflight admission BEFORE slot allocation with typed `block_reason` (`BLOCKED_PRIVACY`, `BLOCKED_UNAVAILABLE`, `BLOCKED_ENVIRONMENT`, `BLOCKED_QUOTA`, `TRANSPORT_RESET`, `RATE_LIMITED`, `BOUNDARY_VIOLATION`); reserve `opencode/*` free-tier primarily for short Forensic QA (`FC-30`); pilot `opencode-go/*` at **`8 → 10`** adaptive slots (`FC-21`); remove hard LOC caps on working scripts (`FC-26`) and attach `WATCHDOG-5` (`role: watchdog`) on long tracks.
4. **Escalate ONLY Survivors to Frontier:** Only `ACCEPT_CLEAN` candidates escalate to `GPT-6.2 Sol high` / `GPT-6 Luna xhigh` / GPU WRC/SPA multiple-testing gates.
5. **Close with attributed evidence.** Start the [peer-verdict recipe](../../assets/peer-verdict.recipe.json) before dispatch and close after the offline gate returns a receipt.
   ```bash
   scalens-v2 attempt start --recipe FILE --packet FILE
   scalens-v2 attempt close-checked --attempt-id ID --output FILE --receipt FILE [--fplint-scopes FILE] [--emit-inbox]
   ```
   Both calls use the default state directory from the [core task loop](../../../scalens/skills/scalens/SKILL.md). Use `scalens-v2 <command> --help` for local flags. For a direct `inbox emit`, pass `--ts now --protocol-version v3 --record-ledger` and retain coordinator, canonical role, campaign, wave, incident, SOP digest, block reason, active gates, explicit eligibility, and fplint v2 scope telemetry where available. Check attribution and eligibility with `report coverage`.

The [pair playbooks](../../../scalens/skills/scalens/references/pair-playbooks.md) own fleet routing. The 2026-12-02 blind A/B measured Astra `xhigh` at about 402 s and `max` at about 1,237 s. Use DeepSeek Flash off-peak at up to 10 admitted slots (04:00–06:00 and 10:00–01:00 UTC on weekdays, plus weekends). Use GPT-6 Luna during weekday peaks (01:00–04:00 and 06:00–10:00 UTC).
