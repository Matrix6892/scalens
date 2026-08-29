---
name: orchestrate-deepseek-harness
description: "Route material delegated work through Orch's pinned Worker policy: Luna/max first, Flash/max second, and Muse/xhigh only for explicitly public input; preserve every attempt for Sol-owned learning."
---

# Orchestrate Workers with Orch

GPT-5.6 Sol is the only root orchestrator, integrator, policy owner and final
acceptance authority. A delegated actor may coordinate only inside its frozen
packet and never becomes a second final authority.

Use this skill for substantial delegated work, Worker routing, learning from an
attempt, or recovery after a Worker failure. Models and harnesses are adapters;
the versioned manifest, not model folklore, owns their current role.

## Main loop

1. **Freeze the useful result.** Write one host-neutral packet with the intended
   use, deliverables, non-goals, constraints, acceptance oracles, bounded
   context, authority and stop conditions. Add `boundary_contracts` only for a
   real component or project boundary. This step is complete when every
   deliverable has a check and no unresolved product decision is hidden in the
   packet.
2. **Choose a proven route.** Read
   `../../assets/capability-profiles.json`; its `workerRoutePolicy` is the
   source of truth. Use Luna/max first, Flash/max second, and Muse/xhigh only
   when the packet explicitly declares `data_classification: public`. A route
   with unknown identity, billing, quota, sandbox or qualification state is
   unavailable. This step is complete when exact provider, model, reasoning,
   harness release, agent mode and runtime route are frozen.
3. **Prepare the delegation.** Call
   `../../../../apps/session-command-center-preview/target/release/orch learning prepare`
   with the source packet, four semantic namespaces, exact runtime route,
   frozen manifest and staged skills root. The command calls the selector,
   copies every applicable active Candidate Lesson and compiles the Brief. If
   more than three apply, it emits `PreparationBlocked`, returns exit code 3
   and creates neither Brief nor AttemptReceipt. This step is complete when a
   `PreparedDelegation` digest validates against the exact packet, route,
   selection receipt and staged `SKILL.md` bytes, or the typed block is handed
   back to Sol for narrowing, merging a guard or splitting the packet.
4. **Check understanding when risk requires it.** A new task family, prior
   misunderstanding, interdisciplinary work, medical or business meaning,
   external effect, or supplied boundary needs an `UnderstandingReceipt`.
   Execution uses a fresh attempt bound to the accepted receipt digest. A
   mechanical proven repeat may skip this gate. This step is complete only
   when every deliverable, boundary and oracle has an exact mapping.
5. **Execute in containment.** The actor invokes Ponytail first and Orch Worker
   second, then only task-relevant skills. It works on the packet's writable
   surface, never the primary checkout, and receives no real provider, Git,
   policy, remote or deploy authority. This step is complete when the bounded
   artifact and durable session evidence exist or a typed stop is recorded.
6. **Verify outside the Worker.** Run the frozen deterministic gates, obtain a
   cheap independent Critic for material work and adjudicate every finding.
   Worker self-review is supporting evidence, never acceptance. This step is
   complete only with fresh Sol-owned gate evidence and a Sol verdict.
7. **Settle every considered attempt.** Build the `AttemptReceipt` from durable
   logs and call `orch learning settle` with the matching prepared
   delegation and Sol-authored event. Empty output, invalid machine data,
   missing required skills and validator rejection are rejected attempts, not
   missing history. This step is complete when the idempotent ledger receipt
   exists.
8. **Accept or replan.** Apply only Sol-accepted work. Record full execution,
   rework, Critic, Sol, integration and escaped-defect cost. A stopped packet
   returns to Sol for decomposition, a different proven route, added evidence
   or a product question; it does not cancel the user's root task by itself.

## Current route policy

| Order | Exact route | Intended use | Boundary |
| --- | --- | --- | --- |
| Primary | Codex CLI `0.148.0` → `gpt-5.6-luna` → `max` | Read-only analysis, review and change artifacts for Sol | No checkout writes |
| Secondary | DSH `dsh-v0.1.0-rc.7` → `deepseek-v4-flash` → `max` | One flat bounded Worker packet | No nested delegation; no primary checkout |
| Tertiary | OpenCode CLI `1.18.23` → Zen `muse-spark-1.2-contributor-free` → `xhigh` | Cheap public, non-sensitive read-only work | Prompts and completions may train future Meta models |

Muse exposes `xhigh`, not `max`; `xhigh` is its largest attested variant.
DeepSeek Pro routes remain available for a specifically justified coordinator
experiment, but they are not the default Worker policy. Ox Alpha routes retain
historical evidence and have `selectionEnabled: false`; do not dispatch them.

When choosing, qualifying or repairing a route, read
[`references/route-policy.md`](references/route-policy.md).

## Brief writing for agents

Treat a Brief as a recipe, not an encyclopedia.

- Put universal ordered actions in the Brief and rare branches behind an exact
  context pointer.
- End every action with an observable completion criterion.
- Co-locate a rule with its definition and failure case.
- Use one stable leading term for one behavior across prompts, receipts and
  code.
- State the desired action positively; retain prohibitions only for hard safety
  boundaries.
- Bind facts to source handles instead of copying discoverable environment
  details into several documents.
- Remove stale or duplicate prose when the manifest, schema or executable
  check is already the source of truth.

These rules adapt the useful parts of `writing-for-agents`; that external skill
is guidance, not a runtime dependency and need not be installed in a Worker.

## Engineering posture

Order technical work by useful outcome, minimum sufficient context, explicit
input/output/error contract, cheapest discriminating oracle, contained effects
and evidence-based simplification. Prefer one deep module over pass-through
layers. An architecture pattern earns its place only when a present consumer,
measured context reduction or safety boundary justifies it.

For a supplied boundary, the actor maps its stable contract ID and evidence to
the exact Sol-frozen oracle. A missing or contradictory boundary returns
`needs_context` or stops execution. The actor never invents the contract.

RTK is allowed only for a command class with paired evidence; currently that is
noisy `cargo test`, with raw output retained. If an exact host oracle is absent
inside a cell, confirm the capability once and return `unverified`; model
reasoning does not substitute for compilation, formatting or lint.

## Learning and recovery

Current registry status `active` means only “eligible for a bounded Candidate
Lesson trial.” It does not mean validated, mandatory, routing-changing or H1
Active Policy. Activation and deactivation are explicit Sol-only operations;
`prepare` and `settle` expose neither.

The current selector never silently drops an applicable active lesson. It
selects all when zero to three apply. Four or more produce
`lesson_capacity_conflict` before dispatch because a known applicable failure
must be covered by its lesson, a machine guard, or a stopped packet.

`orch learning evaluate-lessons` reads the exact scoped registry and ledger without changing
either. It reports source-error evidence, independent attributed attempts,
outcomes with and without each lesson, counterevidence, staleness and whether a
deterministic guard may replace prose. Its `keep | narrow | retire |
guard_candidate` output is advice to Sol, never activation or expiry extension.

Future dynamic `N` applies only to optional experimental improvements. A
validated ordinary rule and a deterministic safety/correctness guard do not
compete for that budget and cannot be omitted to save context. If mandatory
coverage does not fit or conflicts, selection stops the packet and asks Sol to
merge rules, narrow their scope or split the work.

One fresh rebrief is allowed for the same packet. A second mismatch stops only
that packet because repeated prompt repair is evidence that the packet, route
or missing decision must change. Sol may then issue a new smaller packet, use a
different proven route, add a named source or ask the owner; every failed
attempt remains settled first.

When a lesson may be promoted, has expired, conflicts with another lesson, or
an attempt needs rebrief/fallback/reslicing, read
[`references/learning-and-recovery.md`](references/learning-and-recovery.md).

## Product boundary

This is current single-user host/skill authority. It is not H1 durable jobs,
Rust scheduler authority, full Session Manager lifecycle, Git Autopilot,
remote PR/merge, deploy or GEPA promotion. No overnight automation is enabled.

Do not overlap waves. Start with one Worker and add concurrency only when full
cost and Sol review capacity support it. Stop on unknown authority or effects,
quality regression, unsafe machine load, growing review backlog, two no-value
waves or fourteen admitted waves.
