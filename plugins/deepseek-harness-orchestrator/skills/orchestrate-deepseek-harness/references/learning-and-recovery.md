# Learning and recovery

Read this reference when promoting, expiring or selecting a lesson, or when a
Worker attempt needs repair.

## Current H0 contract

Every Sol-adjudicated material attempt is settled before the next Brief.
Selection is limited to the same deployment, owner, project and policy
namespaces plus the exact provider, model, harness release, reasoning, agent
mode, Brief version and understanding policy.

Current activation needs at least two distinct logical packets and final
receipts with matching scope. A lesson also carries a cause, falsifier,
holdout, version, expiry and rollback. Recording an attempt never activates a
lesson. Expired, inactive, cross-namespace or scope-mismatched lessons are not
selected.

Selection first computes every applicable active lesson. Zero to three are all
included. Four or more return a schema-v2 `LessonSelectionReceipt` with
`status: blocked`, the complete ordered applicable identity/evidence list and
`lesson_capacity_conflict`. `prepare` then emits `PreparationBlocked`, creates
no Brief or AttemptReceipt, and exits with code 3. The block is pre-dispatch
evidence, not a rejected Worker attempt.

`settle` derives the applied lesson IDs and versions from the validated
`PreparedDelegation`; a Worker or direct ledger writer cannot claim them.
Historical events without this attribution remain readable, but do not count
as evidence for or against a particular lesson's benefit.

H0 has only `active` and `inactive`. Here `active` means a Sol-approved trial,
not a mandatory rule. The stronger lifecycle below belongs to future S08/H1
and must not be inferred as implemented runtime behavior.

## Proposed lifecycle

Use five durable states and one computed flag:

| State | Meaning | Entry evidence | Exit |
| --- | --- | --- | --- |
| `candidate` | A causal hypothesis worth testing | Repeated comparable evidence or one safety counterexample | Reject or open a bounded trial |
| `trial` | Injected into a declared experiment cohort | Sol decision, scope, holdout, expiry and rollback | Promote, narrow or retire |
| `default` | Normally applied inside its scope | Independent accepted attempts plus a holdout showing added downstream value without quality regression | Revalidate, narrow or retire |
| `guard` | Mandatory safety or correctness rule | Deterministic invariant and counter-probe; style or preference cannot qualify | Replace atomically or retire only with proof the invariant ended |
| `retired` | No longer applied | Expiry, counterevidence, supersession or scope removal | New version starts again as candidate |

`stale` is a computed flag over any non-retired state. It is not a sixth durable
state, which keeps the state machine small while preserving why the lesson is
out of date.

One successful use never promotes a lesson. That success may come from the
Worker, a better packet or chance. Promotion to `default` needs independent
attempts and a holdout without the lesson so Sol can attribute the difference.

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
Sol records `keep | narrow | retire`; no lesson extends its own expiry.

## Dynamic lesson selection

Dynamic `N` is only for optional experimental improvements. Mandatory machine
guards are outside `N`. A validated ordinary rule also cannot be discarded to
save context. When mandatory rules do not fit or conflict, the selector stops
the packet and proposes consolidation, scope narrowing or task splitting.

Replace the current fixed experimental count only after a comparable holdout
shows value. The request should carry a `lesson_context_budget_bytes` and
optional hard emergency cap. After mandatory coverage, the selector filters
experimental lessons by exact scope and freshness, removes conflicts, ranks by
expected downstream benefit minus context/interaction cost, and greedily adds
them while marginal value stays positive and the byte budget remains.

The receipt records the budget, each inclusion/exclusion reason and the ordered
set digest. The result may contain zero, one or several lessons. Count is an
output of the budget and evidence, not a routing constant.

## Evaluation report

`delegation_ledger.py evaluate-lessons` is a read-only decision aid. For each
registry lesson it reports the Sol-owned source-error evidence, distinct
attributed attempts, outcomes with and without the lesson, counterevidence,
expiry/dependency drift and a possible deterministic-guard replacement.

The recommendation vocabulary is `keep | narrow | retire | guard_candidate`.
The command cannot activate, deactivate or extend a lesson, and an expired or
dependency-stale lesson cannot receive `guard_candidate`. Sol reviews the
evidence and performs any lifecycle change separately.

## Rework

One rebrief repairs one likely communication defect while bounding loops and
hidden cost. The rebrief gets a fresh selector call, PreparedDelegation and
session.

If it fails again, settle the second attempt and stop that packet. Sol then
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
Apply none of a partial artifact. If durable evidence proves no effect, Sol may
issue one fresh strict-subset packet with unchanged intent and gates. A second
output limit, an indivisible unit or exhausted budget switches to another
proven contained-write route or stops; it never starts recursive retries.
