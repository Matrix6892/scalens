# Adapt the execution safety envelope without learning away protection

## Context and motivation

Cheap Workers need enforced limits because prompts and command deny lists cannot
contain mistakes. A strict initial sandbox can also be wrong: a required source
file may be unreadable, a legitimate compiler may be blocked, or a liveness
timeout may expire while useful work is progressing. Treating every such event
as an attack makes the product safe but inefficient; responding by broadly
weakening the sandbox makes it smooth but unsafe. The user wants the system to
notice recurring obstacles and remove unnecessary friction without letting a
Worker teach the system to bypass a boundary it dislikes.

## Decision

Every Worker runs inside a per-run **Execution Safety Envelope** derived from
the accepted slice and intersected across the Plan Artifact, Worker Brief,
active policy, Skill Capsule, Host Adapter, and immutable product invariants.
The effective envelope covers filesystem, processes, tools, network,
credentials, resources, time, and consequential external effects. Unknown or
unproven enforcement fails closed.

Every denial, timeout, missing capability, sandbox-start failure, inaccessible
required input, resource exhaustion, and attempted effect produces a typed
**Safety Friction Record**. It binds the event to the run, requested capability,
task need, enforcing layer, raw evidence, progress and heartbeat state,
downstream outcome, retry cost, and whether the operation was actually required
for acceptance. Sol distinguishes at least four causes: correct containment,
over-broad policy, defective Host Adapter or environment, and a plan or slice
that asked the wrong Worker to do the work.

Workers and cheap critics may classify friction and propose the smallest scoped
change, but cannot activate it. Comparable recurring evidence may propose a
versioned capability, adapter, resource, timeout, planning, or routing candidate.
Sol may promote it only after hostile conformance probes and regression checks
show that required work becomes possible without widening unrelated authority.
One blocked run never becomes a permanent allow rule. Credentials, external
publication, primary-workspace protection, Sol authority, and other immutable
invariants cannot be learned away.

When a needed capability cannot be granted safely, the system replans, splits
the work, changes Worker or Host Adapter, supplies an approved deterministic
tool, or escalates to Sol instead of bypassing the boundary. Liveness uses
observable progress, heartbeat, and bounded task budgets rather than one opaque
wall-clock timeout.

## Expected result

The initial policy may be conservative, but repeated legitimate work should
become smoother: fewer unnecessary denials, fewer false timeouts, less Sol
rework, and better Worker selection. Real boundary violations should remain
contained and more diagnosable. Safety and efficiency improve from the same
evidence rather than becoming competing goals.

## Consequences

The product pays for structured enforcement telemetry, raw evidence retention,
friction adjudication, hostile probes, and versioned policy changes. Some safe
work will initially be refused, and a proposed relaxation may be rejected even
when that costs time. Friction rate alone cannot be optimized: a system that
silently permits everything has low friction and no safety. The governing metric
is the non-dominated accepted outcome/lifecycle-cost vector under unchanged
protection and consequence boundaries, as formalized by ADR-0028.
