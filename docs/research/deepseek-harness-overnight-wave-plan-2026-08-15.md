# DeepSeek Harness overnight wave plan

**Date:** 2026-08-15
**Status:** executable evidence plan; does not authorize Worker Orchestration runtime or H00

## What the user gets

By morning, the project should have a tested way to hand substantial work to a
DeepSeek Pro coordinator without a special prefix, let it choose a small
capability profile, and use Flash only for bounded subchecks that preserve the
same acceptance bar. The system records whether this saved complete cost,
learns from rejected work without turning one mistake into permanent folklore,
and stops when another wave would add no accepted value.

This is a plugin and evidence layer around the current Harness. It is not the
future Worker Orchestration runtime, and it does not change the current Delegate
Opus bridge.

## Fixed nightly contract

- Default: exact Pro/max coordinator in `standard`.
- Capacity is earned gradually, up to 1 coordinator + 6 Pro Workers + 5 Flash
  subworkers, depth at most two. Empty seats cost nothing and need not be filled.
- Every packet has frozen checks, a finite budget, one writable disposable
  cell, independent criticism and Sol adjudication.
- Ponytail is first for every actor. Matt skills are selected per task. RTK is
  limited to evidence-promoted command classes, currently noisy `cargo test`.
- No overlap, primary-checkout Worker writes, real credentials, commit, push,
  PR, merge or deploy.
- Stop on unknown identity/quota/sandbox, quality loss, unsafe machine load,
  growing review debt, two no-value waves or fourteen admitted waves.

## Ordered, replaceable work packets

“Full cost” below includes coordination, model work, cache behaviour, waiting,
tests, Critic and Sol time, rework, integration and future maintenance.

| Wave | Packet and product value | Dependency | Acceptance oracle | Parallelism | Risk / blast radius | Keep, promote or remove |
|---:|---|---|---|---|---|---|
| 1 | Pro→Flash identity proof: establishes whether Flash can safely help a Pro Worker at all | pinned Harness/cell | durable root/child/grandchild headers; depths 0/1/2; first-tool Ponytail; unchanged source | 1+1+1 only | disposable cell; no product runtime | promote topology only if exact Flash/max and depth block are proven; otherwise remove Flash row |
| 2 | Correct only accepted Wave 1 defects, so the profile layer is truthful | Wave 1 Sol verdict | plugin/profile validators and independent review | two independent read-only reviews if useful | plugin/config/docs only | keep smallest accepted diff; remove speculative profiles |
| 3 | Paired `standard` versus `code` task, so fewer round trips are measured rather than assumed | stable packet/oracle | same output digest class and Quality Contract; full-cost comparison | sequential paired arms to avoid load bias | disposable cells | promote `code` only on repeated full-cost win without quality loss |
| 4 | Matt `codebase-design` shadow test, so architecture guidance earns its context cost | stable design packet | frozen rubric plus counterexample and Sol verdict | two comparable arms | prose/design only | adapt only clauses that improve accepted findings or reduce rework |
| 5 | Matt `wayfinder` counterexample check only if real tracker-backed team work appears; otherwise skip, preserving the audited `no_change` | qualifying tracker-backed packet | documented qualifying trigger plus changed decision; no trigger means no dispatch | none by default | read-only | keep `no_change` unless the audit's explicit revisit condition becomes true |
| 6 | Matt `diagnosing-bugs` shadow test, so repeatable debugging errors become useful evidence | deterministic seeded defect | root cause, failing-before/passing-after oracle, escaped-defect check | paired arms | disposable copy | promote per defect family after repeat; never as universal ritual |
| 7 | Adapted Matt `code-review` test, so Standards and Spec defects are separated clearly | comparable review fixture | true/false findings and Sol verdict | independent critics | read-only | retain clauses with better precision/recall or lower Sol effort |
| 8 | Stable Context Capsule builder, so cheap Workers can execute without the author present | lessons from 1–7 | required fields, byte/digest provenance, finite budget, external gate | mechanical Flash candidate | packet files only | remove fields that never affect decisions; add only repeated omissions |
| 9 | Cache-prefix experiment, so repeated instructions become cheaper without hiding stale state | stable profiles/capsules | `cacheReadTokens`, wall time, output quality, invalidation proof | sequential A/B | disposable sessions | prefer stable profile headers; reject padding or stale-context tricks |
| 10 | Learning ledger and Candidate Lesson scorer, so errors become bounded improvements | comparable outcomes | no one-off promotion; falsifier/holdout/expiry/rollback enforced | Flash may normalize records | local evidence only | promote after repeat or security counter-probe; expire/remove redundant rules |
| 11 | Non-overlap and admission receipt, so hourly automation cannot multiply work accidentally | wave state format | concurrent-start counter-probe admits one and rejects one | two launch probes only | local scheduler state | keep only if deterministic; fail closed on corrupt/unknown state |
| 12 | End-to-end fake packet: route → work → critique → Sol verdict → rollback | prior mechanisms | frozen fake result and replayable receipts | earned small fan-out | disposable cell/plugin | no product promotion unless whole flow passes without manual archaeology |
| 13 | Cheap hostile Critic and Ponytail deletion pass, so the night removes weak machinery | Waves 1–12 | accepted findings, removed code/rules, unchanged safety contract | independent Pro critics if backlog permits | plugin/docs/tests | delete unused profiles, skills and rules; `no_change` is valid |
| 14 | Final overnight handoff, so the next owner sees evidence rather than claims | all admitted waves | exact commands/results, usage/cache/cost, open risks, executable next packet | no new implementation fan-out | docs/state only | stop after handoff; no automatic fifteenth wave |

Wave numbers are admission slots, not promises to spend. A blocked or duplicate
packet is skipped without manufacturing replacement work. The coordinator may
split or combine reversible packets when Sol records why and preserves their
oracles.

## Learning record

Each admitted wave records:

`run_id, epoch, task_family, quality_contract_digest, first_pass, final_gate,
critic_findings_and_sol_verdicts, rework, wall_time, usage, cache_read_tokens,
sol_and_integration_time, escaped_defect`.

The only promotion path is:

`error → cause → Candidate Lesson → falsifier → shadow/holdout → Sol verdict →
versioned change → next wave → keep/rollback/remove`.
