# Use pinned modular subscription Host Adapters

## Context and motivation

Luna and Flash are attractive because their current quality-to-cost ratio can
make highly specified implementation and cross-review unusually efficient.
That advantage depends on exact local subscription routes, not API list prices
or an interchangeable model label. The preferred Workers will change as new
models are released, so adding one must not require a rewrite of planning,
evidence, safety, integration, or learning. A universal harness would reduce
adapter work but could silently change provider, billing, reasoning, skills, or
sandbox semantics.

## Decision

Every Worker provider connects through a versioned **Host Adapter** implementing
one Rust-owned contract for capability discovery, exact model and release
identity, reasoning configuration, subscription and billing proof, quota,
sandbox enforcement, Harness Capability Manifest and Invocation Plan,
allowlisted native operations, Skill Capsule activation, durable lifecycle,
tool events, artifacts, effective-execution/degradation evidence, and receipts.

The intended initial routes are Luna through an approved OpenAI subscription
path and Flash through an approved OpenCode Go path. Native Codex is the first
Luna harness candidate; Hermes, Pi, and native OpenCode are paired Flash
candidates under ADR-0023. Luna is not routed through OpenCode Go.
Neither route becomes active until a local compatibility probe proves the exact
available model, subscription-only billing, requested reasoning mode, relevant
quota, sandbox properties, and lifecycle behavior. Unknown state, paid API
routing, an unapproved fallback, or a model mismatch blocks dispatch.

Worker identities and routing evidence include provider, exact model release,
harness and adapter versions, reasoning configuration, and material execution
boundaries. A new model is added by supplying an adapter or a new pinned adapter
configuration plus the common conformance suite. It does not gain authority by
reusing a familiar marketing name, and evidence from an older release does not
silently transfer across a comparability boundary.

## Expected result

The product can replace Luna or Flash, add a third or sixth Worker, or change a
harness without rewriting the orchestration kernel. Sol should be able to
compare models on accepted value and total cost while every run remains
reproducible and protected from accidental API billing or fallback routing.

## Consequences

The project must maintain multiple adapters, compatibility fixtures, upgrade
probes, versioned capability manifests, and sparse combination-aware evidence.
A provider, harness, adapter, or subscription change may temporarily reduce the
Worker pool instead of degrading silently. Model names and native operations in
plans remain hypotheses until the corresponding adapter produces a current
proof. Modularity moves integration work to explicit edges; it does not make
incompatible host semantics disappear.
