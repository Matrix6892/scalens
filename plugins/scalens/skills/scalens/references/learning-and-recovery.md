# Learning and recovery

Read this reference when promoting, expiring or selecting a lesson, or when a
Worker attempt needs repair.

## Current H0 contract

Every Root-adjudicated material attempt is settled before the next Brief.
Selection is limited to the same deployment, owner, project and policy
namespaces plus the exact provider, model, harness release, reasoning, agent
mode, Brief version and understanding policy.

Current activation needs at least two distinct logical packets and final
receipts with matching scope. A lesson also carries a cause, falsifier,
holdout, version, expiry and rollback. Recording an attempt never activates a
lesson. Expired, inactive, cross-namespace or scope-mismatched lessons are not
selected.

Selection first computes every applicable active lesson, then classifies how
each one is honoured. Machine-checked coverage costs no prompt bytes; every
other applicable lesson must travel as instruction text and is counted against
both the lesson limit and a finite byte budget.

| Coverage kind | What the ledger must show | Prompt cost |
| --- | --- | --- |
| `test` | The named record has `gate_covered`, a `gate_name` equal to the declared oracle, the lesson's exact scope, and the current input snapshot and epoch | none |
| `enforced_environment` | The named record carries a `security_lesson` counter-probe equal to the declared oracle, in the same scope, input snapshot and epoch | none |
| `understood_instruction` | A record in scope and on the current input whose accepted UnderstandingReceipt digest matches the declared oracle, with `sol_verdict: accept` and `initial_status: aligned` | full text |

A `coverage` entry binds `kind`, `lesson_version`, the scope digest, the input
snapshot digest, the source epoch, the enforcing `oracle` and the evidence
digest. Copying it to another lesson, another version or another scope is
rejected at activation and on every registry read.

Coverage is always judged against the input being prepared now, never against
history alone. The selection request carries `context_digest`, the relevant
source/context digest of the packet, and `prepare` checks it against the packet
itself, so a request cannot point old evidence at a Brief it was never proven
on. Each coverage entry records the check that produced its verdict:

| `reason` | Meaning |
| --- | --- |
| `verified` | Bound to this input and epoch, and the named oracle is in the ledger record |
| `not_declared` | The lesson declares no coverage |
| `unbound_input` | The request names no current input, so nothing can be compared |
| `stale_input` | The claim was proven on another source snapshot or epoch |
| `evidence_missing` | The named record is absent, out of scope or on another input |
| `oracle_mismatch` | The record exists but does not carry the named gate, probe or accepted receipt |

Anything other than `verified` degrades to instruction coverage, which is
injected or blocks on the budget. A sentence is never proof, and a passing gate
from a previous packet or source epoch never covers a new one.

A schema-v3 `LessonSelectionReceipt` lists every applicable lesson in
`coverage`, so nothing is dropped without a recorded reason. `status: ready`
selects exactly the instruction lessons and records `context_budget` with the
real byte cost of the injected text. Otherwise the receipt is
`status: blocked` with `lesson_capacity_conflict` (more than three instruction
lessons) or `lesson_context_budget_conflict` (the text exceeds
`LESSON_CONTEXT_BUDGET_BYTES`). `prepare` then emits `PreparationBlocked`,
creates no Brief or AttemptReceipt, and exits with code 3. The block is
pre-dispatch evidence, not a rejected Worker attempt. Schema-v1 and v2 receipts
inside already-persisted `PreparedDelegation` objects stay valid.

`settle` derives the applied lesson IDs and versions from the validated
`PreparedDelegation`; a Worker or direct ledger writer cannot claim them. The
derived set is the injected instruction text, because a machine-covered lesson
is enforced by its gate or environment rather than by the prompt. Historical
events without this attribution remain readable, but do not count as evidence
for or against a particular lesson's benefit.

H0 has only `active` and `inactive`. Here `active` means a Root-approved trial,
not a mandatory rule. The stronger lifecycle below belongs to future S08/H1
and must not be inferred as implemented runtime behavior.

## Preparation controls

Preparation controls are separate from lessons. A lesson is scoped, project
specific and selected from the registry; a control is a Root-approved
engineering instruction compiled into the Brief by role, versioned and hashed as
`prep-controls-v2`. Historical bound v1 envelopes remain readable.

The selection request's `task_role` decides the set mechanically through
`brief::preparation_control_scope`:

| `task_role` | Scope recorded | Controls bound |
| --- | --- | --- |
| `implementation` | `implementation` | `boundary-contract`, `independent-oracle`, `failure-paths`, `protected-oracle` |
| any other declared role | `non_implementation` | explicit empty list |
| absent | `unclassified_task_role` | explicit empty list |

The observable consequence is in the envelope, not in the model. The compiled
Brief carries a `preparation_controls` marker with the set version, scope,
digest and bound IDs, and `brief::assert_preparation_controls` refuses a
`PreparedDelegation` whose controls do not reproduce that marker, so the phase
call fails instead of running with the wrong set. An unclassified role is
recorded under its own name rather than being silently treated as an
implementation that received controls.

What each control asks for: bind the actual writer and reader of every value you
change; add one discriminating check that fails on a plausible wrong
implementation using inputs it did not choose; enumerate the exits before and
after an external call so an unknown cost is reported as unknown rather than
zero; and treat a Root-owned gate path named in a diagnostic as a Context
Request, never as a source grant.

These are instructions Root accepted from observed failures. They are not
comparable empirical claims about any model, they do not guarantee correctness,
and they replace no oracle. No project lesson is ever promoted into this set.

## Proposed lifecycle

Use five durable states and one computed flag:

| State | Meaning | Entry evidence | Exit |
| --- | --- | --- | --- |
| `candidate` | A causal hypothesis worth testing | Repeated comparable evidence or one safety counterexample | Reject or open a bounded trial |
| `trial` | Injected into a declared experiment cohort | Root decision, scope, holdout, expiry and rollback | Promote, narrow or retire |
| `default` | Normally applied inside its scope | Independent accepted attempts plus a holdout showing added downstream value without quality regression | Revalidate, narrow or retire |
| `guard` | Mandatory safety or correctness rule | Deterministic invariant and counter-probe; style or preference cannot qualify | Replace atomically or retire only with proof the invariant ended |
| `retired` | No longer applied | Expiry, counterevidence, supersession or scope removal | New version starts again as candidate |

`stale` is a computed flag over any non-retired state. It is not a sixth durable
state, which keeps the state machine small while preserving why the lesson is
out of date.

One successful use never promotes a lesson. That success may come from the
Worker, a better packet or chance. Promotion to `default` needs independent
attempts and a holdout without the lesson so Root can attribute the difference.

## Staleness

Each lesson binds an evidence epoch, applicability predicate, dependencies,
`expires_at`, revalidation oracle and `stale_behavior`.

A harness/model/skill/Brief/toolchain release change invalidates only lessons
that name that dependency. New counterevidence, expiry or a material quality or
cost drift also sets `stale`.

For a prompt-quality `trial` or `default`, stale behavior is “stop selecting
until revalidated.” For a safety `guard`, stale behavior is “block the affected
operation or route until the guard is replaced or re-proven.” A stale safety
rule never silently disappears.

Revalidation uses the cheapest discriminating check: deterministic
counter-probe for guards, or a small shadow/holdout cohort for behavior lessons.
Root records `keep | narrow | retire`; no lesson extends its own expiry.

## Dynamic lesson selection

Dynamic `N` is only for optional experimental improvements. Mandatory machine
guards are outside `N`. A validated ordinary rule also cannot be discarded to
save context. When mandatory rules do not fit or conflict, the selector stops
the packet and proposes consolidation, scope narrowing or task splitting.

H0 already refuses the silent top-N: the lesson count is an output of coverage
and the byte budget, and an overflow blocks preparation instead of truncating
the list. The budget is currently the fixed `LESSON_CONTEXT_BUDGET_BYTES`
constant. A request-carried `lesson_context_budget_bytes`, an emergency cap and
benefit-minus-cost ranking of experimental lessons remain proposed, not
implemented.

The receipt records the budget, each inclusion/exclusion reason and the ordered
set digest. The result may contain zero, one or several lessons. Count is an
output of the budget and evidence, not a routing constant.

## Comparable evidence and honest cost

The bridge profile advises only from its own exact cohort: project, provider,
harness, harness release, observed model, effective effort and phase. Provider
and harness are their own identities, because a release string does not say who
ran the turn. Three observations in that cohort are needed before a
recommendation or an injected note appears. Untyped legacy calls, a different
project, a different release and an accepted understanding turn all stay
readable history and change nothing automatically. Trading lessons therefore
stay inside trading projects by construction.

Nothing in a cohort is borrowed from the request. The cohort model is a model
that actually answered: a turn with no observed model, or with more than one,
is excluded rather than credited with the model it asked for. The prepared model
must equal the observed one, the prepared reasoning must be present and equal to
the effective effort, and the phase must be a typed delegation phase. An
incomplete legacy binding — no provider, no harness, no reasoning, or only the
requested effort — is excluded under its own named reason instead of being
completed from the request.

Root's review records the failure cause as `worker`, `brief`, `source`,
`validator` or `environment`, so a Brief or source defect is not scored against
the Worker. A money-affecting claim needs a mutation probe that names the Root
oracle and the requested target, and separately reports the mutant it actually
built: `mutant_target`, `baseline_source_digest` and `mutant_source_digest`. The
verdict is derived, never asserted. It counts only when the executed target
equals the requested one, the mutated source differs from the baseline, the
mutant compiled, and a named behavioural assertion of that same oracle failed.
Missing, unbound, wrong-target, unapplied, unrelated and compilation-only
evidence are recorded verbatim and stay unproven; probes written before the
identity binding existed stay readable as `identity_unbound`.

A post-output contract check refuses a turn that already ran. The refusal is
durable and attributed (`cause: validator`, the failing code and the stage), and
it keeps the observed model, token and cache usage, list-price estimate,
preflight utilization reading and duration of the attempt. Such a record can be
scored as rejected, and can never be recorded as an accepted execution.

Cost stays classified: an observed API charge, an account utilization percentage
and a local list-price estimate are separate fields that are never summed. The
utilization number is a preflight reading of the whole account taken before the
turn started, reported as `preflight_account_utilization_percent`; this task's
own quota consumption is not measurable from it and stays unknown. A field
nobody recorded is reported as unknown rather than zero; the older unclassified
`provider_cost_usd` cannot stand beside the classified fields, and the legacy
`subscription_quota_percent` name means the same preflight reading and cannot be
recorded alongside the new one. `is_correction_turn` is derived from the typed
phase, so resuming a session for execution is not a correction and an untyped
legacy turn stays unknown. Correction turns, rejected output tokens and Root
review time are preserved, including for a failed attempt.

## Evaluation report

`scalens learning evaluate-lessons` is a read-only decision aid. For each
registry lesson it reports the Root-owned source-error evidence, distinct
attributed attempts, outcomes with and without the lesson, counterevidence,
expiry/dependency drift and a possible deterministic-guard replacement.

The recommendation vocabulary is `keep | narrow | retire | guard_candidate`.
The command cannot activate, deactivate or extend a lesson, and an expired or
dependency-stale lesson cannot receive `guard_candidate`. Root reviews the
evidence and performs any lifecycle change separately.

## Rework

One rebrief repairs one likely communication defect while bounding loops and
hidden cost. The rebrief gets a fresh selector call, PreparedDelegation and
session when its bound inputs change. A clarification of the same frozen inputs
may resume the unaccepted understanding session, with a distinct durable request
key and explicit rebrief count; it never changes an accepted envelope.

If it fails again, settle the second attempt and stop that packet. Root then
classifies the cause:

- ambiguous scope: split or rewrite as a new packet;
- missing evidence: add one named source and issue a new packet;
- route/tool mismatch: qualify or choose a different proven route;
- product decision: return the consequence to the owner;
- safety or unknown effect: stop the affected operation.

A new packet after diagnosis is a replanned branch with a fresh budget, not an
unbounded third retry of the same attempt.

## Incomplete output

An output-limit finish is rejected and retained byte-for-byte as evidence.
Apply none of a partial artifact. If durable evidence proves no effect, Root may
issue one fresh strict-subset packet with unchanged intent and gates. A second
output limit, an indivisible unit or exhausted budget switches to another
proven contained-write route or stops; it never starts recursive retries.

## Durable failure backlog

Failed jobs are recorded durably and stay recorded. The backlog is the view of
the ones Root has not closed yet:

```
scalens opus failures --state-dir DIR
scalens opus review-failure --state-dir DIR --job-id UUID --review FILE
```

The review JSON carries `failure_digest`, `cause`, `state`, `correction`,
`evidence` (an array of strings) and `prevention_reference`. `state` is
`investigate` or `verified_prevention`, and only a matching
`verified_prevention` closes a backlog item. Closing removes it from the open
backlog and removes nothing from history: the failure record and its reviews are
retained afterwards, and a changed failure resurfaces against its new digest.
The public projection and the full private error digest differ deliberately.

A backlog entry is a failed job, not a proven Worker coding mistake. Root's
review records the cause as `worker`, `brief`, `source`, `validator` or
`environment`, and records nothing when the evidence does not decide: an
unknown cause stays `unknown` rather than defaulting to Root, the Brief or the
environment. A durable provider exception likewise keeps only the observed usage
and model with `unknown` attribution until Root has evidence. Do not build a
second incident registry beside this one.

## Storage admission

New durable Opus jobs apply the accepted common Rust budget after idempotent
retrieval and before job/provider creation: 8 GiB project cache budget, 12 GiB
disk reserve and 1 GiB next-job headroom. Both synchronous and durable execution
hold a stable shared lease outside the deleted caches; collection requires its
exclusive side. This is checkpoint admission, not a continuous filesystem quota.

```
scalens storage plan --state-dir DIR --source-root DIR
scalens storage enforce --state-dir DIR --source-root DIR
```

`plan` is read-only; `enforce` evicts oldest eligible terminal caches only when
needed. Optional `--cache-bytes N`, `--disk-reserve-bytes N` and
`--job-headroom-bytes N` set an explicit operation budget. Both print accounting
and exit 3 when blocked. Logical cache bytes and measured free disk stay
separate. An in-scope entry whose size cannot be read blocks admission on its
own, independently of its cache class, except a refused symlink whose target
is deliberately not followed. An unmeasured ordinary directory is never
counted as zero, while an absent one is a known zero and unreadable free space
blocks the same way. Blocking is not a statement about ownership: an already
owned cell may report an unknown size and still stay owned, preserved and
uncollected. Unknown/foreign/active caches, source, worktrees, jobs and receipts are
preserved; Root checkout targets are measured but never automatically removed.
Do not sweep targets by age alone or delete worktrees to reclaim build caches.

The Opus state and each cell store account separately for their project's
caches. Their default 8 GiB budgets are not summed into a global host cap;
several stores can retain more. Each admission still observes free space on the
actual volume with its disk reserve and next-job headroom.

Primary dev/test profiles use `debug=0`, `incremental=false`. Reuse the primary
target for Root verification; preserve the release and needed helper binaries.
DSH and Luna write dispatch now apply the same bounded lifecycle in their cell
store before launching the adapter. The former shell entry is not a second
controller; Rust owns the budget and build settings, including subprocesses.

```
scalens storage cells plan --store-root DIR --source-root DIR
scalens storage cells enforce --store-root DIR --source-root DIR
```

Optional `--cell-root DIR` protects the requesting cell. The same three byte
budget flags are supported. New cells record ownership before any Cargo command
is dispatched. Marker initialization precedes publication of that ownership:
a failed start rolls back only its own markers and preserves the previous
terminal record or its absence. A marker-only legacy directory is still
nonempty and cannot be adopted. Unreadable subtrees become named unknown plan
entries and block admission plus cleanup. Collection preserves the directory;
for nonstandard cache names it also retains the existing exact marker so later
build payload remains discoverable and accounted for.

Cargo may not mark a precreated target, so the controller initializes only empty,
proven build surfaces before dispatching Cargo or qualification builds. Existing
unmarked content is never adopted. DSH launch plans and Luna write environments
set `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0` and
`CARGO_PROFILE_TEST_DEBUG=0`.

Store-owned `.orch-cells/<cell-name>` holds a stable activity lease and lifecycle
record outside Worker writable paths. Schema 2 binds the actual filesystem cell
identity as well as its path and source project. A replaced cell, symlinked
anchor, unknown owner or unreadable subtree cannot confer deletion authority.
Hidden workspaces are accounted for. An uncontained/legacy dispatch invalidates
prior terminal eligibility while preserving usage. Historical cells and schema 1
records stay report-only until explicit verified recovery.

Collection empties only eligible generated targets, preserves the build surface
for reopen, and rechecks under the actual dispatch lease. Same-cell overlapping
checks are refused; a later check may resume after the lease is released. A
terminal-state write failure is reported alongside, never instead of, the
original result and known usage. This does not qualify beta Flash or create a
continuous running-process disk quota.
