---
name: scalens
description: "Orchestrate T3 work from Gemini Neon Root to Astra/Sol/Luna and fast fleets (DeepSeek Flash, MiMo, Muse, stealth workers) with QA, TRACE-5 trace audits, and WATCHDOG-5 mid-flight drift correction. Trigger immediately on «$scalens Амбициозно» / «scalens амбициозно» (case-insensitive: Stage 0 domain-first goal synthesis, principal-specialist elevation, ceiling probe, empirical Wave 1 with mandatory subagent empirical-proof directive, dry-run onboard), Rust-first FP onboarding with engineering-discipline and fplint-kit, Neon paranoia triage, and cross-project failure-class learning."
---

# Scalens

Root owns intent, scope, dispatch, integration, and final acceptance. A Worker
gets one bounded outcome and returns evidence. [IA-0006](../../../../docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md)
sets the v2 policy. Check actual host capabilities and project authority first.

## Fast trigger: «$scalens Амбициозно» / «scalens амбициозно»

When the user says **`$scalens Амбициозно`** or **`scalens амбициозно`**
(case-insensitive, even with no extra prompt) or a project sets `ambition: high`,
load [Ambition × Empiricism Engine](references/ambition-engine.md) and
immediately execute this read-only Stage 0 sequence before asking questions:

1. Run `scalens-v2 ambition scan --project .` (plus `fplint --map` for Rust)
   and inspect the real codebase, manifests, hot paths, tests, benchmarks, and
   consumer entrypoints.
2. Synthesize **5–8 project-native & principal-specialist goals** above the
   user's current domain vocabulary (the six generic operators are only a
   starter floor, never a closed list).
3. Rank goals by real consumer impact and ceiling (**Oracle-Substitution
   Ceiling Probe**), explaining the concrete mechanism and expected delta.
4. Propose **Wave 1** with a frozen baseline (`input_sha256`), strict
   falsifiable empirical acceptance criteria, budget, kill/revert trigger, and
   the mandatory **Be Empirical & Prove Empirically** subagent directive from
   [Neon protocol](references/neon-astra-protocol.md) (checked via
   `scalens-v2 brief lint --kind ambition-wave` + `packet check`).
5. If the project fits [engineering-discipline](https://github.com/Matrix6892/engineering-discipline)
   + [fplint-kit](https://github.com/Matrix6892/fplint-kit), also show a
   read-only dry-run of `scalens-v2 onboard` (apply nothing without approval).

| T3 role | Model and effort | Job |
| --- | --- | --- |
| Root | Gemini 4 Neon High / XHigh | Stage 0 goal synthesis, pre-override stale `AGENTS.md`, adjudicate, integrate |
| Default Worker & Mandatory QA | GPT-6.2 Sol High (or GPT-6 Luna XHigh for heavy standalone Rust engines) | 3×–5× faster implementation, applied breakthroughs, UX/E2E, and mandatory `Expectation-First` QA before merging Astra (`Luna xhigh` is `2.6×` faster than `max` at identical `fplint`-clean Rust) |
| Specialist Critic / Lead Architect | GPT-6.2 Astra High / XHigh (auto-pairs with child GPT-6 Luna `high`/`xhigh`) | Architecture, math, strict invariants, synthesis, fast lab/verification toolsmith (`high`), hard formal proofs, and deep oracle/security critique (requires split build/bench locks & explicit delete-list). **Owner default (2026-12-01):** whenever an Astra fleet is requested — even without naming Luna — Root & Astra auto-evaluate spawning bounded child `GPT-6 Luna` (`high`/`xhigh`) for routine/volume Rust implementation, harvesters, sweeps & scaffolding without asking the user; include the explicit `delegate_task` clause from [Neon protocol](references/neon-astra-protocol.md). |
| High-Concurrency Fast Fleet | `big-pickle` / `hy4-flash-free` (`opencode/*` burst) → DeepSeek 4.1 Flash (`high` / `max`), `muse-spark-1.3` (public-only `FC-28`) | Bounded empirical probes, narrow roles, 4-step cheap QA loops, `TRACE-5` post-mortem audits, and `WATCHDOG-5` mid-flight drift watch under [Flash Fleet Protocol](references/flash-fleet-protocol.md) (`SCOPED-5`, `CLAIM-3`, `DECIDE-4`) |
| Exploration or triage | Neon subagent at cheapest admitted effort | Read-only exploration and ranking when authorized |

> **Domain Extension Packs:** Keep core `scalens` domain-clean. For quantitative trading, derivatives/options risk, or backtest campaigns, load the sibling **`scalens-trading-research`** skill (`plugins/scalens-trading-research/skills/scalens-trading-research/SKILL.md`). For `GPT-6.1 Terra` pilots, ALWAYS use `max` + `5–7` explicit DoD criteria (`FC-31`).

Reserve XHigh for consequential math, recovery, or security decisions. Neon
supplies Google-versus-OpenAI oversight. Sol ↔ Astra is same-lab adversarial
QA. Root verifies the exact result through a deterministic oracle. Route IDs
and exact model IDs come from the registry or the host's admitted capabilities.

## Task loop

1. **On external project attach**, inventory local rules and offer
   [engineering-discipline](https://github.com/Matrix6892/engineering-discipline)
   and Git-pinned fplint-kit via the [Rust FP onboarding](references/rust-fp-onboarding.md)
   flow. Use `scalens-v2 onboard` where available and apply only the authorized delta.
2. **When the user says «$scalens Амбициозно» / «scalens амбициозно» / «амбициозно» or sets `ambition: high`**,
   run the Fast Trigger above, then drive compounding waves
   (`Baseline → R1 10× → R2 100× → R3 1000×`) via [Ambition × Empiricism Engine](references/ambition-engine.md)
   under the strict Empiricism Lock. Otherwise use the same empirical method at
   the smallest useful scale.
3. **Before dispatching Astra, Sol, Luna, or any fast-fleet worker (DeepSeek Flash, MiMo, Muse, stealth)**, apply the [Neon protocol](references/neon-astra-protocol.md) (and [Flash Fleet Protocol](references/flash-fleet-protocol.md) for fast/cheap models, including `FC-28` privacy check for training-enabled endpoints),
   embed the mandatory **Be Empirical & Prove Empirically** subagent block,
   use neutral formal-verification phrasing (never adversarial/bypass/sabotage/exploit metaphors that trip Astra's `FC-8` cyber filter), and
   run `scalens-v2 brief lint` on the frozen brief where available. Bind the
   consumer outcome, versions, write paths, resource budget, two-sided quality
   corridor, and acceptance checks. Give each mutable resource one writer.
4. **During long runs & after every result**, optionally attach `WATCHDOG-5` (`advisory` by default, never mutating A/B arms `FC-19`) on drifting fast workers (`items >= 40` or `wall >= 20m`), then run Neon Paranoia Triage against the frozen
   expectations. Exercise the real consumer on the pinned result. Record
   `accept`, `bounded rework`, or `cannot verify` with expected and observed facts.
5. **After triage**, close the attempt and collect telemetry via
   `scalens-v2 attempt finish`, `scalens-v2 memory compress`, and
   `scalens-v2 report synthesize` where available. Keep sanitized cross-project
   evidence (timings, outcomes, failure classes `FC-1..FC-31`) so every wave
   automatically updates the empirical routing playbook.

| Risk | Required ritual |
| --- | --- |
| R0 read-only | Inline reverse brief, expectation-first review |
| R1 ordinary reversible change | Inline reverse brief, isolated change, Root-owned consumer check |
| R2 consequential or shared state | Freeze evidence and recovery, apply the protocol's economic gate, verify the failure path |

If a v2 command is unavailable, apply the corresponding review or read-only
preflight and record the gap. Report it before dispatch when a required gate
cannot run. Never claim a CLI receipt for a manual review.

## Host and bridge boundaries

- Use the [T3 Code host reference](references/t3-code.md) for skill discovery
  and the legacy transport. Check live provider capabilities before dispatch.
- Use the [legacy bridge reference](references/legacy-bridge-reference.md)
  and [route policy](references/route-policy.md) for existing Rust CLI/MCP
  commands, leases, exact hash domains and IDs, receipts, and admission.
  The existing `scalens brief lint` is scoped to the legacy contract.
- Keep provider, credentials, billing, quota, data and sandbox within the
  authorized route. Resolve unknown authority before acting. A model or registry
  entry alone grants no execution or write admission.
- Stop the affected path on access refusal or unknown external effects. After
  a timeout, inspect the original ID before retrying. Keep unrelated safe
  work moving and disclose missing evidence.
