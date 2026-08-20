# Keep the orchestration kernel immutable and adapt policy under Sol

## Context and motivation

Failures from Luna and Flash are valuable because they reveal how future assignments and reviews can improve. However, allowing a weak model or a single failed run to rewrite the orchestration skill would turn noise into permanent rules, encourage cargo cult, and let accumulated prompts weaken invariants. The intended advantage is continuous improvement from cheap execution, not uncontrolled self-modification.

## Decision

The Worker Orchestration skill and its Rust enforcement code will not rewrite themselves from run feedback. Luna and Flash may cheaply critique each other and propose Candidate Lessons, while Sol alone adjudicates evidence and promotes, revises, or retires versioned Adaptive Worker Policies; Opus may audit novel, ambiguous, repeatedly failed, or sampled cases.

## Expected result

Repeated worker weaknesses become reusable operating knowledge while safety, billing, isolation, and final authority remain stable. Weak critiques can contribute evidence without authorizing themselves, so worker performance should improve over time without overfitting the product to one task or one model mistake.

## Consequences

Useful changes may be delayed while comparable evidence accumulates, and the
system must version candidates, counterexamples, promotions, and retirements.
The product improves prompts, planning, routing, and tool policy rather than
model weights. Sol review remains a real cost and cannot be replaced by an
optimizer or majority vote.
