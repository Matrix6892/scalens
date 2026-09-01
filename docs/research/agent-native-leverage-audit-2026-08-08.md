# Agent-native leverage audit

**Status:** Sol-authored product/technical audit; normative direction accepted
in ADR-0032; framework strategies and lifecycle decisions remain
evidence-gated; heterogeneous Opus challenge pending the subscription reserve
gate
**Evidence snapshot:** 2026-08-08
**Reader:** Sol, the product owner, or an engineer preparing a Worker
Orchestration slice for either this repository or a target project
**Post-read action:** produce a bounded portfolio of agent-native improvements,
choose whether any upstream mechanism should be reused, adapted or wrapped by a
thin implementation, and give every experiment a finite keep/narrow/merge/
remove/defer/reject decision or an evidence-backed portfolio `NO_CHANGE`

## 1. Decision in one sentence

Worker Orchestration applies agent-native engineering in two places:

1. **inside its own control plane**, so fresh Workers can safely evolve the
   orchestrator without loading or rediscovering the whole system;
2. **to every target project it works on**, so repeated agent friction can
   reveal high-leverage improvements to that project's contracts, context,
   tests, tooling, delivery and architecture.

The product does not impose its own Domain Context Map, Rust layout, framework
stack or Clean Architecture vocabulary on another repository. It first records
the target's actual language, constraints, change patterns and verification
surface. A structural change is only one possible Leverage Candidate, and
`NO_CHANGE` is a valid result.

## 2. What the audit optimizes

The audit does not produce a universal “AI readiness” score. Such a number
would hide quality regressions, invite benchmark gaming and treat unrelated
task families as comparable.

It produces a versioned **Agent-Native Project Baseline** with separate
evidence-backed dimensions:

| Dimension | What is observed | What is not inferred |
| --- | --- | --- |
| Context sufficiency | Preloaded and requested source/contracts, hidden constraints, unused context, retrieval latency | Fewer tokens automatically mean a better result |
| Executable truth | Requirement coverage, examples, consumer contracts, properties/models, architecture/effect gates, replayability | Test count, coverage percentage or mutation score alone equals quality |
| Change surface | Files/contracts touched, dependency crossings, conflicts, rework and blast radius | More modules or interfaces automatically reduce risk |
| Agent execution ergonomics | Deterministic setup, non-interactive commands, structured output, exact tool/skill activation, fresh-session success | A human-friendly interactive workflow is automatically suitable for Workers |
| Containment and delivery | Workspace isolation, authority boundaries, reproducibility, idempotency, compensation and recovery | A worktree, permission prompt or sandbox label proves containment |
| Human interruption | Product questions, technical confirmations, manual Git/environment repair and unresolved ambiguity | Every user interaction is waste; real product decisions remain user-visible |
| Improvement evidence | Failure attribution, comparable recurrence, policy age, counterevidence, holdout and terminal decisions | One failure should become a permanent rule |

Every candidate keeps the Product Quality Baseline and one frozen Quality
Contract. The outcome is compared as a vector of accepted value and complete
lifecycle cost. Unknown relevant evidence stays `UNKNOWN`.

The baseline also freezes an **Audit Scope Manifest**: why collection ran,
which task families and source surfaces were sampled, what was excluded or
unknown, how the sample was chosen, and what makes it stale. This prevents an
apparently healthy vector from being manufactured by inspecting only easy
tasks. Initial onboarding projects the source facts already needed for planning
and dispatch; it does not authorize a second whole-repository scan.

The vector is intentionally sparse. Each dimension contains a provenance-bound
observation, `NOT_APPLICABLE`, or an explicit `UNKNOWN`; it does not need a
synthetic value merely to look complete. An unknown blocks dispatch only when
it is relevant to the current Quality Contract, route, safety or authority.
Unrelated unknowns remain visible and may define later audit scope without
delaying the requested work.

## 3. Agent properties that can create disproportionate value

These are initial hypothesis families, not a closed ontology. A new property
may be recorded when source or run evidence supports it.

| Agent property | High-leverage use | Failure if applied mechanically | Product mechanism |
| --- | --- | --- | --- |
| Cheap repetition and breadth | Generate examples, adversarial inputs, state sequences, conformance cases and selective mutants | Thousands of tautological cases create confidence theatre | Tiered executable contracts, bounded generators, independent pre-GREEN defects and mutation yield |
| Fresh disposable context | Give one narrow objective with exact contracts instead of carrying a long conversation | Over-slicing hides cross-cutting constraints or recreates the repository through requests | Plan slicing, Context Manifest/Capsule coverage, finite ContextRequestPolicy and Sol replan |
| Fast mechanical production | Add adapters, migrations, test fixtures or local refactors after the design is fixed | Interface-per-struct, speculative layers and cheap code volume become architecture debt | Strong planning first, consumer-owned contracts, Architecture Return and removal decisions |
| Cross-provider diversity | Let differently trained models expose different blind spots in plans, code and criticism | Duplicate same-role calls manufacture consensus and Sol review debt | Heterogeneous topology, role rotation, frozen candidate exposure and Sol adjudication |
| Parallel execution | Search, implement or verify independent slices concurrently | Shared workspaces, Git races and integration bottlenecks destroy the gain | Immutable Run Baseline, private Worker Workspaces, leases and one Integration Queue |
| Tireless bookkeeping | Preserve IDs, receipts, traceability, seeds, diffs, failures and exact state | Recording everything without retrieval/retention policy creates evidence debt | Rust Run Journal, namespaced Evidence Archive, Working Set/Digest/Archive and maintenance yield |
| Structured transformation | Convert PRD properties, CLI JSON, schemas and artifacts into machine-checkable forms | Model-created structure is mistaken for verified truth | Rust validation, source identities, typed artifacts and Sol-owned GateBundles |
| Cheap adversarial review | Use a second Worker to find omissions, edge cases and unsafe assumptions on every material change | Weak criticism becomes noise, cargo-cult rules or self-acceptance | Critique Artifact, true/false/missed finding labels and evolving Critic Policy |
| Deterministic compression around models | Remove repetitive output while keeping exact raw evidence retrievable | Lossy summaries hide the one fact needed for repair or acceptance | Evidence Compression Adapter and per-filter RTK benchmark |
| Rapid bounded experimentation | Compare prompts, context assembly, routes and policies over frozen cohorts | Live exploration spends quota, overfits and lets an optimizer change authority | Offline GEPA/ACE-style laboratory, holdout, shadow and terminal Sol decision |
| Reproducible replay | Re-run counterexamples, state transitions, crashes and effects from exact identities | A rerun erases a failure or a fixture overfits one implementation | Canonical seeds/shrinks, state models, durable jobs and effect receipts |

The product should spend strong-model reasoning on product meaning,
architecture, ambiguity, plan quality, exception handling and acceptance. It
should spend cheap-model capacity on bounded implementation, fact collection,
criticism and candidate generation. Deterministic Rust should own work that is
more reliable and cheaper as code: identity, routing feasibility, state,
containment, evidence, validation and effects.

## 4. Human-native impedance that often harms agents

These patterns may be perfectly workable for a small human team. The audit
flags them only when they create observed cost or failure for fresh agents.

| Human-native pattern | Agent failure signal | Candidate countermeasure |
| --- | --- | --- |
| Tribal knowledge and implied conventions | Repeated clarification, inconsistent local solutions, hidden invariant defects | Ubiquitous language, source-linked contract or invariant, targeted example/property gate |
| One expert keeps the whole system in their head | Whole-repository preload, missed details despite large context, repeated rediscovery | Bounded contexts, published contracts and task-specific Context Capsules |
| Prose-only requirements and review | “Looks right” acceptance, disagreement after implementation, irreproducible review | Requirement-to-executable-contract mapping plus justified frozen rubric where code cannot decide |
| Long-lived agent conversation as memory | Context degradation, contradictory old instructions, compaction loss | Durable artifacts, fresh Sol Epoch/Worker sessions and source-verified handoff |
| Interactive setup and permission popups | Agent blocks, guesses answers or needs user babysitting | Non-interactive adapter operations, preflight, typed blockers and exact receipts |
| Shared checkout and informal Git coordination | Worker conflicts, ref corruption, dirty-tree questions and lost work | Immutable snapshot, private workspaces and trusted single-writer integration |
| Huge unstructured command output | Attention/context waste, missed failure line, unnecessary model summarization | Structured CLI modes, deterministic filters, canonical raw capture and exact retrieval |
| One universal toolchain or agent role | Unused tools consume context; model/harness blind spots become permanent | Demand-driven capability manifests, role-specific Skill Capsules and adaptive topology |
| Manual repetitive acceptance | Inconsistent checks, review fatigue and late regression discovery | Sol-owned GateBundle, conformance/property/model tests and cheap peer criticism |
| Irreversible operational habits | A plausible command creates an external consequence that cannot be honestly undone | Typed effect adapters, idempotency, preflight, verification and compensation |
| Folder-based architecture folklore | Agents add layers or cross real domain boundaries without knowing why | Language/invariant/change evidence and negative architecture fixtures |
| Large plans written for human reassurance | Worker context fills with unused microsteps and stale implementation detail | Development-ready outcome/slice plan with downstream planning evaluation |

An impedance observation is not permission to refactor. It becomes a candidate
only when linked to a real blocked, costly, unsafe or repeatedly poor outcome.

## 5. Turning repeated failure into compounding capability

The common loop for planning, Workers, Critics, harness use, context and target
architecture is:

```text
run evidence
  -> multi-cause attribution
  -> comparable cohort or explicit isolated incident
  -> candidate lesson / Leverage Candidate
  -> cheap heterogeneous challenge where useful
  -> Sol adjudication
  -> bounded implementation or offline/shadow experiment
  -> same-Quality-Contract downstream evaluation
  -> KEEP | NARROW | ADAPT | MERGE | REMOVE | REJECT
  -> expiry/revalidation or rollback
```

Initial attribution families include user intent, planning, Context Capsule,
contract/gate, implementation, criticism, harness/tool, environment,
integration, effect and evaluator defect. They are not mutually exclusive: a
bad plan and a weak Worker can both contribute. Rust records facts; Sol owns
semantic attribution.

The first cheap Critic may propose a general lesson, but cannot promote it. Sol
checks whether the lesson explains the evidence, whether the Critic missed or
invented findings, and how the Critic Policy should improve. This lets Luna and
Flash improve each other's review while preventing the weaker model from
writing live rules.

One failure is useful even when it never becomes policy: it improves diagnosis,
adds a counterexample or shows that a proposed abstraction has no recurring
value. “No generalized rule” is an acceptable adjudication.

## 6. Audit of mechanisms already discussed

“Accepted” below means accepted for the future Worker Orchestration product,
not already implemented by the current Delegate Opus TypeScript bridge.
A direct scan of the current bridge source, scripts and package manifests found
no RTK, Ponytail, Graphify, GEPA, DSPy or ACE runtime integration; the existing
Graphify output is planning evidence, not a live dependency.

| Mechanism or project | Current disposition | Disproportionate leverage sought | Required next proof |
| --- | --- | --- | --- |
| Bounded contexts + Context Capsules | Accepted foundation | Fresh Workers see sufficient contracts and local source rather than the whole repository | S02 fixture ablation, S03 real target outcome, later Context Friction/Architecture Return |
| TDD + property/model/contract tests | Accepted selectively | Cheap generation exercises broad behaviors while tests act as compact specifications | Independent defect, oracle, generator/event/shrink/flake evidence and per-suite yield |
| Heterogeneous Luna/Flash portfolio | Accepted architecture; runtime unproven | Cross-provider blind-spot coverage at very low subscription cost | Exact route proof, role rotation corpus and real Critique/Sol outcomes in S03 |
| Delegate Opus | Active separate planning/challenge module | Strong heterogeneous architecture and review where expected value exceeds quota/latency | Durable reconnectable job evidence; no transfer of Worker or final authority |
| RTK | Audited strong Rust candidate; absent from the current bridge runtime | Deterministically remove repetitive shell-output context | E4 raw/compact benchmark, exact recovery and per-filter promotion in S07; no global hooks |
| Ponytail | Accepted future default economy capsule; absent from the current bridge runtime | Cheap agents avoid speculative scope and architecture | Skill Capsule portability/immutability proof in S07; it cannot remove quality or safety |
| Graphify | Used for planning research; future use conditional | Relational tasks may need much less context than raw document loading | Proven query/task headroom, provenance and bounded digest; no always-on graph engine |
| GEPA | Accepted pinned Python offline laboratory; absent from the current bridge runtime | Optimize planning, slicing, briefs and critic policy from rich feedback | Frozen cohort/holdout and one terminal promote/reject in S09 |
| ACE | Behavior reference and optional later sidecar | Incremental helpful/harmful memory with pruning | Separate offline comparison only after comparable traces; never online curation authority |
| DSPy | Evaluated, not selected for live product | Useful optimizer/runtime concepts | GEPA is the narrower first optimizer; reuse only if a later bounded surface proves unmet need |
| Phase-based research/plan/check workflows, Spec Kit, OpenSpec, Aider architect/editor | Behavior and fixture references | Planning traceability, contradiction checks, revisability and planner/editor split | Borrow bounded mechanisms, not their complete ceremony or policy authority |
| AOrchestra, OpenFugu, LLMRouter, MTRouter, TinyRouter | Research/benchmark references | Decomposition and route-oracle headroom | Frozen all-arm slice corpus; no API-oriented live planner dependency |
| ParetoBandit | Optional later offline/shadow candidate | Budget-aware route ranking and drift handling | Only after feasible routes and oracle headroom exist; no live subscription exploration |
| Hermes, Pi, native OpenCode, native Codex | Competing harness candidates; no universal winner | Use exact native capability only when it improves model × task economics | E0/E1/E6 identity, billing, capability, containment and paired outcome receipts |
| nono, Apple container, Lima/Tart | Tiered containment candidates | Give agents prepared isolated workplaces without paying VM cost everywhere | Host-specific hostile conformance, resource and startup/caching evidence |
| SkillGuardrail, cc-audit, Snyk Agent Scan taxonomy, Agent Skills family | Supply-chain behavior/fixture references | Reuse skills safely across harnesses without restating them | Rust-owned complete-byte quarantine, immutable capsules and runtime containment |
| h5i, Covenant, context-mode | Receipt, capability and deterministic retrieval references | Make agent actions replayable and keep raw evidence outside active context | Port/adapt narrow semantics under compatible license and product authority; do not adopt foreign authority model |
| Reversible Evidence Digests/compaction | Accepted product design; host compactor hook unproven | Cheap model or code compacts state without losing canonical truth | Host-independent digest round-trip first; no assumption that Codex internal compaction is replaceable |
| Private Workspaces + Integration Queue | Accepted architecture; not implemented | Parallel Workers without shared Git or user merge supervision | Isolation, failure injection, conflict and stepped-concurrency evidence |
| Git Autopilot + effect adapters | Accepted future default; not current bridge behavior | Remove human Git/preview mechanics while keeping consequences visible and reversible | Exact target/preflight/idempotency/compensation proofs starting with disposable preview |

This inventory prevents two opposite mistakes: rebuilding a mature mechanism
that can be wrapped, and installing a framework because its README sounds like
the whole product.

## 7. Important gaps revealed by the audit

### 7.1 No target-project baseline existed

The previous foundation governed Worker Orchestration itself and the Context
Capsule of a coding task, but did not require a source-epoch-bound assessment of
the target project's own agent interface. ADR-0032 closes this with the
Agent-Native Project Baseline.

### 7.2 Framework evidence was distributed, not queryable as one portfolio

Research already contains strong decisions about RTK, GEPA, harnesses,
planning frameworks, skill security and routing. The runtime needs one
Leverage Portfolio linking an observed need to the exact existing mechanism,
license/source identity, reuse boundary, proof state, lifecycle cost and next
decision. This is a view over canonical evidence, not a second truth store.

### 7.3 Human interruption was recorded as an outcome but not diagnosed

The Cost Ledger already includes user intervention. The baseline must
distinguish product decisions, which remain legitimate, from mechanical Git,
environment, confirmation and retrieval work that the product should absorb.
The goal is not zero questions; it is zero avoidable questions.

### 7.4 Context reduction needs target-specific counterfactuals

S02/S03 already compare Capsule and whole-module paths. The target audit must
preserve the same-Quality-Contract result, retrieval and rework evidence for
the actual task family. A tiny prompt that works only on a fixture does not
prove a better project boundary.

### 7.5 Failure attribution needs one cross-surface view

Planning Evaluations, Context Friction, Safety Friction, Harness Degradation,
Critique/Adjudication and Integration/Effect receipts already exist. The audit
must join them by immutable run/slice/artifact identities so Sol can see a
causal chain without inventing a new event log.

### 7.6 Property-test selection remains intentionally unresolved

The principle and acceptance contract are fixed; the exact Rust combination of
proptest, QuickCheck, Bolero, mutation or model fixtures is still a compatibility
and defect-yield choice. Choosing the entire stack now would be framework cargo
cult.

## 8. Target-project product flow

The first use of a project, a material source-epoch change, or accumulated
high-value friction triggers a bounded audit. Ordinary runs reuse the valid
baseline and record deltas; they do not repeat a broad repository review.

1. **Observe read-only source facts.** Identify language, build/test entry
   points, public boundaries, product terms, dependency/effect surfaces and
   exact unknowns. Never infer safety or behavior from folder names alone.
2. **Freeze the user's product promise.** The target Product Quality Baseline
   and task Quality Contract remain more important than architecture neatness.
3. **Build the baseline vector.** Record agent context, executable truth,
   change surface, ergonomics, containment, interruption and improvement
   evidence with provenance and confidence.
4. **Produce a bounded Leverage Portfolio.** Each candidate names the observed
   pain, agent property being exploited, upstream mechanism strategy, expected
   downstream result, full cost, gate, rollback and finite decision boundary.
   The portfolio itself has a Sol-review/time/resource budget rather than an
   unbounded list of attractive ideas.
5. **Choose the smallest useful strategy.** For a real candidate, choose
   `REUSE`, `ADAPT`, `BUILD_THIN` or `NOT_APPLICABLE`; `DEFER` and `REJECT` are
   lifecycle decisions, not fake implementation strategies. If no candidate
   clears the evidence threshold, the portfolio ends in `NO_CHANGE` with the
   inspected scope, unknowns and evidence that no actionable headroom was
   found. A framework feature list is not evidence.
6. **Do not block the user's requested work unnecessarily.** A project-wide
   improvement becomes a prerequisite only when the current task cannot meet
   its Quality Contract without it. Otherwise it is a separate reversible
   slice or backlog candidate.
7. **Execute through the ordinary product loop.** Any accepted target-project
   change receives one plan, Work Packet, Context Capsule, independent gate,
   heterogeneous Critic, Sol adjudication, integration and effect receipts.
8. **Measure downstream value.** Compare accepted result, rework, defects,
   context, human interruption, latency and lifecycle cost under the same
   contract.
9. **Retain, adapt or remove.** Repeated evidence may generalize within a Task
   Family; each candidate eventually receives `KEEP | NARROW | MERGE | REMOVE |
   DEFER | REJECT`. A later evidence epoch may open a new candidate, but cannot
   leave the current experiment permanently shadowed.

The audit can therefore improve a target project's architecture, tests,
tooling or documentation, but it has no special bypass around normal product
authority.

## 9. Internal dogfooding without self-certification

Worker Orchestration is the first `control_plane` scope of the same audit. Its
own modular Rust monolith, GateBundles, Capsules, harness adapters, RTK usage,
property suites and development workflow produce the same evidence fields as a
target project.

Dogfooding is evidence of usability, not proof of generality. A mechanism
cannot accept itself:

- the implementation Worker cannot own its gate;
- a heterogeneous Critic inspects the immutable result;
- Sol adjudicates candidate, criticism and generalization;
- a claim about target projects requires at least target-project evidence, not
  only success inside the orchestrator;
- internal framework convenience cannot silently become a target-project
  requirement.

## 10. Canonical audit artifacts

```text
AuditScopeManifest {
  schema_version
  scope = control_plane | target_project
  project_namespace
  collection_trigger
  sampled_task_families[]
  included_source_surfaces[]
  excluded_source_surfaces[]
  selection_method
  known_unknowns[]
  evidence_reuse_plan
  review_time_and_resource_budget
  stale_or_reopen_condition
}

AgentNativeProjectBaseline {
  schema_version
  scope = control_plane | target_project
  project_namespace
  derived_from_source_epoch
  verified_through_source_epoch
  audit_scope_manifest_digest
  product_quality_baseline_digest
  context_sufficiency_evidence[]
  executable_truth_evidence[]
  change_surface_evidence[]
  execution_ergonomics_evidence[]
  containment_and_delivery_evidence[]
  human_interruption_evidence[]
  improvement_evidence[]
  unknowns[]
  provenance_digest
  valid_until_or_stale_condition
}

BaselineValidityReceipt {
  baseline_digest
  requested_source_epoch
  changed_surface_digest
  scope_coverage = covered | bounded_delta_applied | stale
  affected_dimensions[]
  resulting_baseline_digest
}

LeverageCandidate {
  candidate_id
  baseline_digest
  scope
  observed_problem_evidence[]
  agent_property_hypothesis
  proposed_delta
  upstream_mechanism_strategy = reuse | adapt | build_thin | not_applicable
  exact_upstream_or_internal_identity[]
  quality_contract_digest
  comparison_or_counterfactual
  expected_downstream_outcome
  complete_lifecycle_cost
  safety_privacy_and_authority_constraints
  gate_and_holdout
  rollback_or_removal
  finite_decision_boundary
  lifecycle_state = proposed | experimenting | evaluated
  terminal_Sol_decision? = keep | narrow | merge | remove | defer | reject
}

LeveragePortfolio {
  baseline_digest
  audit_scope_manifest_digest
  candidate_ids[]
  review_time_and_resource_budget
  portfolio_outcome = candidates | no_change
  no_change_evidence?
  next_stale_or_reopen_condition
}
```

The baseline, validity receipt and portfolio are evidence projections, not new
mutable stores or H1 services. Providers continue to own canonical receipts;
the projections only join them by immutable identity. Candidate prose may
explain a choice, but canonical source IDs, gates and receipts remain
authoritative.

## 11. What “disproportionate benefit” means

A mechanism has disproportionate leverage when, under an unchanged Quality
Contract, it either:

- materially improves an accepted outcome while adding little complete cost;
- removes substantial model, Sol, human, latency or failure cost without a
  relevant outcome regression; or
- makes a previously unreliable or unsafe task class acceptably executable at
  a lifecycle cost below the delivered value.

The denominator includes setup, prompts, quota opportunity, compute, review,
storage, privacy, integration, flake diagnosis, upgrades, upstream tracking and
rollback—not only token price. The numerator is accepted user value and risk
reduction, not generated code, test count, compressed bytes or agent calls.

Quality saturation means additional review or mechanism depth no longer
changes accepted scope, meaningful defect risk or reversibility enough to
justify its marginal cost. It never permits crossing a mandatory quality,
safety, authority or durability floor.

`NO_CHANGE` is not zero evidence. It is accepted only for a frozen audit scope
whose mandatory observations and unknowns are visible, whose portfolio budget
was actually consumed or stopped by a declared rule, and whose next staleness
or reopening condition is recorded.

## 12. MVP integration

There is no horizontal “make every project agent-native” phase.

| Slice | Dual-scope leverage evidence |
| --- | --- |
| **S01** | Produce the first `control_plane` Agent-Native Project Baseline for the exact Worker Orchestration surfaces consumed by the durable planning slice; no global readiness score |
| **S02** | Produce a fixture-scoped baseline/validity receipt before Worker dispatch, then run the audit schema against the disposable fixture, including an over-engineered candidate and a valid `NO_CHANGE` or narrower result |
| **S03** | Produce the first real `target_project` baseline and validity receipt before material dispatch, then complete its Leverage Portfolio alongside the first heterogeneous loop; target-project restructuring is not required for the requested change unless its contract proves necessity |
| **S07** | Turn RTK, Ponytail and Graphify into explicit per-mechanism Leverage Candidates rather than default framework installation |
| **S08** | Join planning/context/safety/harness/critic/integration evidence into comparable project-scoped views without cross-project learning |
| **S09** | Let GEPA optimize one policy surface, never the target architecture or baseline verdict |
| **S10** | Complete at least one internal or target-project Leverage Candidate decision from paired outcome/cost evidence and remove or narrow negative-value ceremony |

Post-MVP, repeated local projects can reuse the schema without sharing evidence.
Team or cross-project learning still requires explicit namespace, privacy,
authorization and opt-in decisions under ADR-0027.

## 13. Anti-cargo-cult audit questions

Before accepting a Leverage Candidate, Sol answers:

1. Which observed task, failure or cost does it address?
2. Which agent property creates the expected leverage?
3. Is a mature existing mechanism available, and what exact part can be reused?
4. Why is direct reuse insufficient if `ADAPT`, `BUILD_THIN` or a Rust port is
   proposed?
5. What was sampled, what was excluded or remains unknown, and could that
   selection make the baseline look artificially good?
6. What unchanged user outcome and Quality Contract define success?
7. What counterfactual distinguishes useful causality from a plausible story?
8. What will the Worker see less of, do more reliably, or stop asking a human?
9. What new context, API, maintenance, privacy, compile, review or integration
   cost appears?
10. Can the candidate be narrowed, removed or rolled back?
11. When must the experiment end, and what evidence justifies a portfolio
    `NO_CHANGE` rather than mere inaction?

If the only justification is “agents are cheap,” “best practice,” “more
agents,” “more tests,” “Rust is better,” or “the framework is popular,” the
candidate is not ready.

## 14. Related evidence

- [Agent-native engineering foundation](../architecture/agent-native-engineering-foundation.md)
- [Worker Orchestration executable plan](../architecture/worker-orchestration-executable-plan.md)
- [Evolutionary planning and slicing](evolutionary-planning-and-slicing.md)
- [Heterogeneous Workers and RTK](heterogeneous-worker-fusion-and-token-efficiency.md)
- [Resource-aware routing and execution cells](resource-aware-routing-context-and-execution-cells.md)
- [Harness-aware orchestration](harness-aware-orchestration.md)
- [Skill portability and reuse](skill-portability-and-reuse.md)
- [Worker execution guardrails](worker-execution-guardrails.md)
- [Decision quality audit](decision-quality-audit-2026-08-04.md)
