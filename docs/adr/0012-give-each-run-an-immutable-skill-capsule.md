# Give each run an immutable Skill Capsule

## Context and motivation

Worker Orchestration deliberately gives Luna and Flash fresh, bounded context, but a Worker may still need an existing method such as Ponytail, a review skill, or a typography skill. Sol should be able to request that method by identity instead of spending tokens paraphrasing it into every Worker Brief. Copying every skill into every host would add irrelevant context and version drift, while one shared mutable directory would let a concurrent agent change the operating policy underneath an active run. Different harnesses also support different skill fields, tools, files, and activation mechanisms, so filesystem presence alone cannot prove safe portability.

## Decision

Every run receives an immutable, run-owned **Skill Capsule** containing only the exact skills required by its accepted assignment. The Orchestrator resolves each logical skill to an approved source and exact revision, quarantines and validates its bytes, reports its effects and host compatibility, and lets Sol reconcile the skill with the Worker Brief and authority grant before launch. It then materializes the approved content read-only and requires the Host Adapter to prove activation.

A missing, invalid, unapproved, contradictory, unsafe, or incompatible required skill blocks dispatch with a typed reason; the Worker never silently continues without it and never chooses a substitute from a global catalog. A skill may narrow but never broaden filesystem, network, credential, tool, model, or policy authority. The run receipt records source and materialized digests, compatibility, approval, activation, and the applicable Worker Brief and policy versions. Workers cannot edit an active capsule or promote their own changes; improvements return through Adjudication Records and reviewed source or policy revisions.

Agent Skills is the preferred portable authoring format. Host-specific behavior remains explicit behind versioned Host Adapters, and host-bound skills such as Delegate Opus are rejected for incompatible Worker roles rather than weakened into false portability.

## Expected result

Sol should be able to dispatch a fresh Luna or Flash Worker with a concise brief plus skill identities, while the Worker receives one coherent and reproducible instruction environment. Runs should avoid irrelevant catalog tokens, in-run policy drift, and repeated Sol paraphrase. Skills, Workers, and harnesses should become independently replaceable because exact content and activation evidence remain stable across adapters.

## Consequences

The Rust MVP needs exact source resolution, a content-addressed quarantine cache, validation and compatibility reports, read-only materialization, Host Adapter activation, and receipts. A nominal `chmod` is not a sufficient boundary when the Worker could reverse it; the harness must enforce read-only access outside Worker authority. Some structurally valid skills will correctly block on a particular host or role. Existing Rust libraries and external tools may supply edge mechanics behind conformance tests, but the Live Orchestration Kernel owns the capsule contract and dispatch decision.
