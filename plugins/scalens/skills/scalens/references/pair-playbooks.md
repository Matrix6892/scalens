# Scalens v3 Pair Playbooks (`Coordinator → Worker` Combinations)

Record the coordinator on direct telemetry so `report synthesize` can attribute each pair. Resolve provider instance IDs at dispatch with `orchestrator_capabilities`.

## High-Gain Coordinator → Worker Matrix

| Pair (`Coordinator → Worker`) | Effort / Cap | Best For | Mandatory v3 Controls |
| --- | --- | --- | --- |
| **`Neon → Sol`** | `high` | Default fast applied implementation (`3×–5×` faster), UX/E2E, complex integration, mandatory independent QA before merging Astra (`100%` `fplint` & QA precision) | `admit` + `brief compile --coordinator gemini-4-neon --model gpt-6.2-sol --effort high` + isolated build arena |
| **`Neon → Astra`** | `xhigh` for strategic sweeps, `high` for routine QA/toolsmithing, `max` for R2 gates | Architecture, math, statistics, deterministic oracles, trust-boundary critique | Neutral QA phrasing (FC-8), separate build and benchmark locks (FC-10), explicit delete list (FC-13), bounded leaf work when authorized |
| **`Neon → Luna`** | `xhigh` (default) / `high` (volume) | Standalone heavy Rust engines (`xhigh` is `2.6×` faster than `max` at identical `fplint`-clean quality), high-volume clean implementation | Isolated `${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}` per worker, `fplint --pure domain`, `clippy -D warnings` |
| **`Neon → Terra`** | **`max` ONLY** (`FC-31`) | Controlled deep execution or second-opinion implementation when all acceptance criteria are receiptable | `admit` blocks non-`max` effort (`FC-31`); brief MUST specify **6 receipted DoD checkpoints** + explicit missing-field fallback; never accept partial closeouts |
| **`Neon → DeepSeek Flash`** | `high` (default) / `max` (deep framing), `<= 8–10` adaptive slots (`FC-21`) | Narrow empirical probes (`SCOPED-5`), JSON/data harvesting, compiled-oracle sweeps, `TRACE-5` reasoning audits (`high` = `100%` precision, `1.5–1.8×` faster), `WATCHDOG-5` | Bound deterministic tools (`broxy` / compiled oracles), Radical Turn-Batching (`<= 6` turns `FC-20`), `python3 -B`, workspace `.tmp` scratch (`FC-25`), NO hard `300 LOC` wall (`FC-26`) |
| **`Astra → Luna`** *(Depth=1, Owner Default)* | `high` / `xhigh`, `<= 2` concurrent children | Astra owns architecture, math, strict invariants & synthesis; child Luna builds volume Rust modules, harvesters, sweeps & scaffolding | Explicit `delegate_task` brief clause from [Neon protocol](neon-astra-protocol.md), disjoint writable paths, isolated arena per child, Luna starts NO subagents, Root keeps final acceptance |
| **`Astra → DeepSeek Flash`** *(Depth=1, Architect + Fast Fleet)* | `high`, `<= 4` concurrent leaf workers | Astra first builds & pins the deterministic oracle/harness (`SHA256SUMS` + `broxy`/CLI verifier), then spawns leaf DeepSeek Flash workers for sweeps, harvesting, and offline verification | Astra MUST run `scalens-v2 brief compile --coordinator gpt-6.2-astra --model deepseek-v4.1-flash` (`<= 250` tokens `L2+L3`), bind compiled tools so DeepSeek NEVER hand-computes math, enforce `<= 6` turns, `depth=1`, and `FC-28` privacy lock on free/contributor tiers |
| **`Sol → DeepSeek Flash / Free QA`** *(Depth=1, Builder + Cheap QA)* | `high` / free QA (`big-pickle`, `hy4-flash-free`), `<= 2` leaf workers | Sol builds clean code/tests, then dispatches 1–2 cheap leaf read-only QA or fixture-sweep workers before returning to Root | Check `scalens-v2 admit` (`FC-28` public-only on free/contributor endpoints, `FC-30` preserve free-tier QA headroom `>= 2`), read-only QA (`writable_paths: []`), Root still runs final consumer oracle |
| **`Zero-Frontier 4-Step Loop`** *(Teacher-Student)* | `Author (Flash/Hy4)` → `QA (big-pickle/Hy4/Flash)` → `AutoFix [max 1]` → `Re-Audit` | High-volume repeatable research, data pipelines, and empirical sweeps at zero frontier tokens | Frontier Teacher (`Neon`/`Sol`/`Astra`) wakes ONLY on: (a) novel failure class, (b) Toolsmith crystallization (`tool suggest`), (c) Canary rule retirement/rollback (`rule audit`), or (d) surviving candidate integration |

## Pre-Dispatch v3 Flow (Every Pair, < 50 ms, 0 Tokens)

Use the [core task loop](../SKILL.md) and command-local `scalens-v2 <command> --help`. Structured tasks use `attempt start --recipe FILE --packet FILE` then `attempt close-checked --attempt-id ID --output FILE --receipt FILE [--fplint-scopes FILE] [--emit-inbox]`. Use the same default state directory throughout. Direct `inbox emit` uses `--ts now --protocol-version v3`.

Apply the [fleet policy example](../../../assets/v3-registry-template/fleet-policy.example.json) in UTC. From Monday through Friday, swap to GPT-6 Luna during 01:00–04:00 and 06:00–10:00. DeepSeek Flash uses up to 10 slots during 04:00–06:00 and 10:00 until the next 01:00, plus weekends. Live availability, privacy, quota and admission still govern allocation. Resolve the policy's configured alias against the host's admitted provider.

## Cross-Project Calibration

- **Blind 2x2, 2026-12-02 (`{Sol, Astra} × {xhigh, max}`).** On this workload, `max` eliminated observed late-turn override blindness and dropped failure recall in both models. Compared with each model's `xhigh` arm, Sol `max` cost +41% wall time and Astra `max` cost +132%, with 0 factual errors and 0 fabrications observed for Astra `max`. A separate architecture A/B measured Astra at about 402 s on `xhigh` and 1,237 s on `max`. Keep `xhigh` for strategic, architecture, and statistics sweeps and reserve `max` for R2 gates such as cross-crate financial invariants and paid-compute GO/STOP.
- **Sol citation gate.** Before accepting Sol output that cites paths or URLs, run a deterministic `fs.exists` gate backed by `stat` in the cited worktree and version, then verify each cited URL with an authorized fetch and check that the resolved resource supports the citation. Record results per citation. Reject missing paths, unrelated URLs, and unresolved or unverified citations. Plausible paths without a filesystem check do not qualify.
- **DeepSeek Flash off-peak paired blind A/B.** `high` took 4,831 s and `max` took 5,407 s (+12% wall time, rounded). The `max` arm produced markedly deeper falsification on the paired workload. Use this evidence for deep falsification candidates and keep `high` for routine QA. Retain matched inputs, budgets and grading when testing transfer to another project.

## Pair Anti-Patterns (Fail Closed)

- **Depth `> 1` nesting:** Leaf workers (`Luna`, `DeepSeek`, free QA) NEVER spawn grandchildren (`admit` blocks `--depth 2`).
- **Frontier hand-holding single typos:** Never wake `Astra xhigh` or `Sol` to fix a routine formatting/hash bug — bind `broxy` or run 1 bounded cheap `autofix` loop.
- **Unpinned Astra → DeepSeek sweeps:** Never let `DeepSeek` approximate math that `Astra` can compile into a 5-minute deterministic binary and pin via `SHA-256`.
- **Training endpoints on private code (`FC-28`):** Never route private repos, keys, or proprietary strategies to `*-contributor*` or free-tier endpoints regardless of coordinator.
