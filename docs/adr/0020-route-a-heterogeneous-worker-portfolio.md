# Route a heterogeneous Worker portfolio instead of fixing roles

## Context and motivation

Experience with Opus planning and Sol criticism, and with Sol implementation
and Opus criticism, shows that models from different providers often expose
each other's blind spots. Luna and the current Flash release are especially
attractive because this diversity is inexpensive, but tomorrow a different set
of Workers may offer better total efficiency. Permanently assigning one model
as Builder and the other as Critic would discard useful combinations and turn a
temporary market condition into architecture.

## Decision

Worker Orchestration manages a modular **Heterogeneous Worker Portfolio**. Sol
selects a versioned Worker Portfolio Topology for each accepted plan or slice.
Allowed shapes include one Builder plus a cross-provider Peer Critic,
reciprocal role rotation, independent implementations followed by Sol
selection or synthesis, complementary slice ownership, cheap evidence gathering
before strong planning, and bounded repair or verification roles. These are
topology choices, not permanent identities.

Every material implementation still receives deterministic checks and cheap
criticism from a different Worker identity before Sol adjudication, as required
by ADR-0006. A cheap Worker may gather repository facts or candidate evidence
for planning, but the sources remain recoverable and Sol owns every planning
conclusion. No Worker or ensemble accepts its own result. The Sol–Opus FUSE
principle supplies evidence for heterogeneous value, but `FUSE` remains a Sol
reducer and is not redefined as a Worker command or swarm mode.

Initial routing uses conservative baselines plus bounded reciprocal and
parallel experiments. Comparable evidence measures accepted quality, defects
found and missed, false criticism, Sol review and repair time, latency, quota,
machine cost, and total cost per accepted result. Task-family and exact Worker
identity evidence may change roles and topology through the existing
Sol-governed promotion process. Adding more Workers is justified only by
marginal verified value, not by agent count.

Deterministic tools may prepare or compact non-authoritative evidence so models
do not spend context reproducing mechanical work. Any such adapter preserves
exit status, canonical raw evidence, and exact recovery; it cannot replace
tests, hashes, source checks, safety logs, billing or model proofs, or Sol
acceptance.

## Expected result

The product should exploit cross-provider diversity and the current low cost of
Luna and Flash without becoming dependent on either role assignment. Over time
it should learn which combination, order, and degree of parallelism produces
the best accepted result for each comparable task family, and replace Workers
when a new release offers better total efficiency.

## Consequences

Heterogeneous review and controlled exploration add calls, latency, telemetry,
and routing complexity. Some exploratory assignments will be less efficient
than the later learned policy. Evidence becomes invalid or weaker when a model
release, harness, reasoning mode, or safety boundary changes. Cross-provider
agreement is not proof, and disagreement is not automatically valuable; Sol and
objective gates remain the authority.
