# Govern delegation depth by economic value and relay context progressively

## Context and motivation

The product already routes heterogeneous Workers, compiles bounded Context
Capsules and evaluates optional mechanisms by complete lifecycle cost. It did
not yet state how these contracts compose when a meta-orchestrator delegates to
a coordinator, that coordinator delegates to another coordinator, and only a
leaf performs the narrow work.

A fixed two- or three-level hierarchy wastes coordination on simple tasks. A
flat Worker that searches every folder can waste more context, time and tokens
than a prepared additional level. The useful property is therefore neither a
flat topology nor arbitrary recursion. It is the smallest hierarchy that
delivers the accepted result economically while preserving exact authority,
context provenance and acceptance.

## Decision

Sol is the only root orchestrator, final verifier, integrator, policy promoter
and acceptance authority. A delegated actor may temporarily act as a
coordinator and create child Work Packets only when its parent packet grants a
bounded subdelegation envelope. That envelope freezes the parent/root intent,
Quality Contract and GateBundle identities, allowed roles and routes, writable
and output surfaces, cumulative descendant budget, maximum depth and blast
radius. A child may narrow these limits but never widen them.

Delegation depth is a dimension of the existing Delivery Route Candidate, not
a new control plane. The route records topology nodes and edges, logical parent
and actual runtime host, per-node role and exact model/harness/reasoning/skills,
the simplest admissible baseline topology, expected downstream value, complete
coordination cost, uncertainty and expiry. A fixed universal maximum depth or
mandatory agent count is not a product goal; each live run still has a finite
safety/resource cap.

Add a level only when evidence or a bounded hypothesis makes it likely to save
more context search, rework, latency-adjusted capacity or Sol review than the
level costs in coordination, model usage, waiting, context assembly,
integration and failure handling. When evidence is sparse, run a finite
fixture/shadow comparison without degrading the user's productive path. Record
`keep | narrow | remove | bounded_experiment` through the existing Mechanism
Value process. A material model, harness, reasoning, Skill Capsule or toolchain
change expires the affected claim and requires `revalidate |
pin_prior_proven_release | remove`.

There is no separate `ContextRelay` service, database or canonical artifact.
Progressive relay composes existing contracts:

- the parent Work Packet binds lineage, relative role, subdelegation limits
  and unchanged root digests;
- the Context Capsule carries minimum-sufficient outcome, contracts,
  invariants, frozen oracles, exact source/evidence handles, relevant failures,
  skills and explicit exclusions;
- Context Request supplies the smallest missing detail under one finite
  cumulative addendum budget and cannot reconstruct the repository piecemeal;
- Attempt Receipt returns actual identities, context supplied/requested,
  checks, criticism, repair, costs and durable evidence handles.

Raw evidence remains recoverable and provenance-bound. A parent receives a
structured high-signal result plus exact handles rather than every transcript
byte in prompt context. When an actor finishes, its transient reasoning context
may disappear; accepted artifacts, raw evidence and receipts do not. No model
summary may erase evidence needed for validation, attribution or later
counterevidence.

Every executing actor uses the host-neutral `orch-worker` protocol and the
currently required Ponytail Skill Capsule. Neither skill grants authority.
Each executing actor performs its own Understanding Gate before execution. A
coordinator may check a child's understanding and synthesize evidence, but it
cannot author the child’s Sol-owned GateBundle, accept its own branch, integrate
the final result or promote a lesson.

## Expected result

Simple work should stay flat. Complex work should gain temporary levels only
where prepared context and local coordination improve accepted quality or
full-cost efficiency. Leaf Workers should search less irrelevant source,
missing context should be attributable, and model/harness upgrades should be
recalibrated without rewriting semantic roles.

The system should retain detailed diagnostic truth without forcing every
parent or future Worker to load full raw transcripts. Completed subtrees can be
discarded as live context while their useful artifacts and evidence remain
searchable and reusable under policy.

## Consequences

Topology lineage, descendant budgets, actual runtime-host identity and context
addenda must become visible in existing route, packet, attempt and cost
records. Coordination itself becomes measurable cost and can cause a topology
to be removed. Nested orchestration increases replay and attribution cases,
but does not create nested acceptance authority.

The first Proof Slice may exercise the current Sol → coordinator → Worker path,
but one success cannot promote a depth policy. H1 still owes comparable
evidence, failure injection and a terminal Economics Review. Cross-project or
cross-user lessons remain post-H1 and cannot carry private raw evidence.

## Linked decisions

- [IA-0003: Proof Slice and economically adaptive delegation](../product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)
- [ADR-0020: heterogeneous Worker portfolio](0020-route-a-heterogeneous-worker-portfolio.md)
- [ADR-0024: complete resource-aware delivery routes](0024-select-complete-resource-aware-execution-plans.md)
- [ADR-0028: quality floors and marginal value](0028-govern-economics-with-quality-floors-and-marginal-value.md)
- [ADR-0029: bounded agent context](0029-design-for-bounded-agent-context.md)
- [ADR-0034: contract-first walking skeleton](0034-build-through-a-contract-first-walking-skeleton.md)
