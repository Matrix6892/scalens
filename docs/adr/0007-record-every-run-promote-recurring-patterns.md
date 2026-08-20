# Record every run but promote recurring patterns

## Context and motivation

Every completed task can teach the system something about the Builder, the Peer Critic, or the brief, but creating a permanent lesson after every task would convert random variation and one-off repository details into cargo cult. Learning only from failed work would also lose evidence about successful briefs, false critic alarms, and defects the Critic missed. Useful learning therefore depends on proving that tasks are genuinely comparable and that a behavior recurs rather than merely looks similar.

## Decision

Every run produces a concise Adjudication Record from Sol. A Candidate Lesson is proposed only for a Recurring Pattern within a Comparable Cohort or for an exceptional high-impact observation that is explicitly marked as unconfirmed. Tasks belong to one Task Family only when their success checks and failure surfaces are comparable; uncertain classification preserves the observation but prevents it from supporting a generalized lesson.

Sol periodically performs a Batch Learning Review, with GEPA eligible to propose grouped Shadow Policy Candidates once the evidence is sufficient. Batch analysis may find repeated successes, repeated Builder errors, false Peer Critic findings, and missed defects, but neither repetition nor GEPA output bypasses Sol's existing evidence requirements and Promotion Gate.

## Expected result

The system continuously accumulates learning signal without continuously accumulating rules. Repeated task and error patterns should become visible, Builder and Critic policies should improve from comparable evidence, and isolated anomalies should remain inspectable without polluting general guidance. This is expected to reduce noise, cargo cult, and Sol rework while preserving the upside of learning from every task.

## Consequences

Learning is intentionally delayed when the evidence is ambiguous: preserving an observation is preferable to promoting a premature rule. Similar labels, repositories, or wording are not sufficient proof that tasks belong to one learning cohort. Batch reviews add occasional analysis cost, but replace continuous policy churn with explicit, reviewable promotion decisions. The system must retain enough structured run evidence to support later comparison while keeping unconfirmed observations outside active Worker and Critic policies.
