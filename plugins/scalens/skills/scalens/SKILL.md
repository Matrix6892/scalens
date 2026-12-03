---
name: scalens
description: "Scalens v3 Failure-to-Tool Compiler & Multi-Model Orchestrator. Orchestrates T3 work across Neon, Sol, Astra, Luna, Terra, and fast fleets (DeepSeek Flash, free QA, WATCHDOG-5, TRACE-5) using zero-token preflight (admit), <=250-token version/pair-scoped brief compilation (brief compile), Struggle-to-Tool crystallization (tool suggest -> broxy/fplint/Toolsmith), Canary rule retirement (rule audit), Pair Playbooks (Neon->Sol/Astra/Luna/Terra/DeepSeek, Astra->Luna/DeepSeek, Sol->Flash/Free QA), and automatic cross-project inbox reporting. Trigger immediately on «$scalens Амбициозно» / «scalens амбициозно»."
---

# Scalens v3 (Failure-to-Tool Compiler)

Root owns intent, scope, dispatch, integration, and final acceptance. A Worker gets one bounded outcome and returns evidence. [IA-0006](../../../../docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md) sets the policy. **Core v3 principle:** recurring deterministic worker mistakes migrate out of prose prompts into **pinned deterministic tools** (`broxy`, `fplint`, compiled domain oracles) while residual prose rules stay version/pair-scoped (`<= 250` tokens `L2+L3`) and auto-retire via Canary Holdout on model upgrades.

## Fast trigger: «$scalens Амбициозно» / «scalens амбициозно»

When the user says **`$scalens Амбициозно`** or **`scalens амбициозно`** (case-insensitive, even with no extra prompt), or a project sets `ambition: high`, load [Ambition × Empiricism Engine](references/ambition-engine.md) and begin Stage 0 before asking questions.

Tab-completable aliases are [scalens_amb](../scalens_amb/SKILL.md), [scalens_ambitious](../scalens_ambitious/SKILL.md), and [scalens-ambitious](../scalens-ambitious/SKILL.md). The native hook reads the leading user command and recognizes common English and Russian variants, typing errors, and keyboard layout swaps.

1. On an enabled native Antigravity plugin with the matching CLI on `PATH`, `PreInvocation` runs `scalens-v3 hook pre-invocation` and injects the frozen Stage 0 baseline and the Stage 0 receipt line (echo it verbatim at the top of your reply without running a second kickoff). On hosts without hooks, run `scalens-v3 kickoff --project . --open-attempt` once from the project root. Carry the receipt into Stage 0. If bootstrap fails, stop before dispatch.
2. Inspect consumer entrypoints, hot paths, tests and benchmarks (plus `fplint --map` for Rust). Apply the Anti-RL-Incrementalism Law and map every core domain from `AT_CEILING` through `EXTREME_HEADROOM` using the Ceiling Map and Oracle-Substitution Ceiling Probe.
3. Synthesize **5–8 project-native specialist goals** where evidence supports them and order dependent waves by **Profit x Unlock-Multiplier**. Preserve existing scope and authority.
4. Propose **Wave 1** with frozen `input_sha256`, independent oracle, identical-workload replay, fresh holdout, full cost, and automatic kill/revert on floor regression. Bind **Be Empirical & Prove Empirically** from [Neon protocol](references/neon-astra-protocol.md) via `scalens-v2 admit`, `brief compile --kind ambition-wave`, and `packet check`.
5. For Rust, preview `scalens-v2 onboard --project . --profile ironclad` and review the checklist. Apply only authorized changes. The native `PreToolUse` hook gates matched delegation, and Root retains final acceptance.

## Roles & Pair Routing (Full Matrix: [Pair Playbooks](references/pair-playbooks.md))

[Pair Playbooks](references/pair-playbooks.md) owns the pair matrix. Use Astra `xhigh` for strategic, architecture, and statistics sweeps (about 402 s in the 2026-12-02 blind A/B). Reserve `max` (about 1,237 s) for R2 cross-crate financial invariants and paid-compute GO/STOP. DeepSeek Flash runs at up to 10 admitted slots off-peak (04:00–06:00 and 10:00–01:00 UTC weekdays, plus weekends). Use GPT-6 Luna during weekday peaks (01:00–04:00 and 06:00–10:00 UTC).

For quantitative trading, options, derivatives risk, or backtests, load [Scalens Trading Research](../../../scalens-trading-research/skills/scalens-trading-research/SKILL.md).
Resolve provider instance IDs via live `orchestrator_capabilities`. Keep reusable plugin files free of personal names, absolute host or home paths, and concrete provider instance IDs.

## v3 Task Loop (Zero-Token Preflight → Compiled Brief → Auto-Inbox → Crystallize)

1. **Onboard and preflight.** Apply local rules and use [Rust FP onboarding](references/rust-fp-onboarding.md) for Git-pinned `fplint` and Ironclad. Before dispatch, `scalens-v2 admit` checks the route and `scalens-v2 brief compile` binds tools, empirical checks, receiver-first privacy, neutral FC-8 phrasing, and the 250-token L2+L3 cap. Stop on failed admission. Use `scalens-v2 <command> --help` for command-specific flags.
2. **Open and close structured work in two calls.** Pick a portable [peer verdict](../../assets/v3-registry-template/peer-verdict.recipe.json) or [verification gate](../../assets/v3-registry-template/verification-gate.recipe.json) recipe. Start before dispatch, then run the consumer oracle on the returned output, retain its receipt, and close using the bound attempt ID.
   ```bash
   scalens-v2 attempt start --recipe FILE --packet FILE
   scalens-v2 attempt close-checked --attempt-id ID --output FILE --receipt FILE [--fplint-scopes FILE] [--emit-inbox]
   ```
   Omit `--state-dir` to use `SCALENS_CANONICAL_STATE_DIR`, then `${XDG_STATE_HOME:-$HOME/.local/state}/scalens-v2`. Close writes the ledger event and can emit an inbox incident in the same call. Provide the module, changed-file, and full-crate lint results via `--fplint-scopes` when measured. Exit 0 qualifies output, exit 1 records FC-4 quarantine, and exit 2 signals an input or state error. A manual check carries its own evidence and cannot supply a CLI receipt.
3. **Inspect and report.** Use expectation-first triage and verify the actual consumer. On long fast-fleet runs (40 items or 20 minutes), consider WATCHDOG-5 in advisory mode during A/B. Use `report coverage` for attribution and explicit eligibility. When reporting directly, include coordinator and use `scalens-v2 inbox emit --ts now --protocol-version v3 --record-ledger` with the command's project, model, role, effort, and outcome flags. For reviews include both `--verified-bugs` and `--paranoia-cut`. Quiet clean runs stay in the ledger. When an emit requests notification and returns `notify_thread`, queue one compact message using its sanitized `suggested_ping`.
4. **Crystallize and retire.** Use `inbox drain`, `tool suggest`, `rule audit`, and `report synthesize`. Bind installed tools or commission a Toolsmith with positive and mutant checks plus a SHA-256 pin. Roll back regressing rules and retire a canary rule after all three holdout probes pass.

| Risk | Required ritual |
| --- | --- |
| R0 read-only | Inline reverse brief and expectation-first review |
| R1 ordinary reversible change | Admission, compiled brief, isolated change, and Root-owned consumer check |
| R2 consequential or shared state | Freeze evidence and recovery, check economics and the failure path, and report to the inbox |

## Host and bridge boundaries

- Use [T3 Code host reference](references/t3-code.md) for skill discovery and legacy transport; check live `orchestrator_capabilities` before dispatch.
- Use [legacy bridge reference](references/legacy-bridge-reference.md) and [route policy](references/route-policy.md) for legacy `scalens` CLI/MCP commands, leases, exact hash domains, receipts, and admission.
- Keep provider, credentials, billing, quota, data, and sandbox within authorized routes. Stop on access refusal or unknown external effects; after a timeout, inspect the original ID before retrying.
