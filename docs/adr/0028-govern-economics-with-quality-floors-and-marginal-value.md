# Govern economics with quality floors and marginal-value gates

## Context and motivation

The product exists to use expensive reasoning only where it creates leverage
and to turn inexpensive Workers into reliable delivery capacity. Optimizing a
single model price, token count, prompt length, or call latency can move cost
elsewhere: a cheap call may create rework, a noisy critic may increase Sol
review time, an elaborate plan may never be used, and a token compressor may
hide evidence needed for acceptance. Conversely, demanding the highest
possible model score on every step can consume quota and time after additional
quality no longer changes a user outcome.

The user's objective is cumulative cost efficiency without sacrificing the
quality needed for a correct product. This requires an explicit economic
contract that prevents both cost-cutting cargo cult and quality theater.

## Decision

Worker Orchestration optimizes:

> **maximize accepted useful outcome while selecting the lowest non-dominated
> total lifecycle cost, subject to immutable quality, safety, authority, and
> durability floors.**

The live system does not collapse this objective into one universal score
before baseline evidence exists. It uses five canonical artifacts:

1. **Quality Contract** — frozen before route comparison; binds the user
   outcome, acceptance criteria, required tests, cross-provider criticism, Sol
   adjudication, zero-tolerance invariants, and any task-specific severity
   boundary. It is derived from the accepted Plan plus the applicable Task
   Family quality floor; when no established family exists, the product
   baseline applies. A Task Family may add stricter requirements but cannot
   remove the product baseline. Every arm of one Mechanism Value Record uses the same
   `quality_contract_digest`. A narrower contract makes the comparison
   `unknown`; it can never make the cheaper arm a winner. Any deliberate
   relaxation creates a typed `QualityContractRelaxation` with Sol rationale
   and is excluded from promotion evidence.
   The underlying **Product Quality Baseline** is itself versioned and Sol-
   owned. Removing or weakening a prior guarantee requires an explicit
   `ProductBaselineRelaxation` with motivation, authority, affected criteria
   and expected result. It starts a new product cohort; affected comparisons
   are `unknown` and cannot support policy/mechanism promotion. Legitimate
   product scope change remains possible but cannot masquerade as efficiency.
2. **Cost Ledger** — records planning, Worker, Critic, Sol review, quota
   opportunity cost, latency, machine and sandbox resources, retries, rework,
   integration, effects, rollback/failure, and amortized mechanism maintenance.
   Subscription quota is represented as capacity, cooldown, and opportunity
   cost rather than a fabricated API-dollar price.
3. **Outcome Record** — records accepted scope, first-pass acceptance, escaped
   defects by severity, rework avoided or incurred, rollback, user technical
   intervention, and time to a verified usable result. It also records an
   observation window, `provisional | closed` status, and later-discovered
   defects linked back to the originating run. Subjective comparisons record
   whether Sol adjudication was identity-blinded, order-randomized, or
   unblinded. Model self-scores, generated lines, tokens saved, findings
   emitted, or tests counted are not outcomes by themselves.
4. **Mechanism Value Record** — for one optional planner, Worker, Critic,
   harness feature, Skill Capsule, RTK filter, sandbox tier, optimizer, or
   router, binds one Product Baseline/Quality Contract, comparable cohort,
   expected mechanism, complete
   marginal cost, measured outcome delta, uncertainty, counterevidence,
   decision, scope, and expiry condition.
5. **Marginal Value Gate** — promotes, retains, narrows, or removes an optional
   mechanism only after paired or otherwise attributable evidence shows that
   its additional accepted product value exceeds its complete additional cost
   with an explicit uncertainty margin.

Decision order is lexicographic and then Pareto-aware. Rust emits
`LedgerComparison = dominates | dominated | unknown | sol_trade`:

1. reject any route or result that fails the Quality Contract or an immutable
   invariant;
2. among passing alternatives, reject a candidate that is demonstrably
   dominated by a simpler baseline: no declared relevant outcome/cost dimension
   is worse and at least one is materially better. An unknown relevant
   dimension yields `unknown`; an experiment may declare a dimension irrelevant
   only before execution and with Sol rationale;
3. when alternatives trade quality, latency, quota, or user value, Sol records
   `sol_trade`, the decisive dimension, and evidence instead of hiding the
   choice in an invented scalar;
4. stop adding optional quality mechanisms when no credible downstream product
   outcome changes beyond measurement uncertainty, even if an internal model
   score continues to rise.

Required safety, authority, durability, and baseline quality mechanisms are not
removable merely because their short-term ledger is negative. In particular,
every material change still receives authoritative tests, heterogeneous cheap
criticism, and Sol adjudication. Marginal-value gating governs optional extra
passes, richer planning topology, additional Workers, native harness features,
Graphify activation, RTK filter promotion, heavier-than-required sandboxing,
and learned policies. The cheapest proven Execution Cell that satisfies the
frozen Safety Envelope is selected; the gate cannot weaken the envelope.

For this contract, **material** means any Worker-authored Change Artifact that
is eligible to enter the Integration Queue, any artifact used to promote live
policy, or any operation that can cause an external effect. Fixture-only runs
with scripted criticism are explicitly ineligible for integration, publication,
or promotion evidence and therefore cannot be used to bypass the baseline.

Attribution is claimed only where the experiment can support it. The first
learned-routing benchmark remains slice-level on a frozen corpus where every
candidate route is actually executed. Complete-plan observations are
descriptive until valid counterfactual evidence exists. Each model, harness,
adapter, policy, or material environment release expires affected value claims
and triggers one explicit `revalidate | pin_prior_proven_release | retire`
decision. Every value record declares its behavior while stale:
`hold_active_bounded | narrow_to_scope | disable_until_reconfirmed`. This rule
never keeps stale identity, billing, quota, safety, or capability evidence
active; those routes still fail closed until re-proven. A provisional Outcome
Record or an unblinded subjective delta cannot by itself promote a mechanism;
promotion requires a closed observation window, a deterministic outcome signal,
or additional independent evidence that resolves the bias.

A periodic **Economics Review** examines mechanism records, maintenance cost,
quality regressions, and unused complexity. It is signal-triggered with a
finite relevant-run/time backstop, and every review ends in an explicit keep,
narrow, remove, or continue-as-bounded-experiment decision. It may simplify
the system; it may not optimize its own activity count. Repeated release
revalidation cost is part of the mechanism's own ledger and can justify pinning
a still-proven prior release or retiring the mechanism.

## Expected result

Efficiency should improve from stage to stage rather than appear as isolated
token tricks. Better planning should reduce Worker failure and integration
cost; better briefs should increase first-pass acceptance; better cheap
criticism should reduce Sol search effort and escaped defects; RTK should save
context only when raw recovery and downstream quality remain intact; and
additional agents should stop being added once their marginal contribution no
longer pays for quota, latency, machine, integration, and review.

The user should receive the required quality at the lowest demonstrated total
cost, while the product remains willing to spend more when that changes a
meaningful accepted outcome. Optional mechanisms that become obsolete or
unhelpful should disappear instead of accumulating as permanent ceremony.

## Consequences

Full lifecycle attribution is more expensive than counting calls. Paired runs,
holdouts, severity labels, Sol adjudication, maintenance accounting, and
release invalidation consume time and quota. Sparse evidence will often yield
`unknown`, not a confident winner, and some incomparable alternatives will
still require Sol judgment.

The system must resist metric gaming: Critic finding volume, test count, code
volume, prompt compression, model scores, and raw throughput are diagnostic
signals only. Numeric equivalence margins, severity weights, and cohort sizes
are calibrated from observed variance and then frozen per experiment; they are
not guessed as universal constants in the architecture.
