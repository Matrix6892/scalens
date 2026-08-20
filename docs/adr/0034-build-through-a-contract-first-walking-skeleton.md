# Build through a contract-first walking skeleton and evidence-triggered fakes

## Context and motivation

Agent development fails expensively when modules grow in parallel before their
boundaries and observable end-to-end behavior have been proved. A local module
can appear green while the user-visible path still fails. At the other extreme,
expectation-heavy mocks can make a test suite validate call choreography rather
than product behavior.

The user accepted a contract-first walking skeleton and added a recovery rule:
when development goes in circles, tokens and code grow, and accepted progress
does not, the system should turn “fake it until you make it” up rather than add
more simultaneous real implementation.

## Decision

Material product behavior proceeds by default through:

`accepted scenarios → executable acceptance → walking skeleton with boundary
fakes → consumer contracts → replace the highest-risk fake → keep the same
tests green → all-real end-to-end acceptance`.

Fakes and simulators model observable boundary behavior. Contracts include
success, errors, idempotency, ordering, effects and compensation,
observability, and authority where relevant. Brittle mocks that merely assert
private call order are not the default.

A Work Packet is dispatchable only when its result is verifiable without the
author of the brief during the bounded Attempt. It explicitly binds the
outcome/success condition, acceptance oracle, required context, finite budget,
maximum blast radius, rollback or compensation plan, declared Worker authority,
exact model/harness identity and evidence provenance. A known human/product
dependency is resolved before dispatch; an unexpected one produces a typed
stop rather than background waiting or Worker improvisation. The brief
describes the admissible outcome and constraints, not a mandatory trajectory,
unless the order itself is a requirement or evidence shows that procedural
guidance is necessary for that Worker.

Each Work Packet has a bounded, evidence-calibrated triage condition. Repeated
failure signatures, growing spend/change surface, rollback or rework, combined
with no newly green accepted scenario or contract, force Sol to diagnose the
cause and consider a narrower fake-first recovery. No universal numeric trigger
is frozen before baseline variance exists.

Fakes never satisfy the final gate for a product promise that requires a real
provider, adapter, effect or all-real E2E. Product Alignment and the Quality
Contract identify those `real_required` promises, and the Product Owner accepts
that eligibility; Sol cannot downgrade it while accepting a run. Fakes reduce
uncertainty and conflict surface; they do not manufacture completion.

## Expected result

The product should expose integration and contract errors while changes are
small, let Workers implement one independently verifiable boundary at a time,
and recover from non-progress with less context and fewer moving parts. The same
user-visible acceptance suite should survive the transition from fake to real
modules.

## Consequences

The control plane needs explicit fake provenance, Product-Owner-accepted
real/fake eligibility, author-independent acceptance oracles,
blast-radius/compensation declarations and consumer-owned conformance tests.
The Work Packet also binds declared Worker authority, exact model/harness
identity and evidence provenance. Some early demos will intentionally
contain fakes and cannot be published as completed product behavior. The
system must measure newly accepted behavior and Verification Debt, not code
volume, Worker utilization or number of replaced mocks.
