# Evolutionary planning and execution slicing

**Status:** supporting research; mandatory Sol-owned planning accepted in [ADR-0013](../adr/0013-require-sol-owned-adaptive-planning-before-execution.md), worker-aware evolutionary planning and adaptive topology accepted in [ADR-0019](../adr/0019-make-planning-worker-aware-and-evolutionary.md)
**Evidence snapshot:** 2026-08-04

## 1. Product decision and scope

Worker Orchestration is not only a cheaper way to run code agents. Its leverage
comes from moving architecture, specification, decomposition, and acceptance
into a strong planning layer, then giving Luna or Flash work that is narrow
enough to execute well in fresh context. Planning is therefore a required
product stage, not an optional prompt preface.

ADR-0013 accepts the invariant that every implementation run begins with one
versioned Plan Artifact owned by Sol and ends with evidence about how that plan
performed downstream. This research defines the product behavior, reusable
ideas, Rust MVP boundary, and safeguards that let planning evolve without
turning it into hardcoded model folklore or an ever-growing ceremony.

ADR-0019 accepts adaptive additional planners and makes the planning input and
Plan Artifact explicitly aware of the Workers that will execute it. Delegate
Opus remains one optional planning, independent-opinion, or challenge module
behind the same Sol authority; the decision does not rewrite it.

## 2. Product problem and jobs to be done

A cheap Worker can write a large amount of code, but it is a poor place to
discover an unclear product decision, invent repository boundaries, or decide
what “done” means. Giving the Worker a vague objective merely moves expensive
reasoning into rework. Giving it a giant speculative plan creates a different
failure: the Worker spends context following details that never mattered, and
Sol pays to maintain planning theatre.

The product must guarantee that planning happened while continuously learning
how little planning is sufficient for each kind of work and Worker. The unit
of improvement is not “a nicer plan.” It is a plan that produces more accepted
downstream value for less total cost, delay, clarification, rework, and risk.

### Jobs to be done

| Actor | Job | Successful outcome |
| --- | --- | --- |
| Product owner | “Before implementation starts, make the product decision and delivery path understandable without asking me to read an engineering screenplay.” | One accepted outcome, visible trade-offs, and bounded slices; no hidden design decision is delegated to a cheap Worker. |
| Sol as planning owner | “Turn intent and repository evidence into the smallest plan that can be safely dispatched.” | Sol accepts one coherent Plan Artifact, rejects unresolved conflicts, and can explain why every material slice exists. |
| Optional strong planner | “Contribute a fresh architecture or challenge only where diversity is likely to change the result.” | The contribution has a distinct information role; Sol accepts or rejects it without losing ownership. |
| Fresh Worker | “Give me one achievable result with enough language- and repository-specific detail to implement it correctly.” | The Worker receives one immutable brief, required skills, boundaries, tests, anti-goals, and no need to infer priorities. |
| Sol as adjudicator | “Tell whether failure came from planning, execution, criticism, validation, or environment.” | Evidence remains attributable, and one bad run does not become a permanent prompt rule. |
| Product maintainer | “Improve planning from repeated outcomes without adding process forever.” | Candidate changes are scoped, measured on comparable evidence, shadowed, promoted or rejected, and reversible. |

### Accepted product promise

> No implementation begins without one Sol-accepted Plan Artifact. The plan is
> only as detailed as needed to make its Execution Slices unambiguous and
> independently verifiable. Every completed run teaches the planning policy,
> but no single run can rewrite it.

## 3. Mandatory planning pipeline

```mermaid
flowchart TD
    A["User task and product intent"] --> B["Planning Intent Builder"]
    W["Worker Portfolio capabilities and evidence"] --> B
    B --> C["Mandatory Planning Gate"]
    C --> D["Sol baseline plan"]
    D --> E{"Planner Topology policy"}
    E -->|"No extra pass"| G["Sol accepts Plan Artifact"]
    E -->|"Independent plan or challenge"| F["Additional strong planner"]
    F --> G
    G --> H["Deterministic plan checks"]
    H --> I["Worker-aware vertical Execution Slices"]
    I --> J["Worker Brief + Skill Capsule"]
    J --> K["Selected Luna, Flash, or later Worker"]
    K --> L["Tests + heterogeneous cheap peer critique"]
    L --> M["Sol adjudicates and integrates"]
    M --> N["Planning Evaluation Record"]
    N --> O["Comparable evidence and Planning Memory"]
    O --> P["ACE/GEPA-inspired offline candidates"]
    P --> Q["Shadow evaluation and regression checks"]
    Q --> R{"Sol promotion gate"}
    R -->|"Promote"| B
    R -->|"Reject or retain evidence"| O
```

The stages have separate authority:

- models may propose architecture, plan changes, critique, and lessons;
- deterministic code owns identities, hashes, graph checks, coverage links,
  state transitions, and immutable receipts;
- Sol alone accepts the plan, resolves disagreement, accepts Worker output,
  and promotes planning policy;
- Luna and Flash execute and cheaply criticize, but never make their own work
  or planning guidance authoritative;
- offline laboratories search for candidates but never sit in the live path.

If the Planning Gate cannot produce one coherent accepted artifact, dispatch
does not begin. “Let the Worker figure it out” is not a fallback.

## 4. Minimum-sufficient Plan Artifact

The product should enforce semantic completeness, not one giant template. A
simple localized change may need a short plan with one slice. A risky Rust
refactor may need ownership boundaries, compatibility decisions, migration
order, and several slices. Plan size is an outcome of the task, not a quality
metric.

### Core contract

| Group | Required meaning |
| --- | --- |
| Identity | Plan ID, immutable version, task identity, Sol acceptance, source snapshot or repository fingerprint, and policy versions. |
| Intent | One outcome, user-visible or system-visible value, scope, and material anti-goals. |
| Evidence | Repository findings, external facts, assumptions, and unresolved uncertainty, each with a recoverable source boundary. |
| Decisions | Architecture or product choices already made, alternatives rejected when the trade-off matters, and conditions that require replan. |
| Acceptance | Observable checks proving the outcome, including deterministic tests where possible and a frozen Sol-owned rubric where not. |
| Delivery graph | Execution Slices, dependency edges, acceptance coverage, predicted write and output ownership, Integration Epoch strategy, required Skill Capsules, and dispatch prerequisites. |
| Efficiency | Expected expensive-model stages, Worker route, material cost or latency risks, and any intentionally deferred work. |

A field belongs in the plan only if it helps one of four things: select a
direction, make a slice dispatchable, prove acceptance, or decide when to
replan. Repository facts already available through an exact reference should
be linked rather than copied. Full implementation code, speculative extension
points, and exhaustive future-proofing are normally evidence of planning
bloat, not completeness.

### Deterministic checks

Before slicing or dispatch, Rust-owned checks should prove that:

1. one Plan Artifact version has explicit Sol acceptance;
2. its source, policy, and acceptance identities are stable and traceable;
3. no unresolved product, policy, skill, or authority conflict remains;
4. every required acceptance condition is covered by at least one slice or a
   named integration gate;
5. the slice dependency graph is acyclic and all prerequisites exist;
6. every dispatchable slice has an owner, predicted write and output sets,
   boundaries, checks, evidence output, and immutable brief identity;
7. predicted write and output collisions are either ordered by a dependency or
   explicitly returned to Sol instead of being called independent;
8. every dispatchable slice is bound to one immutable source or Integration
   Epoch and cannot choose its own base;
9. a required skill can be resolved through the Skill Capsule contract before
   the corresponding Worker starts;
10. a superseded plan version cannot silently change an in-flight Worker run.

These checks do not prove that the architecture is wise. Sol remains
responsible for coherence, proportionality, ambiguity, and whether the plan
contains enough information for the selected Worker.

### Replanning semantics

A plan is living at the project level but immutable at the run boundary. New
evidence may cause Sol to accept a new version, cancel undispatched slices, or
replace their dependency and acceptance links. An in-flight Worker keeps the
exact Worker Brief, Skill Capsule, source boundary, Integration Epoch, and Plan
Artifact version with which it started. Its result is adjudicated against that
receipt, not a moving target.

This prevents the two common forms of drift: a Worker observing instructions
that changed mid-task, and a later planner retroactively making a failed slice
look compliant.

## 5. Execution Slices

An Execution Slice is a delivery outcome, not a paragraph-sized prompt and not
an arbitrary number of tokens. Prefer a small vertical path that changes
behavior and can be independently tested over horizontal tasks such as “make
all types,” “then make all services,” and “then add all tests.” A horizontal
slice is allowed when it is itself independently valuable or is a proven
technical prerequisite; the plan must say why.

### Slice contract

| Field | Purpose |
| --- | --- |
| Outcome | One observable result stated from the consumer or system boundary. |
| Source boundary | Exact plan version, Run Baseline or Integration Epoch, relevant files or symbols, and facts the Worker may rely on. |
| Ownership | Predicted files, modules, generated outputs, behavior, and scarce resources the Worker may change or reserve, plus areas it must not modify. |
| Dependencies | Accepted predecessor Change Artifacts, their Integration Epoch, and the integration assumptions they establish. |
| Constraints and anti-goals | Safety invariants, compatibility requirements, prohibited shortcuts, and intentionally excluded work. |
| Worker route | Selected Luna or Flash identity, Execution Harness and Host Adapter versions, active Worker policy, and why the route fits. |
| Skill requirements | Logical skill identities and arguments resolved through one immutable Skill Capsule. |
| Acceptance | Tests or frozen criteria the Worker can run, plus Sol-owned integration checks the Worker cannot alter. |
| Evidence output | Diff or artifact identity, commands, raw test results, assumptions, failures, and unresolved work. |
| Replan triggers | Discoveries that exceed the slice's authority and must return to Sol instead of being improvised. |

The Orchestrator composes this into one Worker Brief. The Worker never receives
several policy fragments and guesses precedence. If baseline policy,
task-family guidance, Repository Context, plan, or a skill conflict, dispatch
waits for Sol to reconcile them.

### Conditional Rust Work Pack

Rust is a high-leverage place for planner specialization because a cheap model
can produce plausible code while missing ownership, async, error, or unsafe
boundaries. A Rust Work Pack may add:

- exact target files, modules, traits, functions, and public API compatibility;
- ownership, borrowing, lifetime, Send/Sync, async cancellation, and locking
  expectations where they matter;
- error taxonomy, propagation and recovery behavior, and forbidden panics;
- allowed crates, feature flags, MSRV, unsafe policy, and APIs that must remain
  unchanged;
- deterministic tests, property or concurrency cases, format, lint, audit,
  and integration commands;
- known traps, anti-goals, and the smallest useful skill set.

The pack is conditional. Adding every Rust concern to every brief would drown
the Worker and teach the system nothing about which detail helped. Planning
Evaluation Records should show which fields prevented failures, which were
ignored, and which were costly noise for each `Worker identity × Task Family`
cohort.

## 6. Evaluate plans by downstream work

The planner's prose quality, confidence, length, and self-score are not product
metrics. The Planning Evaluation Record joins the plan, all slice runs, tests,
peer criticism, Sol adjudication, integration, and cost into one traceable
outcome.

### Outcome signals

| Signal | What it reveals |
| --- | --- |
| Accepted behavior and test results | Whether the planned outcome was actually delivered. |
| Clarifications and blocks | Missing decisions, inaccessible sources, or over-tight boundaries. |
| Rework and defects | Requirements or risks the plan failed to expose, or execution failures despite adequate guidance. |
| Critic precision and recall | Whether cheap criticism found real defects, invented noise, or missed what Sol later found. |
| Slice independence | Predicted versus actual write/output sets, false-independent pairs, merge or test-only conflicts, duplicate work, and invalid dependency assumptions. |
| Replan count and reason | Useful adaptation versus preventable uncertainty or premature dispatch. |
| Unused plan material | Tasks, abstractions, documents, options, and tokens that never contributed to acceptance. |
| Latency and total cost | Planner, Worker, critic, validation, rework, and integration cost together—not model price in isolation. |
| User correction or rollback | Product misunderstanding that technical tests alone could not detect. |

Evaluation must preserve attribution uncertainty. A failed run may reveal a
bad plan, a Worker policy problem, an environment failure, a defective test,
or several interacting causes. Sol records supported and unresolved causes;
the system must not optimize a planner prompt against a mislabeled failure.

The objective is accepted downstream value per total cost and time under the
safety invariants. No fixed scalar weighting is chosen before baseline
variance is observed. Planning bloat is nevertheless always visible as a
penalty: unused stages, slices, prose, artifacts, and model calls still consume
cost even when the code succeeds.

## 7. Evolution without cargo cult

### Evidence loop

Every run creates a Planning Evaluation Record. It does not immediately edit
the plan skill. Batch Learning Reviews group only genuinely comparable runs:
the same planner or topology boundary, Worker identity, Task Family,
acceptance shape, and compatible environment. They may propose:

- a baseline planning lesson that transfers across task families;
- a Task-Family planning overlay;
- a Worker-specific slice or Rust Work Pack adjustment;
- a Planner Topology change for a particular cohort;
- a new, split, merged, or retired Task Family;
- removal or simplification of guidance that adds no downstream value.

Every Candidate Lesson includes its supporting record IDs, applicability,
counterexample or disconfirming condition, expected effect, and rollback path.
Helpful and harmful observations remain visible. A candidate is evaluated on
held-out or later comparable runs and promoted only by Sol. Model identity
changes invalidate or narrow comparability instead of inheriting folklore from
an old release.

### ACE-shaped Planning Memory

ACE provides the most directly useful memory pattern: Generator → Reflector →
Curator, addressable playbook bullets, incremental delta updates, helpful and
harmful counters, deduplication, merge, and pruning. These ideas protect
against context collapse and brevity bias better than repeatedly rewriting one
summary.

Worker Orchestration should adopt the behavior, not ACE's online authority.
The Reflector may turn traces into candidate evidence and the Curator may
propose add, revise, merge, restore, or retire deltas. The Rust-owned Policy
Working Set, Evidence Digests, and Evidence Archive preserve identities and
provenance. No curator writes the active planning policy; every live delta
passes shadow evaluation and the Sol Promotion Gate.

ACE can later run as a second pinned offline Python experiment next to GEPA.
It is not required for the Rust MVP because the important live invariants are
the delta schema, counters, provenance, reversibility, and promotion boundary.

### GEPA and workflow search

GEPA is useful for searching textual planning policies, prompts,
configurations, and Planner Topologies from traces plus actionable feedback.
Its winner remains a Shadow Policy Candidate. It never becomes the live
planner, calls an unapproved paid provider, changes a safety invariant, or
activates itself. The accepted Python sidecar boundary and mandatory
promotion-or-rejection lifecycle from ADR-0003 apply unchanged.

AFlow, ADAS, and EvoAgentX demonstrate broader workflow or agent-architecture
search. They are valuable laboratories for generating topology candidates and
failure cases, but too broad to own production planning. Agent Lightning's
trace and resource model is another useful reference; its RL and training
stack is beyond the MVP and unnecessary until supervised evidence shows a
specific need.

### Product-owned compaction

Planning memory should be compacted before it enters a model context. A cheaper
model such as Luna or Flash may propose an Evidence Digest containing the
objective, plan version, repository findings, slices, files changed, commands
and tests, failures, decisions, and unresolved work. Deterministic Rust code
preserves record identities, provenance links, hashes, and the recoverable
archive; Sol approves any digest that would affect live policy.

This is the useful part of compaction token arbitrage for the MVP. Worker
Orchestration should not assume it can intercept or replace Codex Desktop's
own internal context compactor; that is host behavior and may not expose a
supported hook. Cost claims must also be measured under the actual
subscription or provider route rather than copied from API list prices. The
product can reliably control its own artifacts and prompts, so it should start
there and keep host-level compaction as a later adapter capability.

## 8. Reuse matrix

| Project or pattern | Strong reusable idea | Gap for this product | Disposition |
| --- | --- | --- | --- |
| [Hermes Agent](https://github.com/NousResearch/hermes-agent), locally audited at `339d96868` | Triage into specify/decompose; complete child bodies for fresh context; dependency DAG; atomic graph creation; cycle detection; routing from agent descriptions; parent resume; Worker → verifier → synthesizer topology. | The decomposer is one-shot: it does not evaluate plans against downstream execution or evolve planning policy. | Reuse as behavior, fixtures, and a replaceable harness. Keep graph truth and learning in Rust. |
| Hermes `plan` skill / Superpowers lineage | Explicit plans, small steps, exact files, tests, and verification discipline. | Fixed 2–5-minute steps, full code in plans, and frequent commits can create severe planning bloat for capable Workers. | Use as a stress-test reference, not the default plan template. Preserve outcomes and evidence, not microstep ritual. |
| [Hermes Agent Self-Evolution](https://github.com/NousResearch/hermes-agent-self-evolution) | DSPy + GEPA, traces, holdout intent, constraints, and PR-based promotion are close to the desired laboratory shape. | The audited v0.1 has material enforcement gaps: skill-body validation shape is inconsistent, the claimed optimized skill text is not clearly a real DSPy parameter, the test flag does not establish a test-suite gate, fitness relies on keyword overlap, splits are not reproducible, GEPA failure silently falls back, and default routes use paid APIs. | Use fixtures, failure cases, and architecture ideas only. Do not depend on it or treat its benchmark/promotion claims as gates. |
| Phase-based research/plan/check workflow | Research → plan → checker → revision; requirement coverage; explicit acceptance and verification. | Fixed loops can become ceremony, and current phase completion does not itself learn which planning choices improved execution. | Borrow the artifact boundaries, checker role, and coverage discipline. Feed downstream outcomes into our own policy loop. |
| [GitHub Spec Kit](https://github.com/github/spec-kit) | Specify, clarify, plan, tasks, analyze, and traceability between requirements and delivery. | Heavy artifact surface; task patterns can become horizontal foundation phases, and tests are not always a non-negotiable product promise. | Reuse traceability and contradiction checks, not the full workflow or template set. |
| [OpenSpec](https://github.com/Fission-AI/OpenSpec) | Lightweight proposal/spec/design/tasks artifacts that remain revisable as understanding changes. | A mutable document cannot be the instruction identity of an active Worker. | Borrow revisability at project level; freeze an accepted version at every dispatch boundary. |
| [Aider architect/editor](https://github.com/Aider-AI/aider) | Strong architect separates reasoning from a cheaper editing model. | It does not provide adaptive plan evaluation, skill delivery, peer critique, or Sol-governed promotion. | Treat as evidence for the planner/Worker role split, not an orchestration dependency. |
| [ACE](https://github.com/ace-agent/ace) and [paper](https://arxiv.org/abs/2510.04618) | Generator → Reflector → Curator; incremental playbook deltas; helpful/harmful counters; deduplication and pruning. | Online curation could mutate live guidance without our authority and comparability gates. | Port memory semantics into Rust; optionally evaluate ACE offline next to GEPA. |
| [GEPA](https://github.com/gepa-ai/gepa) | Reflective prompt, configuration, and agent-architecture search from traces and actionable side information. | Optimizer fitness is not product authority; Python does not belong in the live path. | Keep the accepted pinned offline laboratory; import only versioned candidates through the Sol gate. |
| [AFlow](https://github.com/FoundationAgents/AFlow), [ADAS](https://github.com/ShengranHu/ADAS), [EvoAgentX](https://github.com/EvoAgentX/EvoAgentX) | Search over workflows, operator composition, and agent structures. | Broad search spaces are costly, easier to game, and difficult to attribute with small MVP evidence. | Use as laboratory references after stable traces exist; no production dependency. |
| [Agent Lightning](https://github.com/microsoft/agent-lightning) | Agent-agnostic trace/resource separation and learning-oriented observability. | RL/training machinery is much heavier than prompt, memory, and topology candidates require. | Borrow trace questions; defer training infrastructure until measured need. |

The reuse principle is consistent with ADR-0011: adopt mature edge behavior and
code where contracts fit, but keep planning authority, artifact identity,
evaluation, and policy promotion inside the product boundary.

Post-MVP upstream porting should become a deliberately difficult Task Family
for evaluating planning and Worker Orchestration, not a vanity benchmark. Its
Plan Artifact must bind exact upstream revisions and licenses, freeze parity
and improvement criteria before implementation, budget implementation plus
ongoing upstream maintenance, and distinguish source-behavior defects from
port defects. A multi-project synthesis is successful only when differential
tests preserve the selected strengths and downstream evidence shows a coherent
Rust component is better per total lifecycle cost than the adapters it would
replace.

## 9. Rust MVP boundary

Start as one cohesive Rust package. Do not create one service or crate per
artifact. Candidate modules are responsibilities, not a commitment to a public
crate graph:

| Module | Live responsibility |
| --- | --- |
| `planning::artifact` | Versioned Plan Artifact schema, canonical serialization, digests, acceptance identity, supersession, and source links. |
| `planning::gate` | Mandatory state transition, conflict state, deterministic completeness and traceability checks, and dispatch refusal. |
| `planning::slices` | Slice contract, acceptance coverage, dependency graph, cycle checks, predicted write/output ownership, Integration Epoch binding, collision checks, and immutable Worker Brief input. |
| `planning::evaluation` | Planning Evaluation Record, plan-to-run attribution links, cost and outcome signals, and replay/export. |
| `planning::memory` | Addressable lessons, counters, evidence digests, archive links, candidate deltas, restore and retirement semantics. |
| `planning::policy` | Versioned baseline and Task-Family planning guidance, Planner Topology reference, shadow state, regression result, and Sol promotion receipt. |
| `laboratory` protocol | Frozen dataset export and candidate import for pinned GEPA, optional ACE, or later workflow-search sidecars. No Python in the live process. |

Planner and Worker model calls remain behind Execution Harness and Host Adapter
boundaries. Delegate Opus stays a separate planning-side module. The Rust
kernel does not implement a foundation model, generic agent framework, prompt
optimizer, IDE, or its own test framework.

### MVP delivery sequence

1. **Artifact and gate spike:** create fixtures for a concise one-slice plan, a
   Rust multi-slice plan, a cycle, missing acceptance coverage, a superseded
   plan, and a planning-bloat case. Prove deterministic rejection without
   launching any model.
2. **Planning and slice MVP:** accept a Sol-authored Plan Artifact, validate and
   freeze it, create Worker Brief inputs and Skill Capsule requirements, and
   prevent dispatch without their exact identities.
3. **Closed execution loop:** attach Luna/Flash results, tests, peer critique,
   Sol adjudication, integration, and cost to one Planning Evaluation Record.
4. **Memory candidates:** add addressable evidence deltas, comparable-cohort
   queries, shadow state, rollback, and the Sol Promotion Gate. Begin with
   manual Sol candidates before optimizing candidate generation.
5. **Offline laboratory:** export frozen evidence to pinned GEPA and optional
   ACE experiments only after enough comparable traces exist. Require a bounded
   decision for every candidate so “shadow” cannot become permanent limbo.

### MVP acceptance checks

1. No Worker dispatch can exist without an accepted Plan Artifact digest.
2. A concise valid one-slice plan passes; the gate does not reward document
   length or force architecture sections with no task relevance.
3. Missing acceptance coverage, unresolved conflicts, cycles, missing
   prerequisites, or an unactivatable required skill block dispatch with typed
   reasons.
4. Every Worker receipt identifies one immutable plan version, slice, brief,
   policy, Run Baseline or Integration Epoch, source boundary, and Skill
   Capsule.
5. Replanning creates a new version and cannot mutate an in-flight receipt.
6. Every integrated or rejected slice contributes to one Planning Evaluation
   Record with raw validator evidence and Sol's attribution judgment.
7. One failed run may create a candidate observation but cannot change live
   planning or Worker policy.
8. A laboratory candidate cannot write active state and eventually receives a
   recorded Sol promotion or rejection decision.
9. Removing unused planning detail can score as an improvement when accepted
   behavior, risk, and downstream effort remain equal or better.
10. A Rust Work Pack is attached only when the plan records why its additional
    detail is useful for that slice and Worker route.
11. Every completed slice records predicted versus actual write/output
    ownership and whether Git or tests exposed false independence, so future
    planning can improve slice boundaries instead of normalizing repair work.

No numeric slice size, council frequency, promotion sample size, or maintenance
interval is invented in the MVP plan. The first working route records baseline
variance; later policy versions can choose bounded values with evidence.

## 10. Principal risks and controls

| Risk | Control |
| --- | --- |
| Planning theatre | Minimum-sufficient rule plus explicit cost for unused stages, slices, artifacts, and tokens. |
| Overfitting to one failure | Comparable cohorts, candidate status, counterexamples, held-out/later evaluation, and Sol promotion. |
| Hardcoded model folklore | Bind evidence to exact model and harness identity; retire or re-evaluate guidance on release changes. |
| Optimizer gaming | Downstream tests, adjudication, regressions, latency, and total cost outrank keyword overlap or model self-score. |
| Context collapse during compaction | Addressable deltas, helpful/harmful counters, recoverable Evidence Archive, and restore audits. |
| Always-on expensive council | Planner Topology has an explicit marginal-value objective and separate cost telemetry. |
| Cheap critic teaches bad lessons | Sol verifies the Builder and critic independently; false positives and missed defects improve the Critic Policy rather than becoming truth. |
| Mutable plan reaches active Worker | Immutable per-dispatch plan, brief, source, policy, and capsule digests. |
| Framework becomes the product | Rust contracts and conformance fixtures keep Hermes, GEPA, ACE, and later tools replaceable. |

## 11. Decision outcome

The mandatory Planning Gate and Sol ownership are accepted in ADR-0013. The
Planner Topology alternatives considered were:

| Option | Product experience | Consequence |
| --- | --- | --- |
| **Always only Sol** | Every task receives one strong plan with predictable latency. | Simplest and cheapest strong-model path, but it gives up useful de-anchoring on tasks where a second planner would change the architecture. |
| **Always use a multi-model planning council** | Every plan receives several strong opinions before work starts. | Maximum routine diversity, but high cost and latency; disagreement and synthesis can become planning theatre even on straightforward work. |
| **Mandatory Sol plan plus adaptive additional planners** | Every task is planned by Sol; an independent planner or challenger is added only where evidence predicts enough marginal value. | Best fit for the total-efficiency objective and the recommended option. It requires versioned routing evidence and must preserve a simple Sol-only route when extra planning has not earned its cost. |

The third option is accepted in ADR-0019. The same ADR extends the choice beyond
model count: a Planning Intent Builder strengthens an incomplete user request,
the plan applies current Luna/Flash or later Worker evidence before slicing,
and downstream acceptance improves planning prompts and policies through
comparable evidence and bounded offline GEPA candidates.

## Sources

- [Hermes Agent](https://github.com/NousResearch/hermes-agent)
- [Hermes Agent Self-Evolution](https://github.com/NousResearch/hermes-agent-self-evolution)
- [Superpowers](https://github.com/obra/superpowers)
- [GitHub Spec Kit](https://github.com/github/spec-kit)
- [OpenSpec](https://github.com/Fission-AI/OpenSpec)
- [Aider](https://github.com/Aider-AI/aider)
- [ACE](https://github.com/ace-agent/ace)
- [ACE paper](https://arxiv.org/abs/2510.04618)
- [GEPA](https://github.com/gepa-ai/gepa)
- [DSPy](https://github.com/stanfordnlp/dspy)
- [AFlow](https://github.com/FoundationAgents/AFlow)
- [ADAS](https://github.com/ShengranHu/ADAS)
- [EvoAgentX](https://github.com/EvoAgentX/EvoAgentX)
- [Agent Lightning](https://github.com/microsoft/agent-lightning)
