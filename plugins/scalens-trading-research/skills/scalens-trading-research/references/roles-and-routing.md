# Quant Model Routing & Narrow Roles (159-Event Empirical Matrix)

Calibrated from `${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2` empirical ledgers across multi-campaign benchmarks (`100+` agent-hours, blind A/Bs on `CS-01`, `CS-02`, `CS-11`, `Luna xhigh vs max`, and `24/24` + `11/11` forensic QA reviews). Resolve actual provider instance IDs dynamically via `orchestrator_capabilities` on each host!

---

## 1. Tiered Model Routing Matrix

### Tier A — Free-Tier QA-Reserved Burst Leaders (`opencode/*`, ~15-run shared quota cliff `FC-30`)
**Reserve free-tier quota primarily for short independent Forensic QA (`76–176s`)** — forbid launching free-tier authors once reserved QA headroom is low (`SOL62-03` finding: `big-pickle` caught P0 bugs in 2–3m, while author bursts exhausted free quota). On `block_reason=BLOCKED_QUOTA`, fail over automatically to Tier B (`opencode-go/*`) with matching privacy tier:
- **`opencode/big-pickle` (`default`):** **#1 speed × accuracy leader.**
  - Authors: `184s` (`CS-02E`), `208s` (`CS-13`, 28 markets + `quant-okx`).
  - Forensic QA: **`7/7` (`25/25 = 100%` verified bugs, `0` paranoia_cut)** in `76–412s` (median `180s`); caught Muse's mismatched Paradex DTE, Hy4's P0 fee bug, typos in `CS-02` & `Iceman`, and independently uncovered the `fwdPx` effect.
- **`opencode/hy4-flash-free` (`high`):** **#2 leader & top `WATCHDOG-5` / Auto-Fixer.**
  - Forensic QA: **`3/3` (`106s, 115s, 115s`, `100%` precision)** — caught mechanical `37/44` V-rebound bias in `CS-03` and unconfirmed `confirm="0"` bar in `CS-07`.
  - Authors & Auto-Fix: `215s` (`CS-02F`), `336s` (`CS-11B`, `20× quant-okx` + `8× quant-shock` = `100%` `resultSha256` match), `143s` autonomous P0 fee fix (`role: autofix`).
- **`opencode/flint-40b-free` (`high`):** Solid secondary burst backup (`974s` QA with `6× quant-okx` catching copy-paste §3.2; `1,086s` author).

### Tier B — Sustained Subscription Workhorses (`opencode-go/*`, **Adaptive Quota `8 → 10` pilot!**)
> **Updated `FC-21` Adaptive Concurrency Law (`SOL62-03`):** Start at **`8` active `opencode-go/*` slots** across all orchestrators (hard pilot max `10`, `>= 5s` stagger, max `3` starts per `15s`). On `RATE_LIMITED`, back off `Retry-After` or `30/60/120s` and step down limit; raise `8 → 10` ONLY after **2 clean UTC hour boundaries**. Log active slot count & typed `block_reason` (`BLOCKED_PRIVACY`, `BLOCKED_UNAVAILABLE`, `BLOCKED_ENVIRONMENT`, `BLOCKED_QUOTA`, `TRANSPORT_RESET`, `RATE_LIMITED`, `BOUNDARY_VIOLATION`) before slot allocation!

- **`opencode-go/deepseek-v4.1-flash` (`high` default; `max` for deep author framing):**
  - **`high`:** **`27/29` verified, `137/138 (99.3%)` QA precision** (`24/24` overnight `DS-QA` = `100%`), `19–37m` QA (`1,161–1,606s` on `SOP v2.3`/`CS-02C`), `87m` dual-Rust author (`CS-11`). Preferred sustained sweep runner & fallback QA.
  - **`max`:** `69–139m` (`4,113–8,342s`) deep authors (`CS-01..CS-09`, `0` P0 on reviewed tracks, `DS-CS-12` ran `14,400` `quant-okx` calls). Always pair with `WATCHDOG-5` to prevent `FC-26` blank-line golfing.
- **`opencode-go/muse-spark-1.3-contributor` (`high`, STRICTLY PUBLIC DATA `FC-28`!):**
  - **Strong sustained Forensic QA sniper (`2/2`, `862s` & `912s`, `100%` precision):** caught `80/20 vs 90/10` weight P0 + verified `28/28` Rust receipts (`CS-11B`), and verified `56/56` cells (`CS-09`).
  - As author (`3,186s` `CS-01B`): fast, but missed different Paradex DTE → ALWAYS close with independent QA.

### Tier C — Frontier Engines (admitted Codex provider from `orchestrator_capabilities`, isolated build arena `1.2–1.4s` on RAM tmpfs)
- **`gpt-6-luna` (`xhigh` DEFAULT; `max` only for large engine expansions):**
  - Direct A/B on `quant-shock`: **`xhigh` = `1,970s` (`275` steps, `18/18` tests, `fplint`-clean)** vs **`max` = `5,050s` (`770` steps, `26/26` tests, `fplint`-clean)**. `xhigh` is **`2.56×` faster** at identical code/oracle quality!
- **`gpt-6.2-astra` (`high` DEFAULT; `xhigh` for formal proofs) + Auto `Astra → Luna` Hierarchical Delegation (Owner Default `2026-12-01`):**
  - Premier **Lead Architect, Lab Toolsmith & Semantic Arbiter**: built the entire `desk_lab/` (`staged_loader.py`, `lab_verify.py`, `20/20` tests incl. negative tests, 3-track smoke) in **`355s` (`5.9m`)**; `100%` QA precision (`9/9`).
  - **Automatic `Astra → Luna` Pairing:** When an Astra fleet is requested — even without naming Luna — Root and Astra automatically evaluate spawning bounded leaf `gpt-6-luna` (`high`/`xhigh`, `<= 2` concurrent children per Astra, `depth=1`) on the host's admitted Codex provider from `orchestrator_capabilities` for volume Rust engines, data harvesters, sweep runners, and scaffolding (no extra user ask needed!). Root MUST embed the explicit `delegate_task` authorization clause from core `neon-astra-protocol.md` in Astra's brief (disjoint writable paths, unique `${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}/<project>/<slug>/{target,tmp}`, `CARGO_BUILD_JOBS=3`, `Start NO subagents` for Luna; Root owns final acceptance).
- **`gpt-6.2-sol` (`high`):**
  - Primary **Complex Backtest, Non-Wiener MC & Integration Engineer**: `100%` `fplint`-clean, `100%` QA precision (`28/28`), `22–25m` median.
- **`gpt-6.1-terra` (`max` Pilot + 6 Receipted Checkpoints DoD — Anti-Bailout Rule `FC-31`, `SOL62-03`):**
  - At `high` without checkpoints, `Terra` bailed out in **`61s`** (`5` steps) refusing to run a backtest when historical funding was absent. Treat `max vs high` as an **open A/B hypothesis** on a frozen task until empirically confirmed.
  - **6 Mandatory Receipted Checkpoints (auto-reject "completed" closeout missing any; typed `BLOCKED_*` with proof allowed at any stage):**
    1. Input manifest SHA-256 & environment probe (`staged_loader` + binaries).
    2. Sealed `PREREGISTRATION.md` + equal-risk null controls + explicit missing-data fallback (e.g., funding sensitivity grid `-20/0/+20 bps/8h`).
    3. Minimal runnable calculation artifact (smoke output on disk).
    4. Full calculation run + pinned Rust oracle receipts (`resultSha256`).
    5. Mandatory `--test` self-tests + offline `desk_lab/lab_verify.py --run-verify` (`exit 0`).
    6. Clean handoff packet for independent QA review.

### Avoid / Do Not Dispatch
- **Lost blind A/B (`CS-02`):** `opencode-go/mimo-v2.6-flash` (`6,810s`, no edge over DeepSeek), `opencode-go/beam-free` (`5,197s`, added price bps + IV vol-bps), `opencode-go/iceman-contributor-free` (`4,487s`, mixed PnL/NAV + numeric drift).
- **Disabled / Unavailable / Deprecated (`FC-17` instant `5–7s` fail):** `opencode-go/step-5-preview`, `opencode-go/minimax-m3.1-flash`, `opencode/glm-5.3-flash-free`, `opencode/inkling-2-small-free`.

---

## 2. Four Narrow Cheap-Model Roles

1. **`Data/JSON Harvester` (`big-pickle` / `hy4-flash-free` → `DeepSeek high`):**
   - Calls `desk_lab/staged_loader.py` ONLY (`load_candles`, `load_option_chain`, `load_insurance`).
   - Outputs `INPUT_SHA256SUMS`, accepted vs `dropped_unconfirmed` counts, explicit `OptionQuote` currency/settlement/contract-size table, and missing-quote inventory. Zero ad-hoc JSON slicing.
2. **`Rust-Engine Sweep Runner` (`DeepSeek high/max` / `hy4-flash-free`):**
   - Builds frozen parameter grids and invokes compiled `bin/quant-okx`, `bin/quant-shock`, `bin/empirical-mc`.
   - Saves exact request payloads / argv arrays + `data` + `resultSha256` into `metrics.json` (`quant_okx_receipts` / `quant_shock_receipts`). Never re-implements Black-Scholes, bootstrap, NW-t, or DSR in Python.
3. **`Forensic QA Sniper` (`big-pickle` / `hy4-flash-free` → `Muse high` [public] / `DeepSeek high`):**
   - Runs `desk_lab/lab_verify.py <track> --run-verify` first; independently recomputes `>= 5` numbers from raw `staged_data/`; cross-checks Rust receipts; attacks `ERR-16..27`; emits `PEER_REVIEW.md` + `PEER_VERDICT.json` (`scalens-v2 triage` native schema, `<= 8` root-cause findings, `0` paranoia).
4. **`WATCHDOG-5 Observer` (`hy4-flash-free` / `DeepSeek high`):**
   - Wakes ONLY at `items >= 40` / `wall >= 20m` / `>= 3` error loops; catches blank-line golfing (`FC-26`), Rust-engine bypasses, `ERR-27` currency mixups, or `FC-25` `/tmp` writes; emits `WATCHDOG_VERDICT.json` (`ON_TRACK` | `DRIFT_STEER` | `KILL_RESPAWN`) + 1-line `next_prompt_patch`.
