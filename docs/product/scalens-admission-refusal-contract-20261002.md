# Current bridge admission refusal boundary, 2026-10-02

The current bridge can refuse a valid delegation before its task-provider call.
Root needs that refusal as a machine source for a failed/abandoned judgment and
the next bounded advice. A normal result, a missing task call and an unknown
subscription charge are separate facts. This additive slice records the refusal
without weakening admission, invoking a model, creating a pretend job or moving
invocation evidence ahead of its existing boundary.

## Owner and immutable source

The bridge owns a private, immutable `scalens.bridge-admission-refusal.v1`
receipt beneath its existing state. A direct submission allocates a fresh
attempt UUID after the replay return and before source/cache admission;
request-key reservation and job creation remain later. A synchronous execution
uses its existing fresh invocation UUID as an attempt identity, without writing
an invocation intent. Canonical request SHA-256 binds the attempt without storing
task/context text, credentials, environment or raw argv. The reason is bounded
and redacted, requested routing stays separate from observed identity, and costs
are not supplied by this receipt.

The producer is placed at proven early sites: direct job source/cache admission,
and synchronous source-epoch/preflight admission (cooldown, pinned harness,
account preflight, quota, sealed harness validation). An error code alone is not
proof: a generic timeout/internal error also occurs after execution. The typed
producer stage establishes that `task_provider_call_attempted` is false.
Local/account probes may have occurred, and a faulty usage probe may report
activity; this receipt cannot assert zero global activity, tokens or charge.

Durable execution already has a failed job and does not publish a second
execution receipt. A cycle may also retain its wrapper's source/cache event;
Root chooses one canonical source for the attempt instead of double-counting
both views. The cycle's historical event remains independently readable.

## Persistence and capture

Receipts are bounded closed-schema JSON, regular private files, create-new and
synced. Occupied, symlink, special or unsafe state paths are preserved. Failure
to persist retains the original typed BridgeError and reports a secondary
`admission_refusal_persistence_error`; no durable handle is asserted.

Capture reads only the explicit source and records Root's judgment through the
existing SQLite owner. Stable identity is the actual attempt UUID, not the
requested model or a request-key hash. Copying the same UUID-named receipt into another directory does
not create a second attempt; a different filename is invalid. Corrections keep the same source/project and the
existing numeric-revision rules. Requested axes come from the receipt;
observed identity, harness release and unmeasured costs stay unknown/null.
Malformed schema, stage, identity, digest or task-call assertion refuses before
creating the experience store. Source reads never probe a CLI or execute data.

Blocked preparation has an existing owner instead: capture reads the saved
cycle UUID, immutable packet/route and known `BlockRef` from a `Blocked` record.
Route mismatch, preparation capacity conflict and lint findings can inform the
next brief without a new producer, DB or job.

## Scope and verification

Malformed requests, unsafe/unavailable output destinations, replay and
ambiguous post-reservation failures are outside this producer boundary.
Provider-call failures continue to use existing invocation/delegation/job
records. Root retains error attribution and final acceptance. There is no
route promotion, billing inference, automatic retry, Opus dispatch, or H1
activation in this slice.

Root checks the producer and consumer together with controlled providers:
direct admission publishes no job/key/task call; synchronous pause, preflight
429/quota/harness refusal publishes no task call; failed persistence preserves
its original cause; separate attempts keep separate IDs and one receipt copied
to another path remains the same source; invalid sources write no SQLite state;
Root-required next advice can cite a refused attempt with `policy_effect: none`.
Fresh results are recorded in the
[execution inventory](../audits/scalens-backlog-execution-20261002.md) and
[handoff](../../continue.md). No synthetic check qualifies a live model route.
