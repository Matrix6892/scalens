---
name: orchestrate-deepseek-harness
description: "Orch's canonical main orchestration skill: route project work through pinned DeepSeek Harness profiles, with Pro orchestration by default and bounded Flash subworkers only when a comparable full-cost test supports them."
---

# Orchestrate DeepSeek Harness

This is **Orch's canonical main orchestration skill**. GPT-5.6 Sol (ChatGPT) is
the sole orchestrator, planner, verifier, integrator and acceptance authority.
DeepSeek Pro coordinates substantial delegated work by default — no user prefix
is required; an explicit user request may override routing within safety
limits. Models and harnesses are adapters behind replaceable seams, not
hardcoded semantic roles. H00/Claude and the Delegate Opus legacy adapter are
not Worker routes: the optional exact-Opus bridge may provide bounded
planning/challenge, while H00 durable jobs remain blocked.

Use this skill when the user asks for DeepSeek, Harness, a Pro coordinator,
overnight waves, or worker orchestration. No prefix is required: Pro
orchestration is the default for substantial delegated work.

## Product contract

1. Start with the smallest useful team. One coordinator and one Worker is the
   default experiment, not six idle Workers.
2. Choose one proven route from the versioned Harness, mode, model and task
   manifests in `../../assets/capability-profiles.json`. An upstream mode name
   is only `declared_unproven` until the exact connector passes a probe.
3. Prepare a self-contained recipient-specific Brief through
   `../../scripts/delegation_cycle.py prepare`: it calls the selector, inserts
   at most three current Candidate Lessons and invokes
   `../../scripts/brief_compiler.py`. Stable cache prefix comes first, minimal
   Context Capsule next and task-specific data last. The PreparedDelegation
   binds exact route/manifest, staged `SKILL.md` bytes and, for execution, the
   accepted UnderstandingReceipt digest. Authority and stop conditions remain
   immutable Sol-owned inputs.
4. Every actor invokes Ponytail before substantive work. Load only task-relevant
   curated skills. RTK is allowed only for a command class with prior paired
   evidence; currently that is noisy `cargo test`, with raw output retained.
5. Workers never write the primary checkout and never receive real provider
   credentials. A narrow operating-system sandbox and external checks remain
   authoritative.
6. Material work requires deterministic checks, a cheap independent Critic and
   Sol adjudication. A model's self-review cannot accept its own work.
7. Before acceptance, build a per-actor `AttemptReceipt` from durable session
   logs and settle it with `delegation_cycle.py settle` plus a Sol-authored
   event. A Worker claim cannot prove its own skill invocation; a dropped child
   skill is a rejected attempt and may receive at most one fresh prepared
   rework. Exact replay is idempotent; a different result cannot reuse the same
   PreparedDelegation.
8. Record complete cost: first-pass result, rework, wall time, model usage,
   cache reads, waiting, Critic and Sol time, integration and escaped defects.

## Portable engineering posture

For work in this repository or any target project, plan from the user's useful
effect and intended use — the "so what" — not from an artifact shape. Order
each task:

1. **Useful outcome and intended use**: name the observable effect the
   requester needs; a requested artifact is only a proposed means until that
   effect or a Brief-frozen proxy is verified.
2. **Minimum-sufficient context**: give each actor exactly the contracts,
   invariants and facts it needs — no more.
3. **Explicit interface and error contract**: state inputs, outputs, invariants
   and error modes so unsupported or unknown states stay visible instead of
   silently succeeding with a wrong result.
4. **Discriminating oracle**: pick the cheapest test that can fail for the
   stated reason.
5. **Contained side effects**: hold effects at explicit seams with visible
   failure paths.
6. **Evidence-based simplification**: remove structure only when measured
   context, coupling or blast radius says so.

Architecture practices are diagnostics for this sequence, never defaults;
prefer one deep module over pass-through layers. Every technical directive
carries its observable reason, scope and verification or cites an existing
repository contract.

When a packet crosses a real component or project boundary, add only the
relevant `boundary_contracts`: stable `contract_id`, packet relation
`consumes | provides | changes`, exact source/evidence handle and a Sol-frozen
`oracle_index`. Omit the field for an internal change that crosses no boundary.
The UnderstandingReceipt must map every supplied boundary to that exact oracle.
A missing, contradictory or newly discovered boundary returns `needs_context`
before execution or a stop during execution; a Worker never guesses or invents
the contract. A `changes` relation needs a discriminating consumer-facing gate.
This is an optional Work Packet view, not a registry, service or second source
of contract truth.

## Harness mode routing

- Headless `native` is proven as `standard-equivalent` for planning, research
  and foreground Pro/Flash coordination.
- Headless `code` is proven as `PTC-equivalent`; use it for tool-heavy work only
  when full cost beats native under an unchanged oracle.
- Web `minimal` and `cordis/creation` exist in RC7 but are
  `declared_unproven` through this connector. Never silently substitute native
  or code for them. Creator remains shell-level and must never write a target
  project.

RC7 headless persistence is proven for fresh durable sessions, not for
continuing the same Worker across an understanding/adjudication boundary. Use
a separate execution attempt with the accepted UnderstandingReceipt digest
until a continuable connector is proven.

## Exact-route fallback

The versioned manifest contains one explicitly authorized Ox Alpha/max
fallback group with four independently pinned routes:

- OpenCode CLI `1.18.21` → OpenRouter `stealth/ox-alpha`;
- OpenCode CLI `1.18.21` → OpenCode Go `ox-alpha-free`;
- DSH `dsh-v0.1.0-rc.7` → OpenRouter `stealth/ox-alpha`;
- DSH `dsh-v0.1.0-rc.7` → OpenCode Go `ox-alpha-free`.

`ox-alpha-free` is a distinct exact provider/model route, not evidence that it
is byte-identical to OpenRouter Ox Alpha. Both DSH routes passed a live
max-reasoning text plus sequential `ponytail`/`orch-worker` tool-call canary and
a nono phantom-credential/endpoint audit on 2026-08-23. Both OpenCode routes
passed separate SQLite-attested text and sequential
`ponytail`/`orch-worker` tool-call canaries on the same date. OpenCode routes
still require an isolated cell: their connector has durable terminal recovery,
but does not claim DSH's credential-proxy containment.

After an attempt is settled, call `../../scripts/route_fallback.py` only with
the rejected AttemptReceipt and ledger-record digests. The policy is
provider-neutral and state-free: provider/model names remain manifest data. It
changes exactly one manifest axis per fresh attempt, preferring the configured
provider axis before the Harness axis, and never widens the packet's finite
attempt budget. Every returned `fallback` or `rebrief` requires a fresh
session, a new selector call and a newly compiled Brief; it does not launch the
route itself.

Route switching is allowed only for a typed zero-byte failure with
`effect_state=none_proven`, such as an unavailable route, authentication/quota
failure, transport no-delivery or zero delivery. Validator rejection, invalid
machine output and a missing required skill stay on the same route for the one
bounded rebrief. `incomplete_output` uses the strict-subset reslice rule below.
Any nonempty durable output, present/unknown effect, missing ledger evidence,
unproven route or exhausted budget stops. Two comparable zero-delivery results
open that exact route's circuit; re-entry needs fresh text and tool-call
canaries within the manifest window. The policy owns no second ledger,
scheduler, activation authority or automatic retry loop.

## Adaptive understanding

Use an `UnderstandingReceipt` before execution for a new task family, prior
understanding failure, interdisciplinary work, medical/business meaning or an
external effect. A precise verification, mechanical edit or proven repeat may
skip it when no material trigger applies. Validate the shape with
`brief_compiler.py validate-understanding --packet <work-packet>`.
`orch-brief-v2` requires the Worker to restate the observable effect and
intended use, map every deliverable to a frozen acceptance oracle, and cover or
Brief-justify the irrelevance of every oracle. When `boundary_contracts` are
present it also requires an exact boundary-to-frozen-oracle mapping. Pro judges
semantic alignment, and Sol returns `accept | rebrief | stop`; after one
rebrief, a second mismatch
stops the branch. Execution is a separate attempt bound to the accepted receipt
digest. Never show routine paraphrases to the user; a genuinely new product
decision still returns to the owner. Completion without fresh Sol-owned gate
evidence remains `unverified`.

For the pinned Harness, foreground subagent `output` is an array of typed
objects. Persist only `type === "text"` entries before judging settlement; do
not `join()` objects or retry because the result rendered as `[object Object]`.
This narrow rule is backed by the 2026-08-16 final-critique failure plus a
single-word shape counter-probe. Re-check and remove it when the pinned Harness
response contract changes.

## Learning rule

Learning is always on for material delegation; the user does not need to ask
for it. Its automatic authority is deliberately narrow:

1. After every Sol verdict, call `../../scripts/delegation_cycle.py settle`
   with its PreparedDelegation, AttemptReceipt and adjudicated event before
   compiling the next delegated Brief. Bind the event to explicit deployment,
   owner, project and policy namespaces; a filesystem location is not a
   semantic namespace. Then validate the ledger with
   `../../scripts/delegation_confidence.py`. Settlement is idempotent and never
   activates a lesson. Use direct `delegation_ledger.py record` only for an
   explicitly identified legacy/non-cycle observation, never to bypass
   PreparedDelegation validation.
2. Before every delegated Brief, call `delegation_cycle.py prepare` with the
   source packet, same four namespaces, current task family, exact
   `runtime_host_route_id`, frozen manifest, staged skills root and exact route
   facts. The wrapper calls `delegation_ledger.py select`, copies only returned
   `candidate_lessons`, and compiles the Brief. Empty selection is valid.
   Corrupt, drifted, cross-namespace, route-unbound or unverifiable state stops
   delegation instead of silently dropping learning.
3. Activation and deactivation remain explicit Sol-only decisions. Activation
   needs at least two digest-addressed, independently adjudicated attempt
   receipts sharing the provider-neutral route/Brief scope; one attempt,
   whitespace aliases, rebriefs of the same logical packet and legacy
   unnamespaced evidence never satisfy the threshold. The applicability scope
   may be narrower than a full confidence family so a repeated error can be
   learned across task families, but it always binds namespaces, provider,
   model, Harness, reasoning, agent mode, Brief version and
   understanding policy.
4. Delivery quality does not decide whether an attempt exists. An empty
   delivery, a missing required skill invocation, a deterministic-validator
   rejection or an unsupported machine shape is still an adjudicated attempt,
   including when it produces no usable artifact. Record it as rejected
   evidence before the next Brief; never exclude it from learning because the
   actor stopped before a handoff. Repeated failed or no-output attempts may
   support a future scoped Candidate Lesson under the same independent-evidence
   and Sol-activation threshold. They never silently become success, continue
   in the failed session or activate a lesson merely by being recorded.

For `orch-brief-v2`, the recorded event includes the compact `understanding`
block: initial Worker status, Sol verdict, rebrief count, fixed mismatch
categories, repair kind, receipt/packet digests, task role, logical parent and
runtime route. Use the confidence report to compare false alignment,
pre-execution oracle mismatches, added cost and repeated patterns by
model/Harness/task role. These are evidence for prospective Brief lessons, not
an automatic score or promotion mechanism. Never commit the ledger or lesson
registry. One anecdote never changes routing, policy or prompt text: with fewer
than two comparable records the recommendation is always `no_change`, and
every activation remains prospective, Sol-owned and versioned. Provider and
model identities are exact scope data, never source-code branches.

Turn a failure into a Candidate Lesson with a cause, falsifier, holdout,
version, expiry and rollback. Promote only after comparable repeated evidence
or immediately repair a security invariant with a counter-probe. Apply changes
to new sessions only. Keep, rollback or remove the change at its decision
boundary; never grow folklore from one anecdote.

When a deterministic host oracle is already assigned but unavailable inside a
cell, perform one capability confirmation and stop. Do not spend model reasoning
emulating `rustfmt`, compilation, lint or another exact tool. Report the gate as
unverified and let the external owner run it. Two 2026-08-16 Pro/max Rust cells
repeated the same toolchain denial; the later Critic spent substantial time on
false formatting claims while the host oracle immediately found both real fmt
drift and a missing trait import. Re-check this rule when the cell gains the
exact toolchain or the task has no external oracle.

## Incomplete output

Treat a native output-limit finish such as `finish=length` as an incomplete
post-launch result, never as quota evidence or a partial artifact. Before a
terminal-only Change Artifact call, reuse an existing candidate byte-for-byte
when its digest and current preimages can be checked. Otherwise freeze the
smallest independently applicable and verifiable delivery units before spend.
If the route's effective output ceiling is not pinned or adapter-attested, or a
comparable route cohort has already ended at its observed ceiling, send one
such unit per child rather than asking one model to reproduce the whole change.
File, hunk-group and contract boundaries are evidence boundaries, not byte-to-
token predictions; hidden reasoning cost is not inferable from patch size.
Two comparable no-effect observations justify only provisional slicing for the
same task/route cohort. They do not promote permanent routing or prove a
universal cap.

Keep reasoning and delivery choices separate. Expensive reasoning may still be
useful for planning or critique while delivery uses smaller packets or a proven
contained-write route. Lowering reasoning is not a recovery rule.

After an output-limit finish:

- preserve the raw session handle and a structured rejected receipt; apply,
  normalize and accept none of the partial output;
- never continue the same session or replay the same packet or prompt;
- only when durable evidence proves no unknown or external effect may Sol issue
  a fresh child packet with a fresh session and source binding, an unchanged
  root intent and GateBundle, a strict-subset output surface and a decremented
  finite descendant/rework budget;
- allow one reslice generation. A repeated output limit, an indivisible unit or
  exhausted budget switches to a proven contained-write route or stops for Sol;
  it never starts recursive retries.

This policy is provider/model neutral: provider names and observed token counts
remain evidence, not branches. Revalidate the proactive slicing trigger when
the model, provider, Harness release, reasoning mode or skills change. Do not
add an output estimator until comparable holdouts show it predicts acceptance
better than semantic unit boundaries.

Manual Rust ownership/borrow reasoning in a toolchain-less cell is likewise a
hypothesis, never PASS evidence. Two 2026-08-16 candidate waves crossed an
invalid borrow that the host compiler rejected. Keep design review useful, but
reserve compilation acceptance for the assigned host gate; remove this note if
comparable cells gain the pinned Rust toolchain or repeated holdouts stop
showing the failure class.

## Overnight limits

No overnight automation is enabled: the hourly heartbeat automation
`deepseek-overnight-orchestration` is currently PAUSED. Never claim otherwise.

Do not overlap waves. Ramp gradually toward ceilings of one Pro coordinator,
six Pro Workers and five Flash subworkers at depth two. Stop on unknown model,
quota, credential or sandbox state; quality regression; unsafe machine load;
growing Sol review backlog; two no-value waves; or fourteen admitted waves.
