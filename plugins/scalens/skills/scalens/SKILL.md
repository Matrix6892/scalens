---
name: scalens
description: "Scalens v3 Failure-to-Tool Compiler & Multi-Model Orchestrator. Orchestrates T3 work across Neon, Sol, Astra, Luna, Terra, and fast fleets (DeepSeek Flash, free QA, WATCHDOG-5, TRACE-5) using zero-token preflight (admit), <=250-token version/pair-scoped brief compilation (brief compile), Struggle-to-Tool crystallization (tool suggest -> broxy/fplint/Toolsmith), Canary rule retirement (rule audit), Pair Playbooks (Neon->Sol/Astra/Luna/Terra/DeepSeek, Astra->Luna/DeepSeek, Sol->Flash/Free QA), and automatic cross-project inbox reporting. Trigger immediately on «$scalens Амбициозно» / «scalens амбициозно»."
---

# Scalens v3 (Failure-to-Tool Compiler)

Root owns intent, scope, dispatch, integration, and final acceptance. A Worker gets one bounded outcome and returns evidence. [IA-0006](../../../../docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md) sets the policy. **Core v3 principle:** recurring deterministic worker mistakes migrate out of prose prompts into **pinned deterministic tools** (`broxy`, `fplint`, compiled domain oracles) while residual prose rules stay version/pair-scoped (`<= 250` tokens `L2+L3`) and auto-retire via Canary Holdout on model upgrades.

## Fast trigger: «$scalens Амбициозно» / «scalens амбициозно»

When the user says **`$scalens Амбициозно`** or **`scalens амбициозно`** (case-insensitive, even with no extra prompt) or a project sets `ambition: high`, load [Ambition × Empiricism Engine](references/ambition-engine.md) and immediately execute this read-only Stage 0 sequence before asking questions:

1. Run `scalens-v2 ambition scan --project .` (plus `fplint --map` for Rust) and inspect the real codebase, manifests, hot paths, tests, benchmarks, and consumer entrypoints.
2. Synthesize **5–8 project-native & principal-specialist goals** above the user's current domain vocabulary (the six generic operators are only a starter floor, never a closed list).
3. Rank goals by real consumer impact and ceiling (**Oracle-Substitution Ceiling Probe**), explaining the concrete mechanism and expected delta.
4. Propose **Wave 1** with a frozen baseline (`input_sha256`), strict falsifiable empirical acceptance criteria, budget, kill/revert trigger, and the mandatory **Be Empirical & Prove Empirically** subagent directive from [Neon protocol](references/neon-astra-protocol.md) (compiled & checked via `scalens-v2 admit` + `brief compile --kind ambition-wave` + `packet check`).
5. For a Rust project, preview `scalens-v2 onboard --project . --profile ironclad` and review the proposed verification checklist. Apply only the authorized changes.

## Roles & Pair Routing (Full Matrix: [Pair Playbooks](references/pair-playbooks.md))

| T3 role / pair | Model and effort | Job |
| --- | --- | --- |
| Root | Gemini 4 Neon High / XHigh | Stage 0 synthesis, preflight/compile, pair routing, adjudication, integration |
| Default Builder & Mandatory QA (`Neon → Sol`) | GPT-6.2 Sol High (or `Sol → Flash/Free QA` depth=1) | `3×–5×` faster implementation, UX/E2E, mandatory `Expectation-First` QA before merging Astra |
| Specialist Architect / Critic (`Neon → Astra`, auto `Astra → Luna` / `Astra → DeepSeek`) | GPT-6.2 Astra High (R1/arch/toolsmith/QA) / XHigh (proofs) / **Max (R2 multi-stage GO/STOP pre-flight)** | Architecture, math, strict invariants, deterministic toolsmithing, deep critique (`max` earns `2.18×` time specifically on R2 paid-compute / cross-stage GO/STOP gates; `high` is default `<0.5×` time). **Owner default (2026-12-01):** auto-evaluate spawning bounded leaf `GPT-6 Luna` (`high`/`xhigh`, `<= 2`) for volume Rust/scaffolding OR leaf `DeepSeek Flash` (`high`, `<= 4`) for pinned-oracle sweeps without asking the user; bind exact clauses from [Neon protocol](references/neon-astra-protocol.md). |
| Heavy Rust Engine (`Neon → Luna`) | GPT-6 Luna XHigh (`2.6×` faster than `max`, identical `fplint`-clean Rust) | Standalone Rust engines & high-volume implementation in isolated build arena |
| Controlled Deep Pilot (`Neon → Terra`) | **GPT-6.1 Terra Max ONLY** (`FC-31`) | Strict `max` effort + 6 receipted DoD checkpoints + explicit missing-field fallback |
| High-Concurrency Fast Fleet (`Neon/Astra/Sol → DeepSeek / Free QA`) | `big-pickle` / `hy4-flash-free` (`opencode/*` QA burst) → `deepseek-v4.1-flash` (`high`/`max`, `<= 8–10` adaptive slots `FC-21`), `muse-spark-1.3` (public-only `FC-28`) | Narrow `SCOPED-5` roles over bound deterministic tools (`broxy` + compiled oracles), 4-step zero-frontier QA loop, `TRACE-5`, `WATCHDOG-5` ([Flash Fleet Protocol](references/flash-fleet-protocol.md)) |

> **Domain Extension Packs:** Keep core `scalens` domain-clean. For quantitative trading, derivatives/options risk, or backtest campaigns, load sibling **`scalens-trading-research`** (`plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md`). Resolve all `providerInstanceId` values dynamically via `orchestrator_capabilities`.

## v3 Task Loop (Zero-Token Preflight → Compiled Brief → Auto-Inbox → Crystallize)

1. **On external project attach**, inventory local rules and use [Rust FP onboarding](references/rust-fp-onboarding.md) for Git-pinned fplint v0.3 and the Ironclad profile. Record evidence from `scalens-v2 gate mutate-check` and, when the project supplies it, `scalens-gate --mode full`.
2. **Preflight & Compile BEFORE EVERY dispatch (`< 50 ms`, 0 tokens):**
   - Run `scalens-v2 admit --coordinator <coord> --model <worker> --effort <eff> --role <role> --data-class <public|private> ...` — fail closed on `FC-14/17/21/25/28/30/31` or `depth > 1`.
   - Run `scalens-v2 brief compile --coordinator <coord> --model <worker> --release <rel> --effort <eff> --task-class <cls> --domain <dom> --state-dir "${SCALENS_CANONICAL_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2}" --base-brief <file> --kind <kind>` to bind `L1` deterministic tools (`broxy`, `fplint`, domain oracles), enforce the `<= 250` token `L2+L3` cap, and require empirical evidence. Use receiver-first briefs with only necessary identifiers, strict `fast-fleet` / `public-only` privacy for external endpoints, and neutral `FC-8` terms such as negative compilation, deserialization invariants, and mutation coverage.
3. **Run & Triage:** Optionally attach `WATCHDOG-5` (`advisory` during A/B `FC-19`) on long fast-fleet runs (`items >= 40` or `wall >= 20m`), then run Neon Paranoia Triage against frozen expectations and verify the real consumer.
4. **Checked close and cross-project reporting:**
   - For structured output, Root freezes a JSON task profile with `version: 1`, `project`, `task_class`, `coordinator`, `eligible_failure_classes` (including `FC-4`), `output_contract_path` (relative to the profile), and `output_contract_sha256` from `scalens-v2 gate qualify-output --contract FILE --sample FILE`. Bind it with `attempt start --profile FILE`, then run `attempt close-checked --profile FILE --output FILE --receipt FILE` with the state directory and attempt ID. The default `verified` outcome requires a passing bound receipt. Exit 1 records an `FC-4` quarantine and exit 2 reports an input or state error.
   - Read `scalens-v2 report coverage --state-dir DIR` for complete attribution, explicitly eligible attempts and incidents with unknown eligibility. Checked close already writes the ledger event.
   - For runs reported directly through the inbox, use:
   ```bash
   scalens-v2 inbox emit --state-dir "${SCALENS_CANONICAL_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2}" \
     --project <proj> --coordinator <coord_model> --model <worker_model> --effort <eff> --role <role> \
     --outcome <outcome> [--failure-class FC-X] [--summary "1-line sanitized root cause"] [--novel] --record-ledger
   ```
   - Clean routine runs append silently to `events.jsonl` (`should_notify: false`, zero spam).
   - When `inbox emit` returns `"should_notify": true` AND `"notify_thread"` is non-null (from host-local `coordinator.json`), immediately send **ONE compact 5-line `t3_thread_send`** (`mode: "queue"`) to `notify_thread` using `suggested_ping` (never include secrets or raw credentials).
5. **Crystallize & Retire (Scalens Coordinator):**
   Run `scalens-v2 inbox drain --state-dir "$STATE" --apply`, `scalens-v2 tool suggest --state-dir "$STATE" [--verdicts-dir DIR]`, `scalens-v2 rule audit --state-dir "$STATE" [--new-release MODEL:REL]`, and `scalens-v2 report synthesize --state-dir "$STATE"`:
   - `bind_existing` → bind installed tool (`broxy`, `fplint`, domain oracle) into `registry/tools.json` and delete redundant prose.
   - `toolsmith_proposal` → dispatch a 6-minute `Astra high` / `Luna xhigh` Toolsmith (positive + negative mutant test + SHA-256 pin) and delete prose once pinned.
   - `ROLLBACK_RULE` → disable regressing rule immediately; `CANARY_RETIREMENT_DUE` → run 3-probe Canary Holdout and retire `L3` crutch if `3/3` pass.

| Risk | Required ritual |
| --- | --- |
| R0 read-only | Inline reverse brief, expectation-first review |
| R1 ordinary reversible change | `admit` + `brief compile`, isolated change, Root-owned consumer check |
| R2 consequential or shared state | Freeze evidence and recovery, economic gate, verify failure path, `inbox emit` |

If a v3/v2 CLI command is unavailable, apply the corresponding manual preflight and disclose the gap; never claim a CLI receipt for a manual check.

## Host and bridge boundaries

- Use [T3 Code host reference](references/t3-code.md) for skill discovery and legacy transport; check live `orchestrator_capabilities` before dispatch.
- Use [legacy bridge reference](references/legacy-bridge-reference.md) and [route policy](references/route-policy.md) for legacy `scalens` CLI/MCP commands, leases, exact hash domains, receipts, and admission.
- Keep provider, credentials, billing, quota, data, and sandbox within authorized routes. Stop on access refusal or unknown external effects; after a timeout, inspect the original ID before retrying.
