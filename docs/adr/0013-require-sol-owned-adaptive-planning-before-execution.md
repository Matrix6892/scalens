# Require Sol-owned adaptive planning before execution

## Context and motivation

The product's economic advantage depends on strong models doing the reasoning that lets inexpensive Workers deliver disproportionate implementation value. If execution can begin without planning, Luna or Flash must rediscover architecture, priorities, and acceptance boundaries inside a short run, which spends cheap tokens but creates expensive clarification, rework, and integration failures. Making every plan exhaustive would fail in the opposite direction: speculative architecture, copied repository facts, and ceremonial microsteps would add latency and context without improving downstream work. Planning itself must therefore be mandatory and capable of learning from execution, while resisting hardcoded reactions, cargo cult, overfitting, and process growth for its own sake.

## Decision

Every implementation run must pass a **Mandatory Planning Gate** and have one versioned **Plan Artifact** accepted and owned by Sol before any Worker is dispatched. Sol is always the planning authority. Other strong planners may produce an independent proposal or challenge when a separately accepted Planner Topology calls for it, but they neither accept the plan nor transfer final authority away from Sol.

The Plan Artifact is minimum-sufficient rather than uniformly large. It records the objective, source and scope boundaries, material constraints and uncertainty, acceptance evidence, and an acyclic set of **Execution Slices** sufficient to deliver the outcome. Every slice has one bounded result, dependencies, ownership, anti-goals, acceptance checks, and required evidence, and becomes one conflict-free Worker Brief only after applicable Worker policy, Repository Context, and Skill Capsule requirements are reconciled. Rust-specific work may include a targeted Rust Work Pack—files and symbols, ownership or async boundaries, allowed crates and APIs, error behavior, and tests—only when those details reduce risk for the selected Worker and task family.

The Plan Artifact is also a product deliverable, not merely an internal prompt.
It has a plain-language projection explaining what will be built, why the
chosen shape is appropriate, what will not be built, how the result will be
accepted, and how Workers can execute it. Adaptive grilling is part of the
Planning Intent Builder: it asks only unresolved product questions that cannot
be answered safely from accepted decisions, repository evidence, or capability
facts, and stops when the artifact is development-ready. It must not turn every
task into a long interview.

Deterministic checks validate identities, versions, traceability, acceptance coverage, dependency cycles, dispatch prerequisites, and immutability. Sol evaluates architectural coherence and whether additional detail earns its cost. A replan creates a new accepted Plan Artifact version; an already running Worker keeps the immutable slice and capsule it received rather than observing a changing plan.

After execution, tests, peer critique, and Sol adjudication produce a **Planning Evaluation Record** linking planned choices to downstream success, clarification and blockage, rework and defects, integration conflicts, unused tasks or artifacts, latency, tokens, and total cost. One poor outcome creates evidence, not a permanent planning instruction. Comparable evidence may propose scoped planning lessons or offline GEPA-, ACE-, or workflow-search candidates; shadow evaluation, regression checks, and Sol promotion remain mandatory before live planning policy changes. Planning memory uses the existing reversible Policy Working Set, Evidence Digests, and Evidence Archive rather than an ever-growing prompt or an untraceable rewritten summary.

## Expected result

Implementation should never start from an implicit or contradictory design,
the user should receive a coherent development-ready document, and cheap
Workers should receive slices precise enough to execute without re-planning
the product. Planning quality should improve according to accepted downstream
code, defects, rework, cost, and latency instead of planner self-scores or
document length. Penalizing unused detail should keep simple work simple, while
repeated evidence should make complex and Rust-specific work packs increasingly
effective for Luna and Flash.

## Consequences

Even small implementation work incurs a planning gate, although its accepted artifact may be very short. The system must retain plan versions, slice and acceptance links, evaluation records, and enough cost telemetry to distinguish a weak plan from weak execution or a defective check. Planner diversity is intentionally left as a separate product choice: mandatory Sol ownership does not imply either Sol-only planning or an always-on multi-model council. Delegate Opus remains an optional planning and critique module rather than becoming the Worker runtime.
