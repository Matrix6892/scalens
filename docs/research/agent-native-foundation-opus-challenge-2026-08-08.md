# Opus challenge — agent-native engineering foundation

**Date:** 2026-08-08
**Status:** Sol-adjudicated; all twelve findings accepted in substance, with
four recommendations deliberately refined before integration
**Route:** candidate-visible Delegate Opus `CHALLENGE`, exact
`claude-opus-5`, Claude.ai Max subscription, effort `max`, read-only repository,
no web, no fan-out/subagents, Sol final authority
**Delegation:** `88995b9e-1324-41b7-9940-1e6e0424bcfe`
**Observed liveness:** 567,156 ms under a 1,800-second hard timeout; the call
completed without permission denial, fallback model, API billing, or usage
credits. The longer timeout prevented a false client-side abandonment but is
not a substitute for future E3/T16 durable job retrieval.

## Frozen candidate and attack rubric

Opus inspected the Sol-authored candidate across:

- `docs/architecture/agent-native-engineering-foundation.md`;
- ADR-0029–0031;
- the technical specification and agent-executable plan;
- the product specification, glossary, and `AGENTS.md` entry contract.

The brief explicitly asked Opus to falsify, not endorse:

- interface-per-struct and Bounded Context proliferation;
- Context Capsule omissions hidden by a small-token metric;
- unbounded Context Request side channels;
- TDD/property-test tautology, circular oracle, generator bias, flaky reruns,
  invalid shrinking, and mutation theater;
- future-agent bypass of architecture, policy, or gate authority;
- a horizontal foundation phase disguised as vertical delivery;
- unpriced Rust abstraction, compile, API, migration, storage, privacy, and Sol
  review cost.

Fixed constraints were Sol authority, Rust deterministic enforcement, real
heterogeneous criticism for Material Work, unchanged Quality Contracts, modular
monolith first, and planning-only status.

## Sol adjudication

| # | Opus finding | Sol verdict | Integrated correction |
| --- | --- | --- | --- |
| 1 | S01 built the complete Context/Manifest/Fitness apparatus before any real Worker consumer, making a horizontal foundation phase inside one slice | **Accepted with refinement** | S01 now emits a provisional Domain Context Map and freezes only Planning + Identity/State Kernel contracts consumed by its durable demo. It emits a non-dispatchable Work Packet Draft; the first Execution Manifest, Worker Context Capsule, and dispatchable Packet appear in S02. |
| 2 | Eighteen logical modules had no mapping to the five Domain Contexts, so dependency fitness was vacuous and S01 appeared to write several business contexts | **Accepted** | The module table now names the owning Domain Context for every module. Kernel admission requires mechanical identity/state used by at least two contexts and no product meaning. A slice has one primary business context but may write explicitly published Kernel artifacts. |
| 3 | Capsule sufficiency checked truncation only after selection, so omitted constraints could disappear cleanly; GEPA could optimize to “exactly what current tests see” | **Accepted** | Context Manifest maps modules to contracts/invariants; Capsule records coverage and explicit `gate_only/not_relevant` exclusions. Fitness rejects unmapped omissions, S02 has an insufficient-Capsule negative fixture, and GEPA cannot reward context size except as a tie-breaker after eligible equivalent outcomes. Holdout includes omitted-constraint and late-defect cases. |
| 4 | Protecting only gate files/evaluator digest allowed a Worker to weaken helpers, fixtures, snapshots, configs, or build inputs; foundation/ADR/Context Map writes were only per-packet convention | **Accepted** | A content-addressed GateBundle now freezes provenance, transitive inputs/read-set, fixtures/config/environment and property bounds. The current implementation Worker cannot author it. Final validation runs in a Sol-owned workspace over allowed Change Artifact paths; ADR/foundation/Context Map/active policy/GateBundle are kernel-level forbidden write surfaces. |
| 5 | S07 could produce default-on Ponytail/Graphify/RTK decisions after S02 but before S03 supplied the mandatory real heterogeneous Critic | **Accepted with a simpler correction** | S07 now depends on S03 rather than adding another shadow-status subprotocol. W3 proves only the fixture Worker path; W4 first proves heterogeneous criticism, then permits eligible support decisions. E4/S02 evidence remains shadow/fixture-only. |
| 6 | Repeated small Context Requests could reconstruct the repository and create unmodelled Sol load | **Accepted with refinement** | ContextRequestPolicy freezes finite request/distinct-surface/cumulative-addendum budgets, union accounting, repeat/overlap detection, and terminal rebrief/replan. Rust may supply only preauthorized exact public contracts within budget; everything else consumes planned Sol capacity. Route Feasibility and Adjudication Capacity include this demand. |
| 7 | The actor creating seeded bad implementations was unspecified, allowing a property author to choose an easy mutant after seeing the test | **Accepted** | Defect hypothesis/negative fixture is frozen before GREEN by Sol, a different provider/actor, or a preconfigured deterministic mutator—not the implementation Worker after the result. Oracle dependency receipts prohibit private production logic as the expected-result implementation. |
| 8 | “Implementation Worker never writes its gate” conflicted with an ADR consequence allowing the Worker to write tests mechanically | **Accepted** | Gate provenance is `sol_authored` or `independently_drafted_sol_verified`. Mechanical drafting is a separate gate-preparation assignment; Sol verifies/freezes and runs RED before the current implementation Worker is assigned. |
| 9 | Quality Contract relaxation was caught after freeze, but the Product Quality Baseline itself could be weakened before contract creation | **Accepted with product refinement** | Product Quality Baseline is a versioned Sol-owned artifact. A legitimate product promise may change, but weakening requires explicit ProductBaselineRelaxation with motivation, authority, affected criteria, and expected result; it starts a new cohort and makes affected economic comparisons `UNKNOWN`, so it cannot manufacture savings. |
| 10 | Traceability rewarded the presence of arbitrary Requirement IDs and allowed machine-testable work to be dumped into a “frozen rubric,” hiding Sol cost | **Accepted** | Coverage anchors to frozen Quality Contract acceptance IDs, and every link declares discriminating evidence. A rubric needs a non-machine-decidable rationale and its demand enters Route Feasibility/Adjudication Capacity. |
| 11 | Property gates recorded fields but did not operationally control flaky reruns, generator event coverage, evaluator bounds, or non-replayable shrinking | **Accepted** | GateBundle binds generator/seed/max/runtime/event classes and nondeterminism/flake policy. First failure blocks; reruns diagnose rather than erase. Quarantine is a Sol Gate-Defect decision, event classes need observed hits, and a shrunk case becomes canonical only after replay. Generated effect sequences use a deterministic model plus a small real conformance set. |
| 12 | Eight “must exist” seams looked like an interface quota; Architecture Return had no mandatory baseline arm; Capsule telemetry privacy/storage cost was missing | **Accepted with refinement** | H1 now lists each boundary's current consumer/value and minimum physical form. ContextAssembler and EconomicsEvaluator start concrete when no second implementation exists. S02 records descriptive Capsule-vs-whole-module evidence, S03 repeats it under the real quality loop, and S10 requires at least one complete non-experiment Architecture Return decision. E8 treats Capsule/friction payload as sensitive repository structure with redaction/retention/storage cost. |

## Resulting foundation

The post's spirit survives, but the named practices no longer act as authority:

- Clean Architecture is dependency direction at a demonstrated trust,
  volatility, substitution, or context boundary—not a layer count;
- DDD starts with a provisional language/invariant map and gains physical
  boundaries only from observed change patterns;
- SOLID remains a diagnostic for context/change surface;
- TDD acceptance is independent of the implementation Worker and includes the
  full gate input closure;
- property testing is valuable only when its generator reaches meaningful
  event classes, its oracle is independent, its negative behavior is frozen,
  and its failures replay;
- smaller context, more traits, more tests, or higher mutation score cannot
  beat a worse accepted outcome;
- architecture can be merged or removed through the same marginal-value process
  used to add it.

The challenge also strengthened efficiency rather than merely adding guards:
preauthorized public-contract requests can be served by Rust without waking Sol;
future-only traits were removed; S01 lost unconsumed scaffolding; S07 no longer
needs a second promotion state machine; and generated remote-effect testing is
split into cheap deterministic models plus bounded real conformance.

## Verification boundary

Opus findings are model evidence, not executable proof. Sol independently
adjudicated every finding and edited the canonical candidate. Local link,
Markdown, slice dependency, source/runtime, and repository checks remain
separate. No Worker Orchestration runtime, dependency, provider configuration,
remote effect, or current Delegate Opus behavior changed in this planning pass.
