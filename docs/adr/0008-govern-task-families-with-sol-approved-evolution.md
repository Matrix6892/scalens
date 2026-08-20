# Let Task Families evolve only with Sol approval

## Context and motivation

Transferable learning depends on recognizing tasks whose success checks and failure surfaces are genuinely comparable. A taxonomy created once by Sol would be controlled but would become stale as new work appears. Fully automatic grouping would adapt faster, but a false merge could spread an irrelevant lesson across different tasks, while excessive splitting could hide a real recurring pattern. The system therefore needs both an initial product model and an evidence-driven way to revise it without allowing clustering output to become policy by itself.

## Decision

Sol defines the initial Task Families and remains their owner. Batch analysis may propose creating, splitting, merging, or retiring a family only from accumulated run evidence. Every proposal must explain which success checks and failure surfaces are shared, which observations would no longer fit, and what learning behavior would change. Sol accepts or rejects the proposal before it affects Comparable Cohorts or active policy.

When the evidence does not support an unambiguous family, the run remains available for later analysis but cannot support a Task-Family Overlay. It uses only the Worker Baseline Policy and Repository Context in the meantime. A repository name, topic label, or similarity of wording is never sufficient evidence by itself.

## Expected result

Task Families should follow real recurring work instead of freezing the assumptions made at product launch. Useful specialization can emerge as evidence accumulates, while incorrect automatic grouping cannot silently contaminate Worker or Critic guidance. Ambiguous work remains executable without forcing the system to learn from a classification it cannot defend.

## Consequences

Family evolution requires occasional Sol review and may proceed more slowly than automatic clustering. Proposed changes must remain versioned and auditable because regrouping changes which past runs count as comparable evidence. The system also needs a maintenance process that periodically examines accumulated records and produces worthwhile family proposals without turning a fixed cadence into a ceremonial audit.
