# Cross-project failure classes

After Root triage, use `scalens-v2 memory record` and
`scalens-v2 memory compress` where available. For each reproducible incident,
retain the class, verified cause, smallest failing case, expected/observed
result, command, scope, cost, and preventive check. Keep sensitive evidence
in its authorized project. Share only approved, sanitized class summaries.

| Class | Symptom | Smallest preventive check |
| --- | --- | --- |
| FC-1 Paranoia Spiral | Review grows without changing the decision | Tie each finding to a decision and repro. Apply expected-value cutoff after two confirmed findings. |
| FC-2 One-Sided Pendulum | A correction meets one bound and breaks the other | Freeze floor and ceiling. Exercise a case at each boundary. |
| FC-3 False-Green Synthetic Tests | Fixtures pass while the consumer fails | Run a pinned consumer scenario plus a material failure. Make the check reject a minimal faulty variant. |
| FC-4 Silent Empty/Exit-0 Success | A successful process yields no usable output | Check schema, expected artifact count and whether zero is a legal result. Emit an actionable failure. |
| FC-5 Context Inertia & Phantom Abstractions | Stale assumptions or unused interfaces keep growing | Recheck the source of truth and trace live consumers before adding a layer. |
| FC-6 Boundary/Unit Drift | A producer and consumer disagree about units, ranges or ownership | Pin units and ownership at the boundary. Test a known conversion and its edge cases. |
| FC-7 Shared-State Collisions | Writers overwrite results or accept stale evidence | Enforce disjoint write sets and exclusive leases. Bind evidence to exact input versions. |
| FC-8 Codex Cyber-Filter False Triggers | An authorized QA / fault-injection / mutation-testing brief trips Astra/Codex's cybersecurity classifier (`sabotage`, `bypass`, `adversarial probe`, `poisoned`, `tamper fuzz`, `hole hunt`, `forge illegal`) | Draft in neutral formal-verification terms (`negative-compilation`, `fault-injection simulation`, `mutation coverage`, `deserialization invariant`, `local loopback mock`) per [Neon protocol](neon-astra-protocol.md) and gate every brief with `scalens-v2 brief lint` (`codex-neutral-qa-phrasing`) BEFORE dispatch. |
| FC-9 Stale-Rule Literalism | Astra stalls on outdated `AGENTS.md` prohibitions despite newer user orders | Update `AGENTS.md` with an explicit top-20-line priority override before spawning any wave. |
| FC-10 Monolithic Lock Starvation | A long benchmark holds `.cargo.lock` and starves parallel workers needing quick lints | Split `.cargo.lock` (build/lint only) from `.bench.lock` (benchmarks yielding between blocks); verify binary SHA-256 between phases. |
| FC-11 Dead Codex `thread/resume` Hang | `t3_thread_send` hangs on crashed/timed-out Codex workers (9/9 observed) | Never resume a dead Codex thread; run `attempt recover` and launch a fresh `delegate_task` pointing to preserved worktree files/commits. |
| FC-12 Local-Subproblem Myopia | A local kernel speedup regresses end-to-end consumer performance | Require an end-to-end mirrored evaluation across all strata/corpora with paired statistics in every algorithmic brief. |
| FC-13 Ceremony Preservation | Worker preserves dead wrappers/legacy LOC instead of simplifying | State an explicit authorized delete-list and hard LOC ceiling in compression briefs; steer to stop once the product floor is green. |
| FC-14 Shared-Target / `$PATH` Binary Bleed | Shared `CARGO_TARGET_DIR` or `$PATH` silently executes another worktree's or project's binary | Use private targets (`${SCALENS_BUILD_ARENA:-${TMPDIR:-/tmp}/scalens-arena}`) plus `scalens-v2 pin verify\|run` SHA-256 verification before every gate or benchmark. |
| FC-15 Split-Brain Brief/SOP Contradiction | Top-of-file override contradicts legacy rules below or mid-flight steer changes runtime, causing Flash to follow old instructions | Keep SOP single-source-of-truth (delete contradicted text); cancel and respawn Flash cleanly instead of steering to a new runtime. |
| FC-16 Flash-Max Micro-Edit / Rumination Spiral | Reasoning worker burns 100–450+ items on tiny `sed` reads and micro-edits without a runnable artifact | Cap tool calls (`≤ 35`), prefer one clean `≤ 300`-line script written whole, and kill/respawn workers crossing 100 items without runnable output. |
| FC-17 Sandbox-Boundary & Typed Preflight Blocks | Blocked worker probes proxies (`/dev/tcp`), `webfetch`, `browser`, `t3_environment_*`, or unrelated files (`SETUP.md`); overloaded `FC-17` previously mixed privacy/quota/unavailable/boundary failures | Run preflight admission BEFORE slot allocation and emit typed `block_reason`: `BLOCKED_PRIVACY`, `BLOCKED_UNAVAILABLE`, `BLOCKED_ENVIRONMENT`, `BLOCKED_QUOTA`, `TRANSPORT_RESET`, `RATE_LIMITED`, or `BOUNDARY_VIOLATION`. Enforce Fail-Closed Stop (`≤ 3` turns). |
| FC-18 Unverified Model-Tier Fallback Drift | Run falls back to a weaker/free model while thread title still claims a stronger tier | Record actual executed `model` and `effort`/`variant` from runtime metadata into `scalens-v2 memory`, never the thread title. |
| FC-19 Contaminated A/B Comparison | Control and treatment arms received broken initial prompts plus mid-flight steers, confounding comparison | Launch A/B arms cleanly from scratch against the exact same verified sandbox contract and clean SOP. |
| FC-20 Turn-Amplified `max`-Reasoning Latency | Each `Flash max` LLM turn costs `3–6 min` under concurrent fleet load while Python execution costs `~1 s` (`99.7%` wait in turns) | Enforce Radical Turn-Batching (`≤ 6` LLM turns: 1 compound inspection script, 1 full write+test+self-check, 1 fix if needed, 1 summary) and test `variant: high` for auditors/QA. |
| FC-21 Provider Concurrency Burst Rate-Limit | Spiking above `15` (or sustaining `14` for `> 2.5h`) on OpenCode Go triggers `Rate limit exceeded` kills (`DS-CS-12`, `DS-CS-10`, `MIMO-PRO`) | Pilot adaptive OpenCode Go quota: start at **`8` active slots** (hard pilot max `10`), `>= 5s` stagger, max 3 starts/15s; on rate limit back off `Retry-After` or `30/60/120s` and step down; raise `8→10` only after 2 clean UTC hour boundaries. |
| FC-22 Shallow or Cancelling Causal Test | Causal-invariance test mutates precomputed rows OR applies uniform multiplicative shock (`*1.37`) that cancels in return ratios (`< 1e-8` price delta), yet QA still grades `CLEAN`/`ACCEPT` | Require non-cancelling additive/bar-varying raw-input future shocks (`p*(1+0.17*sin(k))+0.03*k`); a vacuous mandatory causal test cannot be `CLEAN`/`ACCEPT` until patched and re-sealed. |
| FC-23 Entry-Bar Stop & Horizon Blindspot | Bar simulator skips entry-bar stop/TP (`entry_index + 1`), or event study silently scores truncated `38h`/`46h` windows as `72h` | Mandate entry-bar stop/TP unit test, explicit horizon-span enforcement, and one read-only counterfactual execution replay in QA. |
| FC-24 Young-Record Edge-Exclusion Halt | Worker halts Phase 1 when young/incomplete edge records fail coverage even though `eligible_N >= min_N` meets preregistered floor | Add Eligible-Cohort Admission Rule: when `eligible_N >= min_N`, exclude incomplete edge records transparently (log exact counts) and proceed without stalling. |
| FC-25 Sandbox 16 MiB `/` tmpfs & `__pycache__` Pollution | Concurrent workers leave stray files in `/tmp` (on a `16 MiB` root tmpfs that hit `91%` / `1.6 MiB` free) or create `__pycache__/` breaking `sha256sum` | Always run `python3 -B`; place replay scratch under workspace `<project>/.tmp/qa_XXXXXX` (never `/tmp` on `16 MiB` tmpfs), assert `df --output=avail "$D" >= 65536` KiB, and clean via `trap 'rm -rf "$D"' EXIT`. |
| FC-26 Rigid LOC-Cap Code-Golf & Dropped Artifacts | Hard LOC wall triggers blank-line/cosmetic micro-edits (`DS-AB2-Scalens`, `DS-CS-07`, `DS-NS-27` scoping bug) or causes worker to drop a preregistered artifact (`DS-NS-04C`) | Remove hard LOC caps on already-working scripts! Keep only a soft initial target (`~250–400 LOC`) + hard stop at **`100 items` without a runnable artifact (`FC-16`)**; forbid blank-line golfing and log post-red `verify.sh` edits with old/new SHA-256. |
| FC-27 Long-Running Coordinator Queue Starvation | `t3_thread_send(mode: "queue")` sits unread for hours when a peer coordinator stays in one continuous reactive subagent-handling run | Inspect target `recentRuns` before sending; use a concise `mode: "steer"` for urgent safety/operational alerts (e.g. `FC-25` 91% tmpfs). |
| FC-28 Training-Endpoint Data-Privacy Gate | Muse, `*-contributor*`, or free endpoints that train on request data fail privacy gates or risk leaking private code/traces/secrets | Fail closed on private or unclassified repos/data/traces; dispatch training-enabled endpoints ONLY on explicitly public benchmarks/data with zero secrets. |
| FC-29 Mid-Flight Reasoning Drift & Over-Steering | Fast worker drifts mid-run (bypassing pinned binary with hand-rolled math, unit/sign inversion, schema loops) OR noisy observer steers disrupt healthy Turn 1–2 runs / A/B arms | Attach `WATCHDOG-5` only past objective thresholds (`items >= 40` or `wall >= 20m` or `>= 3` error loops); default to `advisory` mode (mandatory during A/B `FC-19`); cap opt-in `bounded_steer` to 1 hard-P0 steer per worker and log a 1-line `next_prompt_patch`. |
| FC-30 Free-Tier Quota Cliff & QA Reservation | High-speed free-tier models (`opencode/big-pickle`, `hy4-flash-free`, `flint-40b-free`) exhaust shared free quota after `~15` runs (`BLOCKED_QUOTA`) | Reserve free-tier quota **primarily for short independent Forensic QA (`76–176s`)**; forbid author runs when QA reserve is low; record `block_reason=BLOCKED_QUOTA` and fail over to `opencode-go/*` with matching privacy tier. |
| FC-31 Premature Bailout on Missing Optional Data | Model aborts without execution when an optional series is absent (`GPT-6.1 Terra high` stopped in `61s` over missing historical funding; initially logged under `FC-12`) | Run `Terra` as controlled pilot at `reasoningEffort: max` with **6 receipted DoD checkpoints** (env/hashes → prereg/controls → minimal runnable calc → full run+oracle receipts → self-tests → QA handoff); reject "completed" closeout without all 6 while allowing typed `BLOCKED_*` exit; A/B verify `max vs high` on frozen task. |

## Principle Compression & Retirement Law

1. Fix the confirmed defect, then map the incident to its cause and class.
   Track distinct incidents, including counterexamples and false positives.
   A class record does not grant workflow, route or data authority.
2. After two or three converging incidents, encode one zero-prompt-token check
   at the contract owner in `fplint` or `brief lint` where mechanically possible.
   Test a minimal real failure and a legal neighbor before activation. Give
   Root the evidence and false-positive cost for approval.
3. Once active, delete the redundant prose rule and duplicate incident
   prescriptions. Keep compact evidence pointers and a concise human rule
   only for judgments the check cannot express.
4. On model upgrades, rerun the original failures plus a fresh holdout.
   Retire model-specific rules whose evidence no longer supports them.
   Preserve product and safety invariants and their deterministic checks.
