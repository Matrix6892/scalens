# Keep product compaction reversible and host-independent

## Context and motivation

Compacting long agent context with a cheaper model can save substantial usage,
but the claimed saving for one provider and pricing mode does not prove the
same economy under local subscriptions. Codex Desktop also does not currently
provide a proven supported hook for replacing its internal compactor. Waiting
for that hook would leave Worker Orchestration without bounded memory, while
intercepting undocumented host behavior could lose task state and make the MVP
fragile.

## Decision

The MVP implements the reversible Policy Memory from ADR-0010 as a
product-owned compaction boundary. A cheap approved model may propose an
**Evidence Digest** over typed run, planning, safety, critique, and integration
records. Deterministic Rust preserves artifact identities, source links,
ordering, policy versions, unresolved work, and the complete local Evidence
Archive. A digest is replaceable, reviewable, and recoverable; it never deletes
canonical evidence or becomes proof of a test, safety property, model identity,
billing route, or acceptance decision.

Worker Orchestration does not attempt to replace Codex Desktop or another
host's internal context compaction in the MVP. If a supported hook becomes
available, it is treated as another Host Adapter capability and receives a
compatibility, restore-quality, latency, and real subscription-economics
benchmark before activation. Luna, Flash, or a later cheap model may then serve
as the compactor, but no model owns the archive or its own evaluation.

## Expected result

Live orchestration context should follow the small useful working set rather
than total history, while every omitted detail remains exactly recoverable.
The product gains measurable compaction savings immediately where it owns the
context and remains ready to exploit host-level token arbitrage later without
depending on an undocumented interface.

## Consequences

The MVP pays for local archive storage, typed indexing, retrieval, restore
audits, and digest evaluation while realizing only part of the possible host
context saving. It must not advertise an `84%` total-loop saving based on API
pricing or another harness. Automatic irreversible deletion remains out of
scope until observed archive use and successful restore tests justify a
separate retention decision.
