# Design for bounded agent context, not ceremonial layers

## Context and motivation

Fresh inexpensive Workers create leverage only when a strong planner can give
them a small, sufficient assignment. Large repository context consumes quota,
dilutes attention, and makes a Worker rediscover architecture. A small context
without hidden invariants is equally dangerous. The user's supplied engineering
argument connects these two problems: Clean Architecture, DDD and SOLID may be
more valuable with agents because explicit boundaries reduce what a Worker
must see, while agents reduce the historical labor cost of maintaining those
boundaries.

The same observation can produce cargo cult: a trait for every struct, a crate
for every layer, or bounded contexts named after directories. Those additions
increase API, compile, migration and context cost without necessarily isolating
any change. The relevant objective is therefore not compliance with a named
practice, but the smallest sufficient context for a safe accepted change.

## Decision

Worker Orchestration treats **bounded agent context with executable truth** as
a foundational architecture objective:

> A boundary is valuable when it reduces the context required for a safe
> change while preserving contracts and tests that detect constraints outside
> that context.

The H1 domain hypothesis contains Planning, Execution, Verification, Delivery,
and Improvement Contexts plus a minimal Identity and State Kernel. It begins as
a modular Rust monolith; a context does not imply a crate, process, service,
repository, or team.

Every material Work Packet identifies a Domain Context, Context Manifest,
Ubiquitous Language version, public contract digests, invariant catalog,
allowed dependency contexts, and a bounded Context Capsule. Dependency code is
not preloaded when its published contract is sufficient. A Worker that lacks
necessary information emits a typed Context Request; it does not guess or
receive automatic whole-repository access.

Every writable module is mapped to one owning business context or the minimal
Identity and State Kernel. Kernel admission requires stable mechanical
identity/state used by at least two contexts and forbids product meaning. A
Context Capsule proves coverage of contracts/invariants mapped to its writable
surface; exclusions are explicit `gate_only | not_relevant` claims rather than
silent omission. Context Request policy has finite cumulative request/surface/
addendum budgets, counts every addendum against the original budget, and sends
out-of-allowlist or exhausted work to Sol for rebrief/replan.

Clean Architecture dependency direction is enforced at real external,
authority, trust, or volatility boundaries. DDD bounded contexts require a
meaningful difference in language, invariants, consistency, lifecycle, trust,
or ownership. SOLID is used as a diagnostic for change/context surface, never
as a numerical compliance checklist. A trait or port, including one with a
single current implementation, must already provide containment, substitution,
contract testing, a deterministic fake, context reduction, or isolation from a
volatile dependency. Otherwise concrete code inside one context is preferred.

Context bytes/tokens, files loaded, and retrieval calls are cost diagnostics,
not product outcomes. A smaller Capsule cannot win when it loses a constraint,
reduces acceptance, or increases defects/rework. Every new abstraction and
boundary remains subject to the Marginal Value Gate and may be merged or
removed when its lifecycle benefit disappears.

## Expected result

Luna, Flash, and later Workers should make more accepted changes from fresh
context without loading the full codebase or re-planning product architecture.
Changes inside one context should touch fewer unrelated files, hidden cross-
context assumptions should move into explicit contracts, and missing context
should become attributable evidence rather than hallucination.

The codebase should remain simpler than a ceremonial Clean Architecture
implementation: modular boundaries grow only where they improve reliable
delivery or total context economics, and remain removable when concrete local
code is cheaper.

## Consequences

Context Maps, Manifests, Capsules, public contracts, architecture fitness checks
and typed requests add schema and maintenance cost. Some cross-cutting changes
will legitimately require a larger Capsule or stronger actor. Physical module
and crate boundaries remain evidence decisions, so the early monolith may look
less formally layered than textbook examples.
