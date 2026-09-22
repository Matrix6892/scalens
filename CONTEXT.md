# Agent Orchestration

**Root model update (2026-09-05):** [IA-0004](docs/product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

This context describes how frontier planners and coding workers collaborate without merging planning, execution, and acceptance into one opaque agent role.

## Language

### Codebase design vocabulary

These words describe code shape. They do not rename established Scalens product
artifacts below.

**Module**:
Anything with one caller-visible Interface and a hidden Implementation, from a
function or class to a package or tier-spanning slice.
_Avoid_: Component, service, unit when only code shape is meant

**Interface**:
Everything a caller must know to use a Module correctly: types, invariants,
ordering, error modes, required configuration and relevant performance limits.
_Avoid_: Signature or API when the wider caller contract is meant

**Implementation**:
The code and internal choices hidden behind a Module's Interface.
_Avoid_: Adapter when replaceability at a Seam is not the topic

**Seam**:
The place where behavior can be changed or substituted without editing its
caller. Say Seam for replaceable behavior, Bounded Context for a domain-language
and invariant boundary, and trust boundary for a security or validation
crossing.
_Avoid_: Boundary without naming which kind

**Adapter**:
A concrete role that satisfies an Interface at a Seam. One Adapter is only a
hypothetical Seam; a production plus test Adapter or two real implementations
make variation observable.
_Avoid_: Generic synonym for Module or Implementation

**Depth**:
The useful behavior callers can exercise per unit of Interface they must learn.
A deep Module hides substantial behavior behind a small Interface.
_Avoid_: Implementation line count as a depth score

**Leverage**:
The repeated value callers and tests receive from Module Depth: one learned
Interface pays back across multiple uses.
_Avoid_: Capability count without a caller benefit

**Locality**:
Change, knowledge, defects and verification concentrated in one Module instead
of repeated across its callers.
_Avoid_: Physical co-location without concentrated responsibility

### Product and runtime vocabulary

**Scalens subscription bridge** (legacy name: **Delegate Opus**):
The existing bounded planning, critique, and independent-opinion module for collaboration between Root and Opus. It is not the worker execution system.
_Avoid_: Agent Factory, worker runner

**Worker Orchestration**:
The separate product capability that turns an accepted plan into bounded worker assignments and carries them through evidence-based acceptance and improvement.
_Avoid_: Delegate Opus, model fusion

**Project**:
The stable local product/evidence namespace that may have one or more repository locators and many Workstreams, Runs and Sessions. A filesystem folder helps discovery but is not canonical identity.
_Avoid_: Current working directory, one chat, global memory

**Workstream / Intent**:
A durable line of product purpose inside one Project. It owns one primary accepted or exploratory intent and groups related Runs/Sessions without using a mutable title as a key.
_Avoid_: Session group name, branch, task-family policy

**Session Record**:
The Rust-owned normalized identity and lifecycle view of one exact provider/harness conversation, bound to Project, optional accepted Workstream/Run, native locator, typed lineage, execution/preservation state, liveness, usage and raw-history handle. Legacy discovery may use `workstream = unassigned` and `closure = missing`; neither value authorizes automatic intent merging.
_Avoid_: Transcript, terminal pane, title, accepted project memory

**Material Session**:
A Session whose continuation, archive or deletion may affect an accepted decision, unresolved obligation, active job, artifact, worktree or external effect. `closure = missing` means materiality or sole-knowledge loss is unknown, not absent.
_Avoid_: Long transcript, every imported chat, model self-declaration

**Session Closure Receipt**:
The Root-reviewed handoff from a completed or abandoned Session: goal, outcome, accepted decisions, rejected alternatives, unresolved work, dependencies, artifacts/effects and next safe action, with raw-history provenance.
_Avoid_: Auto-summary as truth, process exit, archive flag

**Project Memory View**:
The minimum relevant accepted artifacts, decisions, unresolved obligations and Session Closure Receipts retrieved for a fresh context. Raw transcript snippets are included only through an explicit provenance-bound query.
_Avoid_: All project transcripts, vector store as authority, self-curated memory

**Session Deletion Plan**:
The frozen preview and authorization for `forget_from_registry`, `move_to_system_trash`, or `provider_delete`, including native descendants, live jobs/processes, worktrees, effects, recorded knowledge dependencies, unknown raw-content risk, preserved/discarded owners and expected residual state.
_Avoid_: Delete button passthrough, archive, provider recursive remove

**Raw History Ownership**:
The explicit archive policy for immutable transcript bytes: either a local Evidence Store snapshot with storage/privacy cost or a provider reference with visible availability risk. A registry handle alone is not provider-independent preservation.
_Avoid_: Assuming archive copied bytes, mutable transcript rewrite, hidden provider dependency

**Session Source Adapter**:
A replaceable Rust boundary over ACP, an exact native protocol or a bounded parser that reports each discover/read/lifecycle operation as proven, unsupported or unknown and returns effective receipts.
_Avoid_: Canonical registry, silent file fallback, harness authority

**Product Alignment**:
The versioned Product Owner-accepted statement of the product intent that must exist before technical planning. It binds the useful customer/user outcome, proposed and excluded behavior, plausible end-to-end operation or distribution, representative scenarios/states/exceptions, observable done, material conflicts, decision authority, and unresolved Understanding Debt.
Its first acceptance surface is a plain-language Decision Card and relevant Terminology Debt must be closed. Acceptance comes from a digest-bound external Product Owner recognition receipt; the Alignment artifact cannot accept itself. Before the runtime journal exists, the cited durable Product Owner task transcript supplies that external provenance rather than a receipt generated by the document itself.
_Avoid_: Prompt paraphrase, technical plan, friendly approval

**Intent Demonstration**:
Root's concrete authored submission of how it understands the product: for whom and why, what it will and will not build, why the full chain can work, how it behaves, what done looks like, and what remains unknown. Root presents this before asking the Product Owner to respond.
_Avoid_: “Did I understand correctly?”, user prompt restatement, solution slogan

**Decision Card**:
The plain-language first acceptance surface for one consequential choice: useful outcome, what will and will not happen, the one current choice, Root's recommendation and reason, consequence if wrong, and cheapest next evidence. Technical detail remains a separate expandable or specialist-verification view.
_Avoid_: Executive summary after a jargon-heavy proposal, glossary, full technical appendix

**Comprehension Handshake**:
The deliberate Product Owner correction, choice, or accepted unknown made after an Intent Demonstration, an open question such as “What did I miss?”, and one consequential disconfirmation. Generic assent, praise, emoji, silence, or continued conversation cannot create its receipt.
The response proves recognition of a scenario or consequence rather than recall of terminology. An accepted unknown records the consequence if wrong and who owns the next evidence; the first artifact may carry the contrast but cannot replace the Product Owner response.
_Avoid_: Yes button, terminology exam, literal three-confirmation ritual, mandatory long interview

**Understanding Debt**:
A versioned unresolved product interpretation with competing meanings, consequence if wrong, affected outcomes/contracts/effects, resolution owner, evidence, and state. Relevant open debt blocks planning; unrelated future uncertainty remains visible without blocking the current scope.
_Avoid_: Generic backlog item, implementation uncertainty, hidden assumption

**Terminology Debt**:
A decision-bearing term or phrase not yet translated into observable behavior, cost, constraint, or scenario in the user's language. It blocks only the affected consequential choice until translated or proven irrelevant; a synonym, glossary link, or generic assent does not close it.
_Avoid_: Count of technical words, ban on precise terminology, user vocabulary test

**Comprehension Evidence Ladder**:
The ordered options Root uses to obtain the cheapest sufficient recognition evidence: plain explanation, contrasting scenarios, reversible artifact/fake/preview, confirmation after observation, and a separate stop before a difficult-to-reverse effect. Not every rung is mandatory.
_Avoid_: Fixed seven-step ceremony, universal risk score, maximum caution by default

**Intent Amendment**:
The immutable successor record for a material change to accepted Product Alignment, linking motivation, changed outcomes/behavior/scenarios, affected plans/contracts/effects, preserved or invalidated work, compensation, cost, and a new external Product Owner handshake receipt.
_Avoid_: In-place plan edit, prompt append, retroactive history rewrite

**Planner**:
A frontier model responsible for architecture, task specification, or critique without owning routine code implementation.
_Avoid_: Worker, builder

**Mandatory Planning Gate**:
The boundary that prevents implementation dispatch until current Product Alignment is accepted, Root has accepted one versioned Plan Artifact, every Work Packet is author-independently verifiable, and deterministic plan checks pass. The artifacts may be concise, but they may not be absent or implicit.
_Avoid_: Planning ceremony, optional design note

**Plan Artifact**:
Root's immutable, accepted version of the minimum-sufficient implementation plan, including the outcome, boundaries, acceptance evidence, material uncertainty, and Execution Slice graph needed for dispatch.
_Avoid_: Conversation transcript, speculative design document

**Domain Context Map**:
The versioned map of genuine language, invariant, consistency, trust, lifecycle, and ownership boundaries across Planning, Execution, Verification, Delivery, and Improvement, with their published relationships. It is a logical modular-monolith map until evidence justifies a physical crate or service boundary.
_Avoid_: Directory tree, crate-per-layer plan, organization chart

**Context Manifest**:
The immutable contract surface for one Domain Context at one source epoch, including its language version, owned concepts, module-to-contract/invariant map, public contracts, allowed dependencies, authoritative tests, and architecture-fitness policy.
_Avoid_: Full module source, README summary, global dependency inventory

**Invariant Catalog**:
The versioned set of requirement-linked behavioral and state properties owned or published by a Domain Context, each with scope, severity, and an authoritative validation path.
_Avoid_: Generic best-practice checklist, test-name list, model brainstorm

**Contract/Test Portfolio**:
The traceable mapping from frozen Quality Contract criteria and invariants to the cheapest sufficient discriminating example, consumer-contract, property, state-machine, architecture-fitness, effect, or justified frozen-rubric checks.
_Avoid_: Test count target, one universal TDD template

**GateBundle**:
The Root-owned content-addressed acceptance package containing gate provenance, tests/evaluator, helpers, fixtures, snapshots, runner/build configuration, environment, property generator/seed/runtime/flake bounds, baseline read-set closure, and RED/final-validation receipts. The current implementation Worker cannot author it, and final validation runs outside the Worker Workspace.
_Avoid_: Test file alone, Worker-owned test run, mutable project fixture

**Context Capsule**:
The immutable, digest-bound, minimum-sufficient set of mapped contracts, invariants, explicit gate-only/not-relevant exclusions, test handles, allowed source, dependency views, repository facts, and Skill Capsules assembled for one Work Packet. Its coverage and cumulative request budgets are explicit; whole-repository or salami access is not a fallback.
_Avoid_: Skill Capsule, conversation dump, smallest possible prompt

**Context Request**:
A typed Worker request naming the smallest missing artifact or surface, blocked acceptance ID, and insufficiency. Its frozen policy limits request count, distinct surfaces, and cumulative addenda; Rust may supply only preauthorized exact public contracts, while exhaustion or any other request goes to Root for rebrief, replan, or stronger actor.
_Avoid_: Repository browsing permission, many small unbounded requests, vague request for more context

**Architecture Fitness Record**:
The source- and Change-Artifact-bound result of deterministic dependency, contract compatibility, ownership, traceability, adapter-conformance, and gate-integrity checks. Size and token measures remain diagnostics rather than standalone acceptance.
_Avoid_: Style review, architecture model score, folder naming lint alone

**Context Friction Record**:
Provenance-bound evidence that a run needed unexpected context, crossed a boundary, encountered an unclear contract or missing invariant, received unused context, or paid for an abstraction without observable isolation value.
_Avoid_: Automatic allow rule, immediate refactor instruction, Worker complaint

**Boundary Evolution Candidate**:
A Root-reviewed hypothesis for splitting, merging, strengthening, weakening, or removing a context boundary or contract, with recurring evidence, expected reliability/context benefit, migration and maintenance cost, tests, counterexample, finite evaluation, and rollback.
_Avoid_: Agent refactor suggestion, permanent DDD rule, optimizer-applied architecture

**Agent-Native Project Baseline**:
The source-epoch-bound evidence vector for either the Worker Orchestration control plane or one target project, covering sufficient context, executable truth, change surface, agent execution ergonomics, containment/delivery, avoidable human interruption, recurring failure evidence, unknowns, and staleness without reducing them to one readiness score. Its Audit Scope Manifest freezes sampled task families/surfaces, exclusions and selection method; a change-surface receipt proves incremental validity at a later source epoch.
_Avoid_: AI-readiness grade, architecture prescription, whole-repository prompt

**Audit Scope Manifest**:
The frozen reason, task families, source surfaces, exclusions, unknowns, sampling method, review/resource budget and staleness condition that bound one Agent-Native Project Baseline and prevent easy-sample or repository-wide audit gaming.
_Avoid_: Repository inventory, best-practice checklist, implicit sample

**Baseline Validity Receipt**:
The deterministic comparison between a baseline's verified source epoch and the requested source epoch, identifying changed surfaces and proving either existing scope coverage, a bounded affected-dimension delta, or staleness without rerunning a broad audit.
_Avoid_: Trusting an old score, automatic full rescan, model freshness claim

**Leverage Candidate**:
A Root-reviewed proposal linking observed run or repository evidence to one agent-strength hypothesis and one reversible internal or target-project delta, with a separate upstream mechanism strategy (`reuse | adapt | build_thin | not_applicable`), unchanged Quality Contract, counterfactual, expected downstream outcome, complete lifecycle cost, gate/holdout, finite decision boundary, eventual terminal lifecycle verdict, and rollback or removal path.
_Avoid_: Framework recommendation, automatic refactor, lesson after one error

**Leverage Portfolio**:
The bounded project- and audit-scope-specific view of Leverage Candidates. It has a Root-review/time/resource budget and ends either with candidates whose lifecycle outcome is `keep | narrow | merge | remove | defer | reject`, or with evidence-backed `no_change` plus a reopening condition; it is not another policy or event store.
_Avoid_: Feature backlog, universal best-practice checklist, framework catalog

**Delivery Route Portfolio**:
The small bounded set of complete alternative ways Root may compare for delivering one accepted Plan Artifact, including Worker topology, harnesses, context, Execution Cells, resources, validation, integration, and effects.
_Avoid_: Competing product plans, model leaderboard, mandatory route swarm

**Delivery Route Candidate**:
One complete proposed path for delivering the already accepted Plan Artifact and Slice DAG, with explicit resource, quota, latency, failure, and authority consequences.
_Avoid_: Alternative product intent, one model call, uncosted topology

**Route Feasibility Gate**:
The deterministic Rust boundary that recomputes and rejects a Delivery Route Candidate which current capability, quota, resources, safety, dependencies, or authority cannot execute before Worker spend.
_Avoid_: Authorization, learned quality ranker, model-authored budget claim

**Adaptive Planning Policy**:
Root-governed, evidence-backed guidance for constructing, challenging, checking, and slicing plans. It improves only from comparable downstream outcomes and changes independently of immutable planning invariants.
_Avoid_: Self-scoring planner prompt, automatic workflow search winner

**Planner Topology**:
The policy-controlled choice of which additional planners or challengers, if any, contribute before Root accepts a Plan Artifact. It never changes Root's planning ownership.
_Avoid_: Always-on model council, Worker swarm

**Planning Intent Builder**:
The Root-owned, versioned step that strengthens an incomplete user planning request with accepted product decisions, repository evidence, and Worker execution needs without inventing product intent.
_Avoid_: Prompt improver with product authority, automatic requirements generator

**Execution Slice**:
A bounded, preferably vertical outcome from an accepted Plan Artifact that has explicit dependencies, ownership, anti-goals, acceptance checks, and evidence, and can become one independently verifiable Worker Brief.
_Avoid_: Layer-only task, arbitrary token-sized chunk

**Run Baseline**:
The immutable permitted source state from which one Worker Orchestration run begins, including selected local changes without modifying the user's checkout.
_Avoid_: User branch, mutable working tree

**Worker Workspace**:
A private run-owned execution environment for one Worker dispatch, with source and writable repository state isolated from the user, other Workers, and integration authority.
_Avoid_: Shared linked worktree, user checkout

**Agent Shell**:
The smallest isolated host boundary that runs one exact model harness and approved subscription transport while exposing no direct repository, arbitrary tool, or deployment authority.
_Avoid_: Worker Workspace, trusted host process

**Shell Containment Profile**:
The proven filesystem, provider-only network, credential-broker, process, evidence-redaction, and tool-broker boundary applied to one Agent Shell independently of its Execution Cell.
_Avoid_: Execution Cell tier, inherited user environment, provider credential in Worker tools

**Execution Cell**:
The replaceable process-, VM-backed-container-, or machine-level environment that executes brokered file, process, build, and test operations over one Worker Workspace without provider or external-effect credentials.
_Avoid_: Harness label, linked worktree, VM always

**Execution Safety Envelope**:
The effective per-run intersection of filesystem, process, tool, network, credential, resource, time, Skill Capsule, and consequence authority enforced outside the Worker.
_Avoid_: Prompt guardrail, sandbox label

**Safety Friction Record**:
Typed evidence that a denial, timeout, missing capability, resource limit, or environment boundary impeded a run, including whether the operation was actually required and the smallest safe improvement candidate.
_Avoid_: Automatic allow rule, Worker complaint

**Worker Lease**:
The expiring exclusive assignment that binds one Worker, Execution Slice, Worker Workspace, resource budget, and idempotent result handoff.
_Avoid_: Background process, permanent reservation

**Change Artifact**:
The immutable Orchestrator-captured result of one Worker execution, bound to its source and evidence independently of any commit the Worker claims as complete.
_Avoid_: Worker branch, self-reported completion

**Material Work**:
Any Worker-authored Change Artifact eligible for the Integration Queue, any artifact used to promote live policy, or any operation capable of an external effect. It always requires authoritative tests, a real heterogeneous Critic, and Root adjudication.
_Avoid_: Prose risk label, optional review mode, fixture result

**Fixture-Only Attempt**:
A disposable adapter or conformance run that may substitute a scripted Critic before the second provider exists but is technically ineligible for integration, publication, external effects, or policy/economic promotion evidence.
_Avoid_: Material work exception, accepted product change, cheap comparison arm

**Integration Epoch**:
One immutable last-known-good integrated source state produced from an ordered prefix of accepted Change Artifacts.
_Avoid_: Shared mutable branch, latest Worker result

**Integration Queue**:
The single-writer, Root-owned boundary that advances Integration Epochs only after accepted Change Artifacts merge and pass their required checks.
_Avoid_: Worker merge race, branch free-for-all

**Conflict Artifact**:
The immutable evidence that a Change Artifact could not advance an Integration Epoch because of a merge conflict, regression, or unresolved semantic collision.
_Avoid_: Merge prompt, discarded failure log

**Integration Candidate**:
The tested, provenance-complete source result produced after accepted Worker changes are integrated and reconciled with an explicit latest source state.
_Avoid_: Automatically published branch, live Worker workspace

**Git Autopilot**:
The default user experience in which deterministic Rust and Root absorb Git, publication, and proven-compensable preview or deployment mechanics, including commit, push, PR, merge, verification, and compensation, without per-action technical confirmation.
_Avoid_: Worker-controlled Git, confirmation maze, hidden unlimited authority

**Autopilot Authority Profile**:
The visible, versioned project policy that grants the trusted Root/Rust control plane default target-bound Git, PR, merge, and reversible-deployment actions while keeping Workers, credentials, non-compensable effects, and permanent invariants outside that authority.
_Avoid_: Worker permission, global yes flag, secret autonomy

**Effect Chain**:
The ordered, durable set of accepted external effects and their dependencies, preconditions, idempotency keys, verification results, compensation operations, and residual consequences.
_Avoid_: Shell history, model narrative, implied rollback

**Effect Receipt**:
Canonical evidence binding one applied or compensated action to its authority-profile version, exact artifact and target, observed before/after state, verification, and remaining external consequences.
_Avoid_: Success message, Worker claim

**Compensation Operation**:
The predeclared action that restores a verified operational state after an external effect, such as a revert commit, closed or superseded PR, checked merge revert, or deployment rollback; it does not pretend external history was erased.
_Avoid_: Blind reset, fictional undo

**Rust Work Pack**:
Conditional Rust-specific detail attached to an Execution Slice when it materially helps the selected Worker, such as target files and symbols, ownership or async boundaries, permitted crates and APIs, error behavior, and tests.
_Avoid_: Full implementation written by the Planner, mandatory language checklist

**Planning Evaluation Record**:
The traceable comparison between a Plan Artifact and its downstream execution, including success, clarification, blockage, rework, defects, integration conflicts, unused planning, latency, tokens, and total cost.
_Avoid_: Planner self-score, prose quality rating

**Worker**:
A coding agent that executes one bounded, highly specified assignment and returns implementation evidence for independent acceptance.
_Avoid_: Planner, final reviewer

**Peer Critic**:
A worker model reviewing work produced by the other worker model and proposing evidence-backed defects and candidate lessons. Its findings are advisory until Root adjudicates them.
_Avoid_: Final reviewer, teacher

**Adaptive Worker Policy**:
Root-governed, evidence-backed guidance for selecting, briefing, and reviewing a particular worker and for improving its peer critic. It changes independently of the orchestration kernel.
_Avoid_: Self-modifying skill, model training

**Candidate Lesson**:
A scoped hypothesis derived from an observed run, including supporting evidence, applicability, and a counterexample. It does not guide future work as established policy until Root promotes it using comparable evidence.
_Avoid_: Rule, permanent instruction

**Established Lesson**:
A candidate lesson that Root has promoted after comparable evidence shows recurring benefit. It remains versioned and can be retired when models or evidence change.
_Avoid_: Universal truth, hardcoded workaround

**Policy Laboratory**:
An offline experimental capability that evaluates alternative Adaptive Worker Policies against frozen evidence and produces candidates without controlling live work.
_Avoid_: Production orchestrator, self-modifying runtime

**Shadow Policy Candidate**:
A versioned Adaptive Worker Policy alternative evaluated outside live Worker Orchestration until a bounded promotion decision accepts or rejects it.
_Avoid_: Active policy, permanent experiment

**Active Worker Policy**:
The versioned Adaptive Worker Policy that Root has approved for use by Worker Orchestration after independent evaluation.
_Avoid_: Optimizer winner, automatically deployed policy

**Promotion Gate**:
The evidence-based boundary that ends a shadow experiment and lets Root either activate or reject its policy candidate after checking effectiveness, regressions, and total cost.
_Avoid_: Automatic rollout, fixed request count

**Worker Baseline Policy**:
The general Adaptive Worker Policy for one worker identity across task families, containing only guidance supported beyond a narrow repository or task subtype.
_Avoid_: Universal agent prompt, task specification

**Task Family**:
A group of tasks with comparable success checks and failure surfaces, allowing evidence to support transferable guidance rather than merely sharing a label or repository.
_Avoid_: Topic tag, repository, vaguely similar work

**Task Family Proposal**:
An evidence-backed suggestion to create, split, merge, or retire a Task Family. It explains how comparability and downstream learning would change and has no effect until Root approves it.
_Avoid_: Automatic clustering result, active taxonomy change

**Task-Family Overlay**:
Evidence-backed specialization of a Worker Baseline Policy for tasks that share an acceptance shape and recurring failure modes.
_Avoid_: Repository rule, one-off prompt

**Repository Context**:
Repository-local facts, constraints, commands, and conventions supplied to a Worker without treating them as generally transferable worker guidance.
_Avoid_: Global lesson, task-family policy

**Comparable Cohort**:
Runs for the same worker identity and task family under compatible acceptance and execution boundaries, used to evaluate a policy candidate without requiring one repository to define the general policy.
_Avoid_: All worker history, single-repository sample

**Orchestrator**:
The Root-owned role that turns an accepted plan into one clear Worker Brief, resolves policy conflicts, selects the Worker, and retains final acceptance authority.
_Avoid_: Worker, Peer Critic, optimizer

**Worker Brief**:
The single unambiguous assignment a Worker receives after applicable policy and repository knowledge have been reconciled, including the objective, boundaries, and acceptance criteria.
_Avoid_: Prompt bundle, competing instructions

**Work Packet**:
The immutable dispatch unit binding one accepted Alignment plus its external receipt, Plan/Slice/Brief, exact context/model/harness/cell/skills, declared Worker authority, an author-independent Acceptance Oracle, finite time/resource/cost budget, maximum blast radius, rollback or compensation, evidence provenance requirements, and a typed stop for unexpected human or product dependency.
_Avoid_: Prompt alone, task ticket, open-ended autonomous job

**Acceptance Oracle**:
The frozen evaluator or Root-owned rubric that can decide the Work Packet's declared outcome inside the bounded Attempt without requiring the author of the Brief to reinterpret it. Final semantic acceptance after the Attempt remains Root-owned.
_Avoid_: Author intuition, Worker self-report, test count

**Verification Debt**:
Completed agent work that has not yet passed its authoritative validation, heterogeneous criticism where required, and Root adjudication. It consumes acceptance capacity and receives backpressure; it is not usable product inventory.
_Avoid_: Implementation backlog, harmless queue length, accepted work

**Briefing Conflict**:
An unresolved contradiction in the guidance needed for a Worker Brief that blocks dispatch until the Orchestrator decides it.
_Avoid_: Worker discretion, last-write-wins

**Builder**:
The Worker assigned to implement the current Worker Brief; Luna or Flash may take this role for a particular run.
_Avoid_: Planner, final reviewer

**Critic Policy**:
Worker-specific guidance for producing evidence-backed criticism of another Worker's result, improved from Root's adjudication without granting the critic acceptance authority.
_Avoid_: Independent objective, final-review policy

**Adjudication Record**:
Root's evidence-backed assessment of both the Builder result and the Peer Critic's findings, including accepted, rejected, and missed defects plus candidate improvements to briefing and criticism.
_Avoid_: Critic verdict, automatic acceptance

**Aligned Improvement Loop**:
The single-direction learning cycle that uses Adjudication Records to improve Builder briefing and Peer Critic performance toward the same system objective.
_Avoid_: Agents teaching themselves, competing agent goals

**Recurring Pattern**:
An evidence-backed success or failure pattern observed across a Comparable Cohort and strong enough to justify a Candidate Lesson rather than another isolated observation.
_Avoid_: Repeated wording, single anecdote

**Batch Learning Review**:
A periodic Root-governed synthesis of Adjudication Records that identifies recurring patterns and proposes scoped Candidate Lessons without promoting them automatically.
_Avoid_: Lesson per run, automatic policy update

**Policy Maintenance Review**:
A bounded audit of accumulated learning material that compacts evidence, proposes Task Family changes, identifies duplicate or stale lessons, and leaves every policy-affecting action for Root to approve. Its trigger must correspond to useful accumulated work and include a backstop against indefinite postponement.
_Avoid_: Calendar ceremony, automatic deletion, automatic policy rewrite

**Maintenance Debt**:
Accumulated evidence or policy state that has not received the review needed to support safe compaction, grouping, retirement, or promotion. It is measured by relevant unreviewed work and unresolved signals rather than raw global run count alone.
_Avoid_: Total event count, storage size alone

**Maintenance Yield**:
The verified benefit of a Policy Maintenance Review relative to its total cost, including accepted policy or family changes, retired stale guidance, detected regressions, and traceable compaction. A review that proposes changes which Root rejects does not count those proposals as yield.
_Avoid_: Number of generated suggestions, optimizer self-score

**Maintenance Backstop**:
The maximum relevant-run count or elapsed time for which a full Policy Maintenance Review may be deferred. Crossing either bound forces a review even when the adaptive trigger predicts low yield.
_Avoid_: Ordinary fixed cadence, indefinitely renewable deferral

**Policy Memory**:
The traceable body of active guidance, compacted evidence, and archived source material from which Worker and Critic policies can be evaluated and improved.
_Avoid_: Conversation history, self-modifying prompt

**Policy Working Set**:
The smallest current portion of Policy Memory needed for live Worker Orchestration, including applicable established guidance and unresolved candidates under review.
_Avoid_: Complete history, permanent context

**Evidence Digest**:
A compact conclusion that preserves stable references to the Adjudication Records and artifacts supporting it, so the source can be recovered and re-evaluated.
_Avoid_: Untraceable summary, established lesson

**Evidence Archive**:
The recoverable, namespace-bound source evidence kept outside normal model context after it leaves the Policy Working Set. The MVP backend is local, single-user, and project-scoped; archival does not imply deletion, global visibility, or irrelevance.
_Avoid_: Trash, active policy

**Evidence Store**:
The Rust-owned storage-neutral contract for authorized append, exact retrieval, query, manifest export, dependency-aware deletion, retention, compaction, and optional storage encryption while preserving canonical logical artifact identity.
_Avoid_: Local path API, cloud service assumption, backend-owned authorization

**Evidence Namespace**:
The explicit deployment, tenant/owner, project, and policy scope attached to every archived or derived evidence artifact so local storage can later move to an authorized encrypted team backend without changing artifact meaning.
_Avoid_: Filesystem directory as identity, implicit global archive, automatic cross-project learning

**Access Context**:
The principal, deployment, granted namespaces, and purpose supplied to every EvidenceStore operation. The local MVP uses one constant principal and a namespace check while preserving the authorization seam for a future team adapter.
_Avoid_: Account system in H1, namespace without actor, storage backend self-authorization

**Quality Contract**:
The immutable pre-spend statement derived from the accepted plan, product baseline, and any stricter applicable Task Family floor, covering user outcome, acceptance criteria, authoritative validation, baseline heterogeneous criticism, Root adjudication, severity boundary, and safety/authority/durability floors. Every arm of one mechanism comparison shares its digest; a relaxation yields unknown and cannot support promotion.
_Avoid_: Model quality score, mutable evaluator, cheapest-pass threshold

**Product Quality Baseline**:
The versioned Root-owned minimum product guarantees from which every Quality Contract is derived. Weakening or deleting a prior guarantee requires an explicit ProductBaselineRelaxation with motivation, authority, affected criteria, and expected result; it starts a new cohort and cannot manufacture an efficiency win.
_Avoid_: Hidden default, mutable pre-freeze floor, permanent ban on legitimate scope change

**Cost Ledger**:
The provenance-complete record of planning, Worker, Critic, Root review, Verification Debt wait/expiry, subscription opportunity, latency, machine and sandbox resources, retries, rework, integration, effects, rollback/failure, and amortized maintenance cost for one outcome or mechanism comparison.
_Avoid_: API token price alone, call count, estimated savings claim

**Outcome Record**:
The evidence of accepted scope, first-pass acceptance, completed-but-unvalidated Verification Debt, escaped defects, rework, rollback, user technical intervention, and time to a verified usable result under one Quality Contract, including its observation window, provisional/closed state, late-defect links, and adjudication-bias mode.
_Avoid_: Lines generated, findings emitted, tests counted, model self-score

**Mechanism Value Record**:
A scoped comparison binding one optional planner, Worker topology, Critic policy, harness feature, skill, evidence adapter, sandbox tier, optimizer, or router to its baseline, causal hypothesis, complete marginal cost, outcome delta, uncertainty, counterevidence, decision, and release expiry.
_Avoid_: Feature adoption note, benchmark headline, permanent global winner

**Marginal Value Gate**:
The Root-adjudicated evidence boundary that keeps, narrows, removes, or promotes an optional mechanism only when its attributable accepted product value exceeds its complete additional lifecycle cost without weakening a Quality Contract or invariant.
_Avoid_: Cost-cutting gate, optimizer self-promotion, universal quality/cost score

**Architecture Return**:
The evidence-backed change in accepted reliability and total change/context surface attributable to one boundary, abstraction, contract, or test portfolio after accounting for context retrieval, rework, Root effort, API/compile/migration cost, and maintenance under the same Quality Contract.
_Avoid_: Tokens saved, abstraction count, test count, Clean Architecture compliance score

**Ledger Comparison**:
The typed comparison `dominates | dominated | unknown | sol_trade` over declared relevant outcome and lifecycle-cost dimensions. Unknown relevant evidence stays unknown, while a trade requires Root to record the decisive dimension.
_Avoid_: Hidden weighted score, price ratio, treating missing cost as zero

**Economics Review**:
A bounded review of Mechanism Value Records, maintenance cost, outcome drift, and unused complexity that must end in a keep, narrow, remove, or finite-experiment decision and can simplify the product as well as add policy.
_Avoid_: Cost dashboard, fixed ceremony, proposal-count yield

**Adjudication Capacity Record**:
The bounded semantic/review capacity and backlog of one Root Epoch, including frozen-rubric and non-preauthorized Context Request decisions, per-artifact/per-finding demand, wait state, batch setup, and handoff pressure. It is both a feasibility resource and a lifecycle cost; batching never removes individual Root verdicts.
_Avoid_: Unlimited reviewer, Critic acceptance, aggregate batch approval

**Live Orchestration Kernel**:
The smallest Rust-owned production boundary that enforces Worker Brief, dispatch, evidence, policy-version, promotion, and acceptance invariants while leaving model execution and offline optimization replaceable.
_Avoid_: Complete agent framework, embedded laboratory

**Execution Harness**:
A replaceable external shell that launches a selected model and exposes its native commands/workflows, tools, skills, session/context lifecycle, filesystem boundary, and subscription route under a Host Adapter. It executes a Worker Brief and typed Harness Invocation Plan but does not own acceptance or adaptive policy.
_Avoid_: Orchestrator, source of truth

**Host Adapter**:
The versioned boundary that translates a validated Harness Invocation Plan into one Execution Harness, refuses unsupported or authority-widening mappings, and reports observable capabilities and effective execution without granting the harness policy authority.
_Avoid_: Model-specific business logic, permanent harness dependency

**Harness Capability Manifest**:
The Rust-owned, demand-driven record of proven, unsupported, declared-unproven, or stale native capabilities for one exact provider/model/harness/adapter/safety combination, backed by conformance receipts.
_Avoid_: README feature list, recommendation policy, universal capability ontology

**Harness Invocation Plan**:
The single Root-authored typed selection of exact model/reasoning, allowlisted native operation, tools, Skill Capsule activation, session/context/compaction behavior, subagent budget, liveness, authority, and required receipts for one Worker Attempt.
_Avoid_: Slash command in prompt text, harness self-configuration

**Harness Usage Policy**:
The versioned Root-owned adaptive guidance for when a proven native harness capability is expected to improve the non-dominated accepted outcome/lifecycle-cost vector for a comparable model, task family, and execution boundary.
_Avoid_: Capability truth, native-feature usage target, global harness winner

**Harness Degradation Event**:
Typed evidence that requested and effective invocation differed through refusal, unsupported behavior, fallback attempt, silent downgrade, compaction, changed session lineage, or another material harness action.
_Avoid_: Worker narrative, ignored warning

**Run Journal**:
The append-only Rust-owned record of durable orchestration state, leases, heartbeats, attempts, artifacts, decisions, and terminal outcomes used for replay and crash reconciliation.
_Avoid_: Process memory, prose handoff

**Root Epoch** (legacy term: **Sol Epoch**):
One bounded orchestrator context holding the exclusive Orchestrator Authority Lease while canonical state remains in Rust artifacts and the Run Journal.
_Avoid_: Permanent Root conversation, independent competing orchestrator

**Orchestrator Authority Lease**:
The expiring exclusive right of one Root Epoch to accept plans, promote policy, adjudicate semantic integration, and authorize external-effect intent.
_Avoid_: Model session ownership, concurrent Root writers

**Orchestrator Handoff Capsule**:
The compact, source-verifiable working set used to transfer authority to a fresh Root Epoch, including accepted identities, current state, unresolved decisions, constraints, evidence links, and the next safe action.
_Avoid_: Unverified conversation summary, canonical state

**Open Product Decision**:
A first-class unresolved choice whose alternatives materially change product intent, scope, authority, or consequences and therefore blocks the affected plan or effect until Root can resolve it from accepted intent or the user decides.
_Avoid_: Engineering unknown, missing benchmark, prose note

**Scalens subscription job** (legacy term: **Delegate Opus Job**):
A reconnectable bridge-owned delegation identity with durable progress, heartbeat, result, failure, and cancellation state independent of one client connection.
_Avoid_: Longer synchronous timeout, Claude session alone

**Heterogeneous Worker Portfolio**:
The replaceable set of exact cross-provider Worker identities from which Root selects roles and execution topology using comparable quality and total-cost evidence.
_Avoid_: Permanent Luna/Flash roles, model swarm

**Worker Portfolio Topology**:
The per-plan or per-slice arrangement of heterogeneous Workers as builders, reciprocal critics, independent candidates, fact gatherers, complementary owners, or bounded repairers.
_Avoid_: Fixed Builder/Critic identity, agent count goal

**Evidence Compression Adapter**:
A deterministic, replaceable edge that gives a model a compact view of command or artifact evidence while preserving canonical raw output, exit status, provenance, and exact retrieval.
_Avoid_: Acceptance evidence, lossy source of truth

**Skill Capsule**:
The exact run-owned, read-only set of approved skill bytes and support files that a Host Adapter activates before dispatch, bound to source, materialized, brief, policy, and authority digests.
_Avoid_: Global skill installation, shared mutable catalog

**Default Support Profile**:
The Root-owned role-specific selection of support mechanisms that applies without repeated user prompting while materializing only the exact relevant skills or evidence adapters for the current run.
_Avoid_: Inject every skill, one universal prompt bundle

**Graph Evidence Digest**:
A bounded, provenance-preserving view of architecture, dependency, state, or cross-document relationships produced for planning/support roles, with extracted, inferred, and ambiguous edges kept distinguishable.
_Avoid_: Graph as truth, always-on graph engine

**Value-Gated Rust Convergence**:
The post-MVP process for replacing or combining external mechanisms in Rust only when frozen parity evidence, measurable product improvement, and total lifecycle economics justify ownership. Upstream changes become review candidates and never mutate the port automatically.
_Avoid_: Rewrite mandate, Rust code-volume goal, automatic upstream merge

**Convergence Candidate**:
A bounded proposal identifying exact licensed upstream sources, behavior to preserve, improvement criteria, parity tests, implementation and maintenance cost, abort conditions, and rollback before any Rust port or multi-project synthesis begins.
_Avoid_: Framework rewrite backlog, Worker dogfooding task
