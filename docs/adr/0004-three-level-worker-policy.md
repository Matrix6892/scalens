# Compose adaptive worker policy at three levels

## Context and motivation

The product must learn that Luna and Flash have different strengths and need different briefs, while still recognizing repeated task patterns across projects. One universal policy would erase useful model differences; a separate learned policy for every repository would overfit local conventions and fragment the evidence before recurring behavior can be recognized.

## Decision

Adaptive Worker Policy will be composed from a Worker Baseline Policy, a Task-Family Overlay, and Repository Context. The baseline captures durable guidance for one worker identity, the overlay specializes it for a comparable family of tasks, and repository facts remain local inputs.

GEPA experiments and Promotion Gates operate on the Comparable Cohort `worker identity × task family`. Repository evidence may help propose or evaluate an overlay, but repository-specific guidance remains Repository Context unless independent cross-repository evidence supports promotion. When an overlay lacks sufficient evidence, Worker Orchestration falls back to the baseline plus the current Repository Context rather than inventing a weak specialization.

## Expected result

General worker strengths should accumulate across projects, task-specific weaknesses should receive focused treatment, and repository facts should remain useful without becoming false universal truths. The product gains enough repeated evidence to improve policies while preserving a safe fallback for new or poorly understood task families.

## Consequences

New Workers and sparse Task Families initially receive less specialization.
The system must preserve policy provenance and prevent repository wording from
supporting a general overlay. A material model, harness, reasoning, or safety
change may end comparability and require a new baseline rather than inheriting
old guidance optimistically.
