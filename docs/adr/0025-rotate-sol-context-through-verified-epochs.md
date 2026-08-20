# Rotate Sol context through verified epochs while durable artifacts remain truth

## Context and motivation

Fresh, narrowly prepared Worker contexts are a central source of the product's
quality. The same context degradation can eventually affect the long-lived Sol
orchestrator: accumulated discussion, raw tool output, obsolete alternatives,
and repeated compaction can make planning and acceptance less precise. Keeping
one conversation alive forever would also make process memory the hidden
canonical state. Running two writable orchestrators concurrently would create
the opposite problem: conflicting plans, policy promotions, or integration
decisions.

The user's motivation is not merely token saving. A replacement orchestrator
must start with a small, verified working set while preserving the complete
reasoning evidence and continuing the same product authority without a split
brain.

## Decision

The Rust Run Journal, immutable artifacts, accepted policy versions, and
Evidence Archive are the canonical state. Conversation context is a cache and
may be discarded. Work is divided into **Sol Epochs**. Exactly one Sol Epoch
holds the expiring **Orchestrator Authority Lease** for planning acceptance,
policy promotion, semantic integration, and external-effect intent.

At a milestone boundary, observed context degradation, host compaction event,
resource pressure, or bounded control sample, the active Sol produces an
**Orchestrator Handoff Capsule**. It contains stable identities and a small
working set: objective, accepted Plan Artifact and policy versions, unresolved
product decisions, current lifecycle state, relevant artifacts and receipts,
rejected alternatives that still constrain the work, and the next safe action.
A cheap model may propose the prose digest, but Rust preserves all identities
and the incoming Sol verifies the capsule against canonical artifacts before
the authority lease transfers.

A second strong planner may challenge an active epoch without a write lease and
can never take over. Only a fresh Sol Epoch may become orchestrator after a
journaled handoff, source verification, and atomic lease transfer. Expiry does
not choose a successor: it creates typed `AuthorityVacant`, blocks new semantic
or effect decisions, and requires a verified Sol reattachment or explicit user
recovery action. Rust enforces vacancy but does not make product judgments.

Every unresolved product question is a first-class **Open Product Decision** in
the Run Journal. If the capsule conflicts with canonical state or omits an open
decision, takeover stops and source evidence is retrieved; the summary never
wins over canonical state.

Rotation thresholds are not guessed in advance. The MVP first supports manual
verified handoff and records context size, compaction lineage, correction rate,
forgotten constraints, retrieval, Sol effort, and downstream outcome. An
automatic adaptive trigger and mandatory backstop become promotable policy only
after those control cases expose the benefit and cost of rotation.

## Expected result

Sol should retain final authority without becoming a permanently growing chat.
A fresh epoch should recover the task quickly, make fewer context-induced
mistakes, and continue a durable run after disconnect or compaction without
losing why decisions were made. Challengers can add diversity without creating
two competing controllers.

## Consequences

The product needs authority leases, handoff schemas, replay and takeover tests,
and metrics that distinguish useful freshness from needless restart cost.
Every rotation spends verification time and may retrieve additional evidence.
Host-native compaction remains a separately proven capability; this decision
does not claim that Codex Desktop exposes a supported compactor replacement.
