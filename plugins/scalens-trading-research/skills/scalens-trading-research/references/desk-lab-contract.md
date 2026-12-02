# Deterministic Quant Lab Contract (`desk_lab/` · Compiled Rust Engines · `ERR-16..27`)

Reference contract distilled from a live derivatives-research `desk_lab/` (built by `GPT-6.2 Astra high`, `20/20` unit+negative tests) and light-model quant SOPs. Reuse this structure in any trading/derivatives research campaign.

---

## 1. Mandatory Ingestion & Verification Harness (`desk_lab/`)

1. **Single Data Adapter (`desk_lab/staged_loader.py`):**
   - `load_candles(instrument, interval)` → returns `(accepted_rows, dropped_unconfirmed)` so an unclosed `confirm="0"` candle NEVER corrupts the final return.
   - `load_option_chain(venue, family)` → returns typed `OptionQuote` records (`quote_currency`, `settlement_currency`, `contract_size`, separate `bid`, `ask`, `mark`).
     - OKX `BTC-USD`: `1` contract = `0.01 BTC`; BTC premium = `ask_per_underlying * 0.01`; show USD conversion under BOTH Deribit spot AND OKX expiry `fwdPx`.
     - Deribit `SOL`: index is quoted in `USDC` (researcher must explicitly declare `USDC→USD` conversion).
     - Paradex / Aevo: unit = `1` underlying (order step is NOT a contract multiplier); preserve `mark` on empty books and check depth/slippage separately.
   - `load_insurance(family)` → keeps family vs exchange-wide insurance figures strictly separate (`BTC-USDT` family vs total venue pool).
   - For open interest, record BOTH native units and their USD/coin ratio to cross-check implied price against an independent spot price at the same timestamp.

2. **Compiled Rust Calculation Engines (`bin/`):**
   - **`bin/quant-okx`:** `expected_value`, `block_bootstrap_mean`, `newey_west_mean`, `deflated_sharpe`, `cscv_pbo`, `simulate_orders`. Store `quant_okx_receipts` (`request`, `data`, `resultSha256`) in `metrics.json`.
   - **`bin/quant-shock`:** Black-Scholes, inverse-put double-convexity, 5-path payoffs, Monte-Carlo shock paths. Store `quant_shock_receipts` (`args`, `data`, `resultSha256`) in `metrics.json`.
   - **`bin/empirical-mc`:** Non-Wiener empirical crash/bootstrap Monte-Carlo engine (missing binary raises `FileNotFoundError`; agree deterministic schema without volatile wall-time fields before hashing!).
   - Always check `exit_code == 0` before consuming stdout; pass relative paths and separate flag/value argv tokens; pin fixed seeds.

3. **Offline Bubblewrap Gate (`desk_lab/lab_verify.py`):**
   ```sh
   (cd desk_lab && uv run --offline --no-project python3 -B -m unittest)
   uv run --offline --no-project python3 -B desk_lab/lab_verify.py tracks/<track_slug> --run-verify
   (cd desk_lab && sha256sum -c SHA256SUMS)
   ```
   - Runs `verify.sh` inside offline `bubblewrap` (no network, read-only system/inputs/binaries, private `/lab/.tmp <= 64 MiB`, `150s` timeout; isolation failure = `FAIL`).
   - Checks line-1 safety header (exact safety sentence on line 1, model provenance metadata AFTER line 1), clean directory (`0` `__pycache__`), single canonical relative manifest under `evidence_root` (`PREREGISTRATION.sha256` / `INPUT_SHA256SUMS` / `SHA256SUMS` resolving identically from track, evidence, and scratch dirs; rejecting missing suffixes, duplicates, or unbound symlinks — `CS01b/CS02/CS03`), replays declared Rust receipts (`data` + `resultSha256`, documenting spot+rate vs Black-76 convention), and **MANDATORILY reloads `staged_observations`** for all new tracks (rejecting unconfirmed `confirm="0"` timestamps like `CS07`, currency mismatches, or wrong contract premiums).
   - Exit codes: `0 = PASS` (admitted to independent QA), `1 = WARN` (blocks admission!), `2 = FAIL` (blocked). Legacy tracks without the new contract stay explicitly marked `migration` until upgraded.

---

## 2. Quant Anti-Self-Deception Checklist (`ERR-16..27` + `SOL62-03` Leak Closures)

Every author `--test` suite (min 3 tests) and every Forensic QA pass MUST enforce:

- **`ERR-21` Sign-Aware Barriers:** Short positions must NEVER trigger stop-loss on favorable moves; verify both long and short stop/TP directions with explicit synthetic fixtures.
- **`ERR-22` Per-Asset Lookup, Same-DTE Ranking & Scenario Weights:** Never index `bars[COINS[0]]` for another asset; verify portfolio PnL equals exact sum of leg payouts (`< 1e-6`), higher IV/longer tenor increases put value, and `K2 > K1 ⇒ Put(K2) >= Put(K1)`. For cross-venue option rankings, match expiry DTE, strike, depth, and price type (never mix `86.6d` vs `114.6d` ungrouped — `CS01b`). For expected-value grids, verify explicit scenario probability weights sum to `1.0` and match weighted sums (never pass an unweighted grid average as weighted EV — `CS11b` P0!).
- **`ERR-23` Ledger, Rebound-Base Fee & Single-Count Funding Reconciliation:** Daily equity curve / NAV MUST reconcile independently with trade ledger (`CS02d`) + single-counted funding; fee-multiplier invariance test (`0, 1, 2, 4×` — `CS02f` P0!) MUST verify exit fees are charged on post-rebound conversion value; stop/liquidation exits MUST pay full exit fees + slippage; entry-bar stop/TP MUST be checked (`FC-23`).
- **`ERR-24` Non-Cancelling Causal Mutation & Leakage Negative Control (`FC-22`):** Mutate raw input files strictly after `t` with additive/bar-varying shocks (NEVER uniform `*1.37`!). Past decisions change `< 1e-12`, future outputs change `> 0` (`> 1e-8` on sensitive fixture), AND include a second negative control injecting intentional future leakage that MUST FAIL (`CS03` future-minimum selection check). Vacuous price-channel delta `< 1e-8` blocks `CLEAN`/`ACCEPT`.
- **`ERR-25` Equal-Risk Cash & Unhedged Baselines:** Compare every hedged/rotated strategy against **pure cash**, **unhedged spot/perp hold**, and **simple linear short** at the **exact same worst-case loss budget / risk exposure** AND trade-count-matched additive null control (`train + holdout == full`).
- **`ERR-26` Funded-Only & Horizon Splits:** Separate funded-only days from zero-funding gaps; enforce exact horizon spans (never score truncated `38h` windows as `72h`); never emit bare `"verdict": "KILL"` without `universe`, `mandate_met`, and `verdict_scope`.
- **`ERR-27` Inverse vs USDT Settlement Currency & Explicit Naming:**
  - Never use bare `size` — name units explicitly (`put_premium_usdt`, `inverse_payout_btc`, `inverse_payout_usd_at_recovery`, `notional_btc`, `collateral_sol`).
  - **BTC-settled inverse put:** `payout_btc = max(0, K - S_end) / S_end`; immediate conversion at crash gives `max(0, K - S_end)` USD, holding BTC to rebound gives `max(0, K - S_end) * (S_rebound / S_end)` USD, chain freeze / `S_end -> 0` gives `$0`!
  - **USDT-settled linear put:** `payout_usdt = max(0, K - S_end)` adjusted by explicit `u_peg`. Never mix the two or add price bps to IV vol-bps!
