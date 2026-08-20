# Make planning worker-aware and evolutionary

## Context and motivation

A strong planner is necessary but not sufficient. The user's initial request to
“plan this task” may omit the instruction to produce a concrete specification,
and a generally excellent plan may still give Luna or Flash slices that require
architecture, repository inference, or language-specific judgment they do not
reliably supply. The economic advantage appears only when planning applies
current knowledge of each Worker before dispatch. After acceptance, an unwanted
result should teach the planning process what it needed to know, specify, split,
or route differently—without turning one mistake into hardcoded ceremony.

## Decision

Sol remains the mandatory planning owner from ADR-0013. Before planning, a
versioned **Planning Intent Builder** turns the user's request, repository
evidence, accepted product decisions, applicable Task Families, and current
Worker capability evidence into one coherent planning input. It may make
implicit delivery needs explicit—such as requiring executable specifications
and independently testable slices—but cannot invent product intent or silently
resolve a genuine product contradiction.

The Adaptive Planning Policy is explicitly worker-aware. The planner knows the
candidate Workers, exact identities, demonstrated strengths and weaknesses,
available skills and tools, safety limits, context and liveness constraints,
and comparable downstream evidence. The accepted Plan Artifact must be
minimum-sufficient for those Workers: its Execution Slices, Rust Work Packs,
acceptance checks, dependencies, anti-goals, and evidence are concrete enough
to execute without making the Worker rediscover product architecture. If no
available Worker can execute a slice reliably, Sol replans, changes topology,
or retains the work for a stronger actor.

Sol plans every implementation. Additional strong planners or challengers are
selected adaptively when novelty, ambiguity, impact, repeated planning failure,
or bounded control sampling predicts useful independent information. They may
propose or criticize; Sol alone accepts the plan. Several models are a means of
buying justified diversity, not the definition of good planning.

Planning Evaluation Records attribute downstream clarification, defects,
rework, unused detail, integration conflict, Worker mismatch, latency, and
total cost to the relevant plan choices. Comparable evidence may propose
task-family and Worker-specific planning lessons. A pinned offline GEPA
laboratory may optimize Planning Intent, Plan Prompt Policy, challenge prompts,
and slice templates against frozen train and holdout records. It never enters
the live planning path or activates its winner; shadow evaluation, regression
checks, and Sol promotion remain mandatory.

## Expected result

Even an imperfect user planning prompt should become a coherent Sol-owned plan
that anticipates the inexpensive Workers who will implement it. Luna, Flash,
and later Workers should receive fewer impossible or underspecified slices,
while plans become shorter where evidence shows details were unused. Planning
quality should improve by downstream accepted code, defects, time, and cost—not
by document length or planner self-score.

## Consequences

Planning now depends on current Worker evidence and must be re-evaluated when a
model, harness, or safety boundary changes. The Intent Builder and planner can
over-specify tasks, so unused detail and planning latency are explicit negative
signals. Additional strong planners consume quota and time and may still be
wrong. GEPA requires sufficient comparable records and a frozen evaluation
contract; before those exist, Sol-owned baseline policy remains authoritative.
