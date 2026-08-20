# Optimize the model–harness combination, not prompts alone

## Context and motivation

Delegate Opus already demonstrates that an execution harness changes more than
the wording seen by a model. Claude Code workflows, effort, filesystem mode,
fan-out, web access, resume, and timeout are selected as bounded native
operations; using them well can improve quality, latency, observability, and
safety. The future Worker Orchestration product would leave similar value on
the table if Sol only improved a Luna or Flash prompt while treating Codex,
Hermes, Pi, or OpenCode as interchangeable process launchers.

The same model behind different harnesses has a different action space, context
lifecycle, skill mechanism, session lineage, tool policy, and evidence surface.
Conversely, allowing a harness to choose those behaviors implicitly can create
fallback-model, authority, compaction, or cost changes that the Worker Brief did
not authorize. The user's motivation is therefore economic as well as
functional: Sol should learn how to use the complete agent environment so that
native capabilities create accepted value rather than unused complexity or
hidden behavior.

Hermes is already installed and feature-rich, while Pi is a smaller candidate
that now documents direct OpenCode Go and DeepSeek V4 Flash support. The current
evidence is sufficient to accept a common orchestration contract, but not to
name one universal winning harness.

## Decision

Worker identity and learning are evaluated on the exact combination of model,
model release, provider/subscription route, harness, harness release, Host
Adapter, reasoning mode, capability-policy version, and material safety
boundary. A model name alone is never a comparable execution identity.

Rust owns a demand-driven **Harness Capability Manifest** backed by conformance
probes. Each capability is proven, unsupported, stale, or declared but
unproven. Only proven capabilities enter the effective capability intersection.
The manifest records what the harness can demonstrably do; it never recommends
when Sol should use a feature.

For every Worker Attempt, Sol authors one typed **Harness Invocation Plan** as a
structural part of the Worker Brief. It may select an allowlisted native
workflow or command, reasoning effort, tools, Skill Capsule activation,
subagent budget, fresh/resume/fork behavior, compaction policy, context inputs,
timeout/liveness behavior, and required receipts. The Host Adapter maps that
plan to native operations or refuses the attempt. It may narrow authority but
must never widen it, approximate an unsupported mode with a more permissive
one, or execute slash-command text produced by a model, repository, or skill.

Sol separately owns a versioned adaptive **Harness Usage Policy** describing
when a proven feature is likely to improve the non-dominated accepted
outcome/lifecycle-cost vector under ADR-0028.
Requested and effective invocation, silent degradation, compaction, resume
lineage, fallback attempts, native-feature use, and outcome are recorded so
prompt, model, harness, environment, and policy effects remain distinguishable.
Comparable evidence may improve this policy through the existing promotion
process. GEPA may later propose textual policy changes offline, but cannot alter
capability truth, allowlists, safety invariants, or live policy.

No global harness winner is selected before a bounded gate. The first Flash
gate compares Hermes, Pi, and native OpenCode where they can run the same exact
OpenCode Go model, reasoning mode, Worker Brief, Skill Capsule, and outer safety
boundary. Native Codex remains the first Luna candidate; any Pi or other Luna
route must independently prove the approved OpenAI subscription path and must
never substitute OpenCode Go. A harness can win for one task family or
invocation class without becoming the permanent product shell.

## Expected result

Sol should learn not only how to phrase a task, but how to configure the whole
execution environment for that exact Worker. Proven workflows, skills,
structured output, session behavior, or bounded fan-out should be used when
they reduce defects, Sol review, latency, or total cost, and omitted when they
add ceremony or risk. A new harness or release should become replaceable
through a manifest, adapter, probes, and new evidence cohort rather than a
rewrite of planning or learning.

The user should receive the same product promise regardless of the winning
harness: one coherent task, no hidden fallback or authority expansion,
recoverable evidence, and a better accepted result per total cost.

## Consequences

The Host Adapter surface, probes, receipts, and learning identity become more
precise. Evidence is higher-dimensional and sparse, so the product records the
full key but generalizes only after comparable evidence demonstrates which
dimensions matter. A harness or adapter release makes relevant evidence stale
until capability probes and bounded confirmation cases pass again.

The MVP does not build a universal capability ontology, a harness registry
service, or a learned harness router. Capability fields are added only when an
accepted plan needs them. Native features are not rewarded for being used;
only downstream accepted value and total cost matter. Rich harness autonomy,
mutable memory, fallback chains, extensions, subagents, and built-in safety
opinions remain disabled or bounded unless the Rust contract can prove their
effective behavior.
