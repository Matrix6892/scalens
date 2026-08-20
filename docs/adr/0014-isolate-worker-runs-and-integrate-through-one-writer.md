# Isolate every Worker run and integrate through one trusted writer

## Context and motivation

The product is expected to run many inexpensive Luna and Flash Workers in
parallel, potentially using ten of each as a stress target. Linked worktrees
separate directories but still share writable Git administration, refs, hooks,
locks, remotes, and cleanup authority. A full clone for every dispatch isolates
those failures but repeats source, dependency, and setup cost. The user should
not have to supervise dirty working trees, branches, merge order, or ordinary
conflict repair merely because the product uses parallel agents.

## Decision

Every Worker Orchestration run begins with one immutable **Run Baseline** made
from the permitted current source state without stashing, committing, resetting,
or switching the user's checkout. Each dispatch receives a private **Worker
Workspace** with independent writable source and repository administration. A
Worker never shares writable Git state with another Worker, the Integration
Queue, or the user's checkout.

The Orchestrator captures each result as an immutable **Change Artifact** bound
to its baseline and evidence rather than trusting Worker-authored commits.
Accepted artifacts advance through one Sol-owned, single-writer **Integration
Queue** into versioned last-known-good Integration Epochs. Ordinary mechanical
conflicts and regressions enter bounded automated repair and revalidation; a
genuine contradiction in product intent goes to Sol and, only when Sol cannot
resolve it from accepted intent, to the user.

Workspace storage remains a replaceable backend behind Rust-owned snapshot,
lease, artifact, integration, and receipt contracts. Ephemeral Sandbox receives
a compatibility spike before the project implements its own copy-on-write or
layered workspace backend. It may be adopted only if it preserves the complete
contract; otherwise its mechanisms and fixtures remain references.

## Expected result

Parallel Worker failures should remain local, the user's current work should
remain untouched, and accepted changes should converge into one coherent tested
candidate without races between agents. Shared immutable inputs and a measured
workspace backend should make that isolation materially cheaper than rebuilding
twenty unrelated environments.

## Consequences

The MVP needs a Snapshotter, Workspace Broker, leases, immutable artifacts,
resource controls, a serialized integration state machine, recovery, and safe
garbage collection. Workspace startup, storage, cache behavior, and the
single-writer queue add cost and can limit throughput. Those costs must be
measured; the `10 Luna + 10 Flash` target is not a default concurrency setting.

Linked worktrees remain useful for trusted controller operations inside a
private run mirror, but never serve as the sole boundary for an untrusted
Worker. Full independent clones remain the correctness baseline and fallback
when a more efficient backend cannot prove equivalent isolation.
