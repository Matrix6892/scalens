# Separate worker orchestration from Delegate Opus

## Context and motivation

Delegate Opus already provides bounded planning, critique, and independent opinion through Sol and Opus, but it is only one planning-side module. The desired product must also turn accepted plans into highly specified assignments for inexpensive coding Workers, verify their work, and learn how to brief and critique each Worker more effectively. Rewriting Delegate Opus at the same time would couple two distinct products, delay the worker-efficiency experiment, and risk mature subscription and safety guards before the new orchestration value is proven.

## Decision

Worker Orchestration will be built first as a separate Rust-based product capability. Delegate Opus remains the existing planning and critique module and receives only critical reliability fixes; a coordinated Rust redesign of Delegate Opus is deferred to a later phase.

## Expected result

The team can validate cheap-worker orchestration and adaptive briefing without destabilizing the existing Opus path. Planning and worker execution gain a clean product boundary, while a future Delegate Opus rewrite can be evaluated on its own evidence rather than becoming a prerequisite for the MVP.

## Consequences

The project temporarily maintains two product surfaces and must keep their
adapter boundary explicit. Critical Delegate Opus observability and durability
gaps may be fixed before a rewrite, but Worker runtime concepts must not leak
into the bridge merely to avoid creating the separate Rust kernel. A future
rewrite requires its own parity corpus and value case.
