# Select complete resource-aware delivery routes, not isolated model calls

## Context and motivation

A cheap answer from the locally best model can still produce an expensive run:
the resulting plan may create excessive fan-out, duplicate setup, exhaust a
subscription quota, overload integration, require a strong-model repair, or
fail because its harness and sandbox cannot execute the proposed slice. The
shared routing research reinforces the user's product objective: efficiency is
the accepted result per complete cost of delivery, not the price or quality of
one model call.

Projects such as AOrchestra, OpenFugu, LLMRouter, MTRouter, TinyRouter,
ParetoBandit, and semantic-router provide useful decomposition, routing,
budgeting, and adaptation patterns. Their live implementations generally
assume API keys, token prices, remote endpoints, or self-hosted inference. A
stack assembled from all of them would duplicate Sol's authority and would not
prove the required subscription-only routes.

## Decision

Sol first accepts exactly one Plan Artifact and Slice DAG under ADR-0013.
Alternative decompositions may be considered during planning, but routing never
creates a second competing product plan. For material work Sol may then create
a small bounded **Delivery Route Portfolio**. Each **Delivery Route Candidate**
describes the complete proposed delivery of that accepted plan: Worker
Portfolio Topology, exact model-harness routes, context and Skill Capsule
inputs, required Execution Cell properties, concurrency and quota budgets,
validation and criticism, integration order, expected latency, failure and
cancellation cost, Sol adjudication demand/capacity, and required external
effects.

Rust applies a deterministic **Route Feasibility Gate** using current
capability, quota, resource, safety, dependency, and authority facts. It
recomputes required budgets and properties from the accepted slices, exact
route, capability manifests, resource ledger, and conformance evidence; model-
authored estimates are hypotheses, never authorization facts. An infeasible
candidate is rejected before Worker spend, although generating and checking
alternatives still costs Sol and machine time. `feasible` never means
`authorized`: every Worker Attempt independently compiles and enforces its
Safety Envelope.

Sol acceptance is a bounded resource as well as a cost. Each material slice
declares per-artifact/per-finding adjudication demand, and the active Sol Epoch
publishes a bounded capacity/backlog record. A route beyond that capacity is
queued under backpressure or rejected as currently infeasible; batching may
reduce repeated context setup but never removes the individual Sol verdict for
each artifact and Critic finding.

Sol compares the remaining candidates under hard quality and safety floors
using non-dominated accepted outcome/cost vectors. The MVP records distinct quality, latency,
quota, machine, review, repair, and failure dimensions rather than hiding
unknown trade-offs in one invented universal score. For every rejected route,
Sol records its decisive dimension and evidence so later evaluation can explain
the choice. Unknown relevant quota or subscription state blocks that exact
route under ADR-0016; it is never replaced by an invented token price.

Initial selection is Sol-authored and conservative. The first learnable surface
is slice-level route choice on a small frozen corpus where all alternatives can
actually run, allowing oracle headroom and outcome to be observed. A learned
router or contextual bandit may later rank already-feasible routes in offline
or shadow evaluation after comparable outcome evidence exists. It may never
infer product intent, change the accepted decomposition, grant authority,
bypass the Feasibility Gate, select an unproven route, accept work, or promote
itself. Complete-plan observations remain descriptive until counterfactual
evaluation becomes credible. ParetoBandit and the shared-chat router projects
are benchmark and algorithm sources, not the live control plane.

Numeric fan-out, quota, sampling, and routing thresholds are calibrated from
repeated-run variance and resource traces. A release or material capability
change invalidates the affected cohort. A simple task may have one candidate;
portfolio generation is not mandatory ceremony.

## Expected result

The system should avoid saving money on one call only to lose more through
rework, quota starvation, integration congestion, or a non-executable plan.
Over time it should predict which complete topology gives the best accepted
outcome for a comparable task and current resource state, while retaining a
safe usable baseline when learning is sparse or stale.

## Consequences

Route candidates and resource receipts add schema and evaluation work. Multiple
candidates also spend strong-model time, so their count must remain
bounded by expected decision value. Subscription quotas are not equivalent to
API-dollar prices; the resource model must represent cooldowns, concurrency,
remaining allowance, and opportunity cost without inventing a false per-token
bill.
