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
3. Compile a self-contained recipient-specific Brief with
   `../../scripts/brief_compiler.py`: stable cache prefix first, minimal Context
   Capsule next, at most three current Candidate Lessons, and task-specific
   data last. Authority and stop conditions are immutable Sol-owned inputs.
4. Every actor invokes Ponytail before substantive work. Load only task-relevant
   curated skills. RTK is allowed only for a command class with prior paired
   evidence; currently that is noisy `cargo test`, with raw output retained.
5. Workers never write the primary checkout and never receive real provider
   credentials. A narrow operating-system sandbox and external checks remain
   authoritative.
6. Material work requires deterministic checks, a cheap independent Critic and
   Sol adjudication. A model's self-review cannot accept its own work.
7. Before acceptance, build a per-actor `AttemptReceipt` from durable session
   logs and validate it with `brief_compiler.py validate-attempt`. A Worker
   claim cannot prove its own skill invocation; a dropped child skill blocks
   acceptance until one bounded rework passes.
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

After Sol adjudicates a material delegation, record its outcome in Orch's local
runtime-state JSONL ledger and validate it with
`scripts/delegation_confidence.py`; `scripts/test_delegation_confidence.py`
provides the deterministic host self-check. For `orch-brief-v2`, include the
compact `understanding` block: initial Worker status, Sol verdict, rebrief
count, fixed mismatch categories, repair kind, receipt/packet digests, task
role, logical parent and runtime route. Use the report to compare false
alignment, pre-execution oracle mismatches, added cost and repeated patterns by
model/harness/task role. These are evidence for prospective Brief lessons, not
an automatic score or promotion mechanism. Never commit the ledger. One
anecdote never changes routing: with fewer than two
comparable records the recommendation is always `no_change`, and every
recommendation is prospective, Sol-owned and versioned — the mechanism never
mutates policy, routes or prompts itself.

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
