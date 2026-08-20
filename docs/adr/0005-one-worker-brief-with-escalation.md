# Give the worker one clear brief and escalate conflicts

## Context and motivation

Three policy levels and a task specification can produce overlapping or conflicting advice. Asking an inexpensive Worker to interpret those conflicts would make it silently choose product priorities, create avoidable errors, and obscure whether a failure came from execution or from the assignment itself. Having Sol rewrite every ordinary brief would preserve quality but consume the efficiency the product is meant to create.

## Decision

Worker Orchestration promises that a Worker receives one unambiguous Worker Brief and never has to choose among conflicting instructions. Compatible baseline, task-family, repository, and task-specific guidance may be reconciled automatically; if one clear assignment cannot be produced, dispatch stops and the Briefing Conflict goes to the Sol Orchestrator. Sol remains responsible for the resolved brief and final acceptance.

## Expected result

Ordinary assignments remain inexpensive, while frontier-model attention is reserved for genuine ambiguity. Workers should make fewer priority and interpretation errors, and every failure becomes easier to attribute to either the brief or the execution, improving both acceptance and later learning.

## Consequences

The kernel needs deterministic precedence and contradiction fixtures, while
Sol must handle cases the reconciler cannot prove coherent. False conflicts
cost Sol attention; missed conflicts cost Worker rework. Improving that balance
may change briefing policy, but dispatch can never optimize friction by sending
an ambiguous brief.
