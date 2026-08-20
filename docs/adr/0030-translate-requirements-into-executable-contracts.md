# Translate accepted requirements into tiered executable contracts

## Context and motivation

An architectural boundary reduces Worker context only if behavior outside the
boundary remains independently checkable. Tests are compact executable
specifications: a Worker can implement against them without keeping the whole
system in memory. Property-based tests can multiply this leverage when a PRD
requirement is naturally an invariant, such as exclusive authority,
idempotency, isolation, round-trip recovery, or state-transition legality.

Making TDD or property testing universal by label would create another cargo
cult. A generated test can repeat the production algorithm, use meaningless
inputs, miss the actual defect class, or consume more triage and maintenance
than a few examples. Test count and generated case count are not product value.

## Decision

Every frozen Quality Contract acceptance criterion and its source requirement
is linked before implementation to the cheapest sufficient discriminating
contract: example/acceptance test,
consumer-owned adapter contract, property-based invariant, state-machine/model
test, architecture fitness test, effect/compensation scenario, or—where the
outcome is not machine-decidable—a frozen Sol-owned rubric.

Material new behavior begins with a Sol-owned RED gate that fails for the
intended reason. Behavior-preserving work begins from a legitimate GREEN
characterization baseline. The current implementation Worker cannot author its
own gate. A separate actor may draft test code mechanically from a frozen Sol
specification only if Sol independently verifies/freezes it and runs RED before
the implementation assignment. Gate provenance records which path occurred.
A content-addressed GateBundle includes tests, evaluator, helpers, fixtures,
snapshots, runner/build configuration, environment, generator bounds and
baseline read-set closure. Final validation runs in a Sol-owned workspace over
only the allowed Change Artifact paths; changing a transitive gate input or an
always-forbidden ADR/foundation/policy surface is rejected. A disposable
feasibility spike may remain `fixture_only`, but it cannot integrate, publish,
or support policy and economic promotion.

A property becomes authoritative only when it records its requirement and
invariant, valid input domain, generator distribution, shrink strategy,
independent oracle, deterministic replay seed, bounded runtime, persisted
minimal counterexample, event-class hit evidence, flake/quarantine semantics,
and evidence that it distinguishes a representative defect frozen before GREEN
by Sol, a different actor/provider or a preconfigured deterministic mutator.
The implementation Worker may not select the mutant after seeing the result.
Generator/seed/max-case/runtime identities are part of the evaluator digest,
and a shrunken counterexample is canonical only after replay. A property that is tautological,
duplicates production logic, or cannot detect a plausible defect remains a
diagnostic experiment.

Traceability is anchored in the accepted Product/Quality Contract rather than
freely split requirement IDs. A rubric requires a non-machine-decidable
rationale and consumes explicit Sol capacity. Traceability is canonical:

```text
Quality Contract acceptance -> requirement/invariant -> evidence class/test -> Work Packet
-> Change Artifact -> validation -> Outcome Record
```

Property testing, fuzzing, model checking and mutation testing are selected by
expected defect-class yield and full cost. A clear example test is preferred
when it discriminates the same behavior more cheaply.

## Expected result

Requirements from the Plan/PRD should become compact, reproducible Worker
instructions and independent acceptance evidence. State, concurrency,
idempotency, isolation, adapter substitution and compensation defects should be
found across far more cases than hand-picked happy paths, with seeds and
counterexamples that make repair cheap and repeatable.

Tests should reduce Sol search, Worker ambiguity, escaped defects and rework
without rewarding test volume. A failing contract should identify whether the
problem lies in the plan, implementation, adapter, state transition or test
itself.

## Consequences

Generators, shrinkers, independent oracles, mutation fixtures and traceability
require real engineering. Some properties will prove low-yield and should be
retired. Sol must own gate creation or independent verification before cheap
implementation begins. If test code is drafted mechanically, it is a separate
gate-preparation assignment and cannot be authored by the implementation Worker
of the same Work Packet. Feature delivery therefore has an up-front cost.
