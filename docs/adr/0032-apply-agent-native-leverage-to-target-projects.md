# Apply the agent-native leverage loop to both the control plane and target projects

## Context and motivation

The agent-native foundation originally described how Worker Orchestration
itself should use bounded context, executable contracts, fresh Workers and
evidence-governed architecture. The user clarified that this is only half of
the product: when Worker Orchestration operates on another project, it should
also recognize where agent properties create disproportionate value and where
human-oriented structure creates avoidable agent friction.

The project already contains strong but distributed decisions about RTK,
Ponytail, Graphify, GEPA, heterogeneous criticism, fresh context, private
workspaces, executable contracts, compaction and planning frameworks. Without
one target-project audit contract, those mechanisms could remain internal
implementation details or be enabled as framework cargo cult. Conversely, an
automatic “AI readiness refactor” could force our architecture onto unrelated
products, delay the user's requested work and optimize proxy metrics.

## Decision

Worker Orchestration applies one **dual-scope agent-native leverage loop**:

- `control_plane` audits and improves Worker Orchestration itself;
- `target_project` audits and may improve the project on which the product is
  currently working.

Each scope produces a versioned, source-epoch-bound **Agent-Native Project
Baseline**. It is a vector of context sufficiency, executable truth, change
surface, execution ergonomics, containment/delivery, human interruption and
improvement evidence. It is not a scalar readiness score and never replaces a
Product Quality Baseline or task Quality Contract.

Every baseline carries a frozen Audit Scope Manifest: collection trigger,
sampled task families/source surfaces, exclusions, unknowns, selection method
and stale condition. Initial collection projects evidence already required for
planning and dispatch rather than adding a second repository-wide scan. Later
source epochs use a deterministic change-surface validity receipt and update
only affected dimensions; material drift triggers a bounded rebaseline.
Dimensions are sparse observations, `NOT_APPLICABLE` or explicit `UNKNOWN`.
Only an unknown relevant to the current Quality Contract, route, safety or
authority blocks dispatch; unrelated unknowns do not manufacture audit work.

Observed friction may create a bounded **Leverage Candidate**. The candidate
names the relevant agent property, exact evidence, proposed delta, unchanged
Quality Contract, expected downstream outcome, complete lifecycle cost,
counterfactual, existing open-source mechanism, gate/holdout, rollback and
finite Sol decision. Its upstream strategy is separately recorded as `reuse |
adapt | build_thin | not_applicable`; its lifecycle outcome is `keep | narrow |
merge | remove | defer | reject`. `NO_CHANGE` is a portfolio outcome when no
candidate is justified, with inspected scope, unknowns and a reopening
condition—not a framework strategy or an empty report.

The audit joins existing canonical run evidence; its baseline, validity receipt
and portfolio are projections, not another event store, service or policy
authority. A target-project structural improvement uses the ordinary plan,
Work Packet, independent GateBundle, heterogeneous Critic, Sol adjudication and
integration/effect path. It does not block the requested task unless the frozen
Quality Contract proves the improvement is necessary.

Worker Orchestration never copies its own Domain Context Map, Rust module
layout, framework choices or Clean Architecture terminology into a target
project by default. It starts from that project's language, constraints and
observed change patterns. `NO_CHANGE` is a successful audit result.

Framework reuse follows `reuse before adapt before build`, but not blindly. A
mature project such as RTK remains behind a narrow adapter when its useful
mechanism can be isolated; a product-specific Rust seam is built only when
wrapping cannot satisfy a measured authority, reliability or lifecycle need.

## Expected result

The product should progressively make both itself and target projects easier
for fresh inexpensive Workers to change safely. Repeated hidden constraints,
context overload, interactive tooling, noisy evidence, manual Git work and
weak verification should turn into attributable, reversible improvements
rather than repeated model mistakes.

The product owner should see a small decision-ready portfolio explaining what
to improve, why it is likely to help, whether an existing mechanism can be
reused, what it costs and how it will be verified. Projects that are already
effective should avoid unnecessary architecture work.

## Consequences

The MVP must produce an internal baseline, a disposable-fixture audit and a
first real target-project baseline. This adds evidence and Sol review cost, so
ordinary runs reuse a valid baseline and record deltas rather than repeating a
broad audit. Cross-project learning remains excluded from the local MVP.

Some useful improvements will remain `UNKNOWN` until comparable tasks exist.
The audit cannot manufacture evidence by sampling only easy tasks, lowering
quality, counting compressed bytes or generated tests, or treating dogfooding
as proof of generality. Every candidate can expire, narrow, merge, be rejected
or be removed through the existing marginal-value process. A source change
does not force a full new audit when its validity receipt proves the sampled
surface unaffected.
