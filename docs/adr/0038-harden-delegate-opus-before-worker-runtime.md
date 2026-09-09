# Harden Delegate Opus before Worker Orchestration runtime

> Implementation update, 2026-09-09: the TypeScript bridge described below is
> historical. Commit `4a489bf` moved the executable control plane to Rust;
> the [Scalens wave](../product/scalens-wave-20260909.md) implements bounded
> durable subscription jobs. This preserves the decision's recovery intent
> without claiming the broader H00/H1 roadmap is complete.

## Context and motivation

The first strong-planner/challenger module already exists, but a complex Opus
call can outlive the synchronous caller. A larger timeout helped one long audit
finish, yet does not let a disconnected client recover the same result. Building
the larger Worker runtime while its planning/challenge dependency still behaves
like a black box would reproduce the very lost-session problem the product is
intended to solve.

The Product Owner explicitly chose early hardening. They also kept a full Rust
rewrite value-gated: reliability is needed now, whereas rewriting working
subscription, billing and sandbox enforcement before evidence justifies it may
consume budget without improving the product.

## Decision

Complete the Delegate Opus transport evidence gate and a bounded durable-job
hardening slice **before** Worker Orchestration's local application/session
slice or Worker runtime implementation.

The existing bridge first receives durable job ID, status, progress,
heartbeat, logs, terminal result, cancellation and reconnect/retrieval behavior.
Timeout becomes a liveness policy with inactivity and absolute resource bounds,
not one large duration. The implementation preserves exact `claude-opus-5`,
Claude.ai Max subscription-only billing, quota, sandbox, worktree and Sol
authority invariants. Longer synchronous waiting alone does not close the gate.

Durability also has a data contract. The bridge stores only the minimum local
job state and bounded result/log artifacts needed for reconnect, with content
class, byte accounting, redaction, integrity, visible location/usage and an
explicit user cleanup path. Credentials, OAuth material and redundant raw
prompts are forbidden. An unretrieved terminal result is not silently expired;
when the bounded store is full, new work fails closed or asks for reviewed
cleanup. Exact long-term retention remains a later Product Owner decision.

The current TypeScript bridge may be hardened in place because this decision is
about reliability and sequencing. A shared Rust substrate or full rewrite
requires a later Convergence Candidate with parity, lifecycle value, upstream
maintenance and rollback evidence.

## Expected result

Long planning and challenge work remains observable and recoverable before the
larger product depends on it. Users and Sol should stop resubmitting expensive
work merely because a client disconnected, and failures should identify whether
the job, transport, Claude session or local bridge actually failed.

## Consequences

The Worker Orchestration build starts later by one bounded hardening slice, but
it begins on a proven durable planning path. Existing-bridge tests, storage,
migration, redaction, size-accounting and cleanup work are required. This choice
does not end planning-only mode or authorize current runtime edits;
implementation still needs an explicit scope release from the Product Owner.
