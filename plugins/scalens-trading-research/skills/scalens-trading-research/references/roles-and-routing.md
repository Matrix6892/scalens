# Quant Model Routing & Narrow Roles (159-Event Empirical Matrix)

Calibrated from `/srv/agents/agent-home/.local/state/scalens-v2/memory/events.jsonl` across the `night-shift-20261201` and `crypto-shock-20261201` campaigns (`100+` agent-hours, blind A/Bs on `CS-01`, `CS-02`, `CS-11`, `Luna xhigh vs max`, and `24/24` + `11/11` forensic QA reviews).

---

## 1. Tiered Model Routing Matrix

### Tier A — Free-Tier Burst Leaders (`opencode/*`, ~15-run shared quota cliff `FC-30`)
Use FIRST for rapid harvesting, forensic QA, and 4-step autonomous loops until quota triggers `blocked_free_quota_limit`, then fail over automatically to Tier B (`opencode-go/*`):
- **`opencode/big-pickle` (`default`):** **#1 speed × accuracy leader.**
  - Authors: `184s` (`CS-02E`), `208s` (`CS-13`, 28 markets + `quant-okx`).
  - Forensic QA: **`7/7` (`25/25 = 100%` verified bugs, `0` paranoia_cut)** in `76–412s` (median `180s`); caught Muse's mismatched Paradex DTE, Hy4's P0 fee bug, typos in `CS-02` & `Iceman`, and independently uncovered the `fwdPx` effect.
- **`opencode/hy4-flash-free` (`high`):** **#2 leader & top `WATCHDOG-5` / Auto-Fixer.**
  - Forensic QA: **`3/3` (`106s, 115s, 115s`, `100%` precision)** — caught mechanical `37/44` V-rebound bias in `CS-03` and unconfirmed `confirm="0"` bar in `CS-07`.
  - Authors & Auto-Fix: `215s` (`CS-02F`), `336s` (`CS-11B`, `20× quant-okx` + `8× quant-shock` = `100%` `resultSha256` match), `143s` autonomous P0 fee fix (`role: autofix`).
- **`opencode/flint-40b-free` (`high`):** Solid secondary burst backup (`974s` QA with `6× quant-okx` catching copy-paste §3.2; `1,086s` author).

### Tier B — Sustained Subscription Workhorses (`opencode-go/*`, **Cap `<= 8–10` concurrent threads!**)
> **Updated `FC-21` Sustained Concurrency Law:** While short bursts at `12–13` survived overnight, sustained multi-hour campaigns at `14` concurrent `opencode-go/*` threads hit shared `Rate limit exceeded` kills after `~2.5h` (`DS-CS-12`, `DS-CS-10`, `MIMO-PRO`). Keep long campaigns at **`<= 8–10` concurrent `opencode-go/*` threads** (staggered `>= 5s`, max 3/burst).

- **`opencode-go/deepseek-v4.1-flash` (`high` default; `max` for deep author framing):**
  - **`high`:** **`27/29` verified, `137/138 (99.3%)` QA precision** (`24/24` overnight `DS-QA` = `100%`), `19–37m` QA (`1,161–1,606s` on `SOP v2.3`/`CS-02C`), `87m` dual-Rust author (`CS-11`). Preferred sustained sweep runner & fallback QA.
  - **`max`:** `69–139m` (`4,113–8,342s`) deep authors (`CS-01..CS-09`, `0` P0 on reviewed tracks, `DS-CS-12` ran `14,400` `quant-okx` calls). Always pair with `WATCHDOG-5` to prevent `FC-26` blank-line golfing.
- **`opencode-go/muse-spark-1.3-contributor` (`high`, STRICTLY PUBLIC DATA `FC-28`!):**
  - **Strong sustained Forensic QA sniper (`2/2`, `862s` & `912s`, `100%` precision):** caught `80/20 vs 90/10` weight P0 + verified `28/28` Rust receipts (`CS-11B`), and verified `56/56` cells (`CS-09`).
  - As author (`3,186s` `CS-01B`): fast, but missed different Paradex DTE → ALWAYS close with independent QA.

### Tier C — Frontier Engines (`codex-pro20`, Vint RAM Arena builds `1.2–1.4s`)
- **`gpt-6-luna` (`xhigh` DEFAULT; `max` only for large engine expansions):**
  - Direct A/B on `quant-shock`: **`xhigh` = `1,970s` (`275` steps, `18/18` tests, `fplint`-clean)** vs **`max` = `5,050s` (`770` steps, `26/26` tests, `fplint`-clean)**. `xhigh` is **`2.56×` faster** at identical code/oracle quality!
- **`gpt-6.2-astra` (`high` DEFAULT; `xhigh` for formal proofs):**
  - Premier **Lab Toolsmith & Semantic Arbiter**: built the entire `desk_lab/` (`staged_loader.py`, `lab_verify.py`, `20/20` tests incl. negative tests, 3-track smoke) in **`355s` (`5.9m`)**; `100%` QA precision (`9/9`).
- **`gpt-6.2-sol` (`high`):**
  - Primary **Complex Backtest, Non-Wiener MC & Integration Engineer**: `100%` `fplint`-clean, `100%` QA precision (`28/28`), `22–25m` median.
- **`gpt-6.1-terra` (`max` MANDATORY + `5–7` explicit DoD items — Anti-Bailout Rule `FC-31`):**
  - At `high` without DoD, `Terra` bailed out in **`61s`** (`5` steps) refusing to run a backtest when historical funding was absent.
  - **Prompt-Compiler Rule for `Terra`:** ALWAYS set `reasoningEffort: "max"` AND include **`5–7` numbered Definition-of-Done (DoD) criteria** that explicitly specify deterministic fallback behavior for missing optional series (e.g., *"If historical funding is absent for an instrument, run an explicit funding-sensitivity grid (`-20/0/+20 bps/8h`) and mark `funding_mode: sensitivity`; NEVER abort early when primary price/option data exists"*).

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
