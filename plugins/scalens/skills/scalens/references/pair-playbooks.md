# Scalens v3 Pair Playbooks (`Coordinator → Worker` Combinations)

Model performance depends on the **pair**, not only the worker model. Always record `--coordinator <model>` on every `scalens-v2 memory record`, `attempt finish`, and `inbox emit` so `scalens-v2 report synthesize` updates the live empirical `pair_matrix`. Resolve every `providerInstanceId` dynamically via `orchestrator_capabilities` — never hardcode account names or host paths.

## High-Gain Coordinator → Worker Matrix

| Pair (`Coordinator → Worker`) | Effort / Cap | Best For | Mandatory v3 Controls |
| --- | --- | --- | --- |
| **`Neon → Sol`** | `high` | Default fast applied implementation (`3×–5×` faster), UX/E2E, complex integration, mandatory independent QA before merging Astra (`100%` `fplint` & QA precision) | `admit` + `brief compile --coordinator gemini-4-neon --model gpt-6.2-sol --effort high` + isolated build arena |
| **`Neon → Astra`** | `high` (R1/arch/toolsmith/routine QA) / `xhigh` (hard proofs) / **`max` (R2 high-stakes multi-stage GO/STOP gates)** | Architecture, strict math/invariants, deterministic oracle/harness toolsmithing, deep trust-boundary critique. **Blind A/B calibration (`high` `707s` vs `max` `1,541s`, `0` false alarms each):** `high` is the high-ROI default (`< 0.5×` time, catches `~80%+` headline blockers); **`max`** earns its `2.18×` wall cost specifically on **R2 paid-compute / multi-stage pipeline pre-flight GO/STOP gates** (`+7` unique findings including a silent cross-stage P0 + compiled diagnostic bridge). | Mandatory `codex-neutral-qa-phrasing` (`FC-8`), split `.cargo.lock` / `.bench.lock` (`FC-10`), explicit delete-list (`FC-13`), auto-evaluate child Luna (`owner default 2026-12-01`) |
| **`Neon → Luna`** | `xhigh` (default) / `high` (volume) | Standalone heavy Rust engines (`xhigh` is `2.6×` faster than `max` at identical `fplint`-clean quality), high-volume clean implementation | Isolated `${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}` per worker, `fplint --pure domain`, `clippy -D warnings` |
| **`Neon → Terra`** | **`max` ONLY** (`FC-31`) | Controlled deep execution or second-opinion implementation when all acceptance criteria are receiptable | `admit` blocks non-`max` effort (`FC-31`); brief MUST specify **6 receipted DoD checkpoints** + explicit missing-field fallback; never accept partial closeouts |
| **`Neon → DeepSeek Flash`** | `high` (default) / `max` (deep framing), `<= 8–10` adaptive slots (`FC-21`) | Narrow empirical probes (`SCOPED-5`), JSON/data harvesting, compiled-oracle sweeps, `TRACE-5` reasoning audits (`high` = `100%` precision, `1.5–1.8×` faster), `WATCHDOG-5` | Bound deterministic tools (`broxy` / compiled oracles), Radical Turn-Batching (`<= 6` turns `FC-20`), `python3 -B`, workspace `.tmp` scratch (`FC-25`), NO hard `300 LOC` wall (`FC-26`) |
| **`Astra → Luna`** *(Depth=1, Owner Default)* | `high` / `xhigh`, `<= 2` concurrent children | Astra owns architecture, math, strict invariants & synthesis; child Luna builds volume Rust modules, harvesters, sweeps & scaffolding | Explicit `delegate_task` brief clause from [Neon protocol](neon-astra-protocol.md), disjoint writable paths, isolated arena per child, Luna starts NO subagents, Root keeps final acceptance |
| **`Astra → DeepSeek Flash`** *(Depth=1, Architect + Fast Fleet)* | `high`, `<= 4` concurrent leaf workers | Astra first builds & pins the deterministic oracle/harness (`SHA256SUMS` + `broxy`/CLI verifier), then spawns leaf DeepSeek Flash workers for sweeps, harvesting, and offline verification | Astra MUST run `scalens-v2 brief compile --coordinator gpt-6.2-astra --model deepseek-v4.1-flash` (`<= 250` tokens `L2+L3`), bind compiled tools so DeepSeek NEVER hand-computes math, enforce `<= 6` turns, `depth=1`, and `FC-28` privacy lock on free/contributor tiers |
| **`Sol → DeepSeek Flash / Free QA`** *(Depth=1, Builder + Cheap QA)* | `high` / free QA (`big-pickle`, `hy4-flash-free`), `<= 2` leaf workers | Sol builds clean code/tests, then dispatches 1–2 cheap leaf read-only QA or fixture-sweep workers before returning to Root | Check `scalens-v2 admit` (`FC-28` public-only on free/contributor endpoints, `FC-30` preserve free-tier QA headroom `>= 2`), read-only QA (`writable_paths: []`), Root still runs final consumer oracle |
| **`Zero-Frontier 4-Step Loop`** *(Teacher-Student)* | `Author (Flash/Hy4)` → `QA (big-pickle/Hy4/Flash)` → `AutoFix [max 1]` → `Re-Audit` | High-volume repeatable research, data pipelines, and empirical sweeps at zero frontier tokens | Frontier Teacher (`Neon`/`Sol`/`Astra`) wakes ONLY on: (a) novel failure class, (b) Toolsmith crystallization (`tool suggest`), (c) Canary rule retirement/rollback (`rule audit`), or (d) surviving candidate integration |

## Pre-Dispatch v3 Flow (Every Pair, < 50 ms, 0 Tokens)

1. **Preflight admission (`scalens-v2 admit`):**
   ```bash
   scalens-v2 admit --coordinator <coord_model> --model <worker_model> --effort <effort> \
     --role <author|reviewer|watchdog|autofix> --data-class <public|private> \
     --active-slots <N> --depth <0|1> --pins <pins.json> --tools <t1,t2> --scratch-dir <dir>
   ```
   Never allocate a slot if `admit` exits `1` — inspect `block_reason` (`BLOCKED_PRIVACY`, `BLOCKED_UNAVAILABLE`, `BLOCKED_ENVIRONMENT`, `BLOCKED_QUOTA`, `RATE_LIMITED`, `BOUNDARY_VIOLATION`) and fail over cleanly. Before launching heavy R2 `max`/`xhigh` frontier audits when multiple provider instances exist in `orchestrator_capabilities`, also check any available read-only host quota probe (e.g., `agent-quota --provider gpt --json --no-save`) to pick the instance with higher headroom and avoid mid-run `BLOCKED_QUOTA` cliffs; if a mid-run cliff still occurs, salvage captured empirical probe logs before launching a fresh run on the healthy provider.
2. **Compile minimal scoped brief (`scalens-v2 brief compile`):**
   ```bash
   scalens-v2 brief compile --coordinator <coord_model> --model <worker_model> \
     --release <rel> --effort <effort> --task-class <class> --domain <domain> \
     --state-dir "${SCALENS_CANONICAL_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2}" \
     --base-brief <task.md> --kind <t3-delegate|t3-review|ambition-wave> --out <compiled.md>
   ```
   Guarantees `<= 250` tokens of `L2 + L3` prose, binds host tools (`broxy`, `fplint`, compiled oracles) in `L1`, isolates models/pairs/domains, seals `brief_sha256`, and runs `FC-8` cyber-filter lint before dispatch.
3. **Auto-report outcomes (`scalens-v2 inbox emit --record-ledger`):**
   Pass `--coordinator <coord_model>` every time (and on reviewer runs pass BOTH `--verified-bugs N` and `--paranoia-cut M`, e.g. `--paranoia-cut 0`, so `qa_precision` stays non-partial). Routine verified runs append silently to `events.jsonl`; novel failures, `FC-8` triggers, blocks, and `>= 2` repeats emit a pending inbox incident and return `notify_thread` when registered on this host.

## Pair Anti-Patterns (Fail Closed)

- **Depth `> 1` nesting:** Leaf workers (`Luna`, `DeepSeek`, free QA) NEVER spawn grandchildren (`admit` blocks `--depth 2`).
- **Frontier hand-holding single typos:** Never wake `Astra xhigh` or `Sol` to fix a routine formatting/hash bug — bind `broxy` or run 1 bounded cheap `autofix` loop.
- **Unpinned Astra → DeepSeek sweeps:** Never let `DeepSeek` approximate math that `Astra` can compile into a 5-minute deterministic binary and pin via `SHA-256`.
- **Training endpoints on private code (`FC-28`):** Never route private repos, keys, or proprietary strategies to `*-contributor*` or free-tier endpoints regardless of coordinator.
