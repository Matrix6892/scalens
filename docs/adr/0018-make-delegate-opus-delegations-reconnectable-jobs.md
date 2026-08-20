# Make Delegate Opus delegations reconnectable jobs

## Context and motivation

Delegate Opus currently performs a bounded synchronous bridge call. A complex
task can continue inside Claude Code while the caller stops waiting, and the
bridge does not durably expose a complete started, heartbeat, failed, or
reconnectable-result lifecycle. Raising the hard timeout and buffering more
logs would make the wait longer without solving loss of the task handle. The
installed MCP SDK already offers progress notifications and experimental task
semantics, but Codex Desktop compatibility must be proven rather than assumed.

## Decision

Every Delegate Opus call will have a durable bridge-owned job identity written
before Claude Code starts. The observable lifecycle includes at least queued,
started, progress, heartbeat, completed, failed, cancelled, and any proven
resumable state. Stream events, stdout and stderr references, subscription and
model proofs, session and worktree identities, failure classifications, and the
final result are appended durably, including failures that never create a
worktree.

The caller can obtain status and the terminal result after reconnect and can
request explicit cancellation. MCP task-based tools and progress notifications
are the preferred transport if a compatibility spike proves Codex Desktop
negotiation and result retrieval. Otherwise the bridge exposes the same product
contract through its own job tools; the experimental protocol is not allowed to
become a single point of failure. A backward-compatible synchronous operation
may wait on a job, but the job remains the source of truth.

Timeouts become versioned liveness policy: progress and heartbeat inactivity,
an absolute bounded resource budget, and task-class latency evidence are
evaluated separately. Increasing a number is never the only recovery mechanism.
Exact `claude-opus-5`, Claude.ai Max subscription-only billing, quota, sandbox,
and Sol-owned validation continue to fail closed. Reconnect and resume never
authorize a fallback model or automatic integration.

## Expected result

Submitting a difficult Opus task should no longer feel like sending work into a
black box. The user and Sol can see that it is alive, recover its result after a
transport interruption, diagnose the exact terminal failure, and avoid paying
again for work that already completed.

## Consequences

The bridge needs durable job storage, protocol negotiation, lifecycle and
cleanup tools, progress throttling, migration from synchronous records, and
disconnect/crash tests. Some jobs will remain retained for inspection instead
of disappearing automatically. The exact timeout remains deliberately
unselected until real latency distributions exist; durability does not permit
unbounded quota or orphaned processes.
