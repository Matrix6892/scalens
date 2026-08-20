# Persist every orchestration run in an embedded Rust journal

## Context and motivation

Long model calls, parallel Workers, tests, criticism, and integration can
outlive one client connection. A network disconnect, application restart, or
controller crash must not turn running work into an unknown process or make a
completed result disappear. Keeping everything in memory and increasing
timeouts is cheap to implement but makes recovery unreliable. Temporal,
Restate, and Gas City contain mature durability ideas, but adopting a distributed
runtime in the MVP would add services and authority far beyond a local
subscription-oriented product.

## Decision

The Rust Live Orchestration Kernel owns an append-only embedded **Run Journal**
and explicit durable state machines for planning, dispatch, Worker execution,
criticism, Sol adjudication, integration, publication, cancellation, and
cleanup. A durable run identity is written before an external process starts.
State transitions are idempotent and bind leases, heartbeats, progress,
attempts, raw evidence references, policy and artifact identities, terminal
outcomes, and the reason for every retry or refusal.

A client disconnect does not cancel a run. On restart, the controller
reconciles the journal with process, workspace, lease, and artifact state,
resumes only operations proven idempotent or reconnectable, and otherwise
records an attributable failure for Sol. Cancellation is an explicit state
transition. Acceptance still requires deterministic checks, Peer Critic
evidence, and Sol adjudication; a process exit or a recovered artifact cannot
accept itself.

The MVP uses an embedded Rust journal and local content-addressed artifacts.
The durable-store boundary remains replaceable. An external backend such as
Temporal or Restate is considered only when measured multi-host scale or
reliability requirements exceed the embedded design. Gas City lifecycle and
reconciliation behavior supply conformance cases rather than product authority.

## Expected result

Users and Sol can always answer what started, what is still alive, what
completed, what failed, where the evidence is, and what action is safe next.
Disconnects and restarts should waste less model work, and parallel orchestration
should recover without duplicating accepted effects.

## Consequences

The MVP pays for schema evolution, crash injection, replay tests, storage,
idempotency design, reconciliation, and conservative garbage collection. The
embedded backend initially favors reliable local execution over distributed
scale. Archived evidence and unfinished runs occupy disk until a trusted
retention policy proves they can be removed. Recovery may correctly stop a run
whose external state cannot be proven rather than guessing that it is safe.
