# Change discipline and Worker Orchestration editing rules

Moved verbatim from `AGENTS.md` on 2026-09-23 so the entry file stays short.
These rules still apply: read this file before changing Worker Orchestration
material behavior, product contracts, the skill, evals or a shared boundary.
Accepted Product Alignment and ADRs own product intent; the technical
specification owns exact planned contracts. This file never overrides them.

## Change discipline

Future Worker Orchestration bullets in this section are a derived safety and
editing summary. Accepted Product Alignment and ADRs own product intent; the
technical specification owns exact planned contracts. This entry file never
overrides them.

- Preserve backward compatibility unless a concrete enforcement gap requires
  an interface change.
- Keep collaboration semantics separate from validation and Claude execution.
- For implementation, root-cause debugging and simplification, stage and bind
  the internal `src/deepseek-worker-skills/ponytail/SKILL.md` before understanding;
  the Worker applies Ponytail/full before its assigned worker skill. This user
  preference persists for future suitable tasks. Preserve complete requirements,
  failure checks and permission boundaries. Do not add Ponytail to unrelated
  prose/research or load the host skill catalog into every task.
- Correction briefs provide criterion IDs, expected/actual facts and readable
  contracts. A protected Root gate path in a stacktrace is never an instruction
  to read that file. Missing facts require a named Context Request, not retrying
  a denied read through another tool. Attribute Worker, brief, source, validator
  and environment failures separately; promote prevention only after verification.
- The future component's runtime permissions are not the current Worker's
  permissions. Implement host-controller behavior in Rust within the declared
  files; Root runs host-level qualification. If a test needs a capability absent
  from the cell, report that once with its expected observation. Do not create
  host scratch paths, revert code repeatedly or use non-Rust probes to work
  around the cell's authority.
- Update `SKILL.md`, relevant references, MCP descriptions, and evals together
  when behavior changes.
- Add deterministic tests for every enforceable invariant. Do not substitute
  model self-review for tests, hashes, lint, type checks, or source checks.
- For future Worker Orchestration material behavior, translate accepted
  requirements into the cheapest sufficient executable contracts before
  implementation. No technical plan may precede accepted Product Alignment;
  its first acceptance surface is a plain-language Decision Card, every
  decision-bearing unfamiliar term must be translated into an observable
  consequence or remain Terminology Debt, and the evidence rung must be the
  cheapest sufficient for the consequence. Jargon-only prose, generic assent,
  emoji, silence or a closed pseudoquestion cannot produce its external
  recognition receipt, and the Alignment artifact cannot accept itself. Do not
  test Product Owner vocabulary or impose a fixed confirmation ritual. A Work
  Packet must be verifiable without its Brief author inside the bounded Attempt
  and bind an acceptance oracle, finite budget, maximum blast radius, rollback
  or compensation, exact Worker/model/harness identity, declared authority and
  evidence provenance. The current implementation Worker may not author its own
  GateBundle; freeze its transitive inputs and run final validation from a
  Root-owned workspace outside the Worker Workspace. When a Work Packet crosses
  a component boundary, its optional `boundary_contracts` bind only the stable
  contract ID, `consumes | provides | changes` relation, exact evidence handle
  and Root-frozen oracle; omit them for internal changes. Every executing actor
  maps each supplied boundary to that oracle in its UnderstandingReceipt and
  stops rather than guessing an undocumented or contradictory boundary.
- Build material behavior through one executable walking skeleton with visible
  boundary fakes and consumer contracts before parallel real modules. Fakes
  never satisfy final eligibility for a Product-Owner-accepted `real_required`
  adapter, effect or product promise.
- One accepted real P00 repeat has completed through the current Scalens path and
  produced a verified local commit plus Closure without primary or remote
  effects. The bounded Rust `scalens p00` command composes
  `plan`, two-phase `prepare`, read-only `status` and `finalize` around the
  implemented Understanding/skill, durable receipt, review/adjudication,
  guarded learning and trusted local-Git contracts. Product Alignment, model
  dispatch, Worker/Critic execution and Root adjudication remain external.
  P00's state, snapshot, checkpoint and Git-stage checks are all rust_native;
  Rust may invoke the external `git` CLI, but no second-language product
  runtime owns a P00 step. P00 never touches the primary checkout or remote
  state, does not push/PR/merge/deploy, and satisfies none of H00/S00–S10.
- Treat Clean Architecture, DDD, SOLID, TDD, and property testing as means of
  reducing sufficient agent context and increasing observable reliability, not
  as folder, trait, layer, test-count, or crate quotas. Default to a modular
  monolith and justify every boundary with a current contract consumer or
  measured context/safety value.
- Record Context Requests and boundary friction as evidence. Do not refactor a
  domain boundary from one anecdote; use the Root-owned evolution and marginal-
  value process in the agent-native foundation.
- Delegation depth is an economic route dimension, not a target. Use existing
  Work Packet, Context Capsule, Context Request, Attempt Receipt and Evidence
  handles for progressive relay; do not add a ContextRelay service/store/score.
  Each actor receives exact model/harness/reasoning/skill identity and one
  finite descendant/context budget. Release changes expire affected depth
  evidence.
- Apply the foundation to both the Worker Orchestration control plane and each
  target project. Reference a scoped source-epoch Agent-Native Project Baseline
  plus an incremental validity receipt, but never emit a scalar readiness
  score, copy our architecture into the target, trigger a second full scan when
  existing planning evidence suffices, or block an ordinary slice on an
  unrelated improvement. A Leverage Candidate must link observed evidence, a
  separate upstream mechanism strategy, unchanged Quality Contract,
  counterfactual, full cost, finite lifecycle decision boundary and removal;
  evidence-backed portfolio `no_change` is valid.
- Keep ADR/foundation, accepted Domain Context Map/Manifests, active policy and
  GateBundles outside every Worker writable surface. Context addenda share one
  finite cumulative budget and may not reconstruct the repository piecemeal.
- Future Session Manager work must keep
  `Project → Workstream/Intent → Run → Session → Job/Artifact`, execution state
  and preservation state separate. Raw transcripts are immutable,
  searchable-on-demand evidence rather than automatic context. Archive is the
  default; `forget_from_registry`, `move_to_system_trash` and `provider_delete`
  remain distinct, and no native recursive delete may bypass the Rust-owned
  descendant/job/worktree/effect/recorded-knowledge/unknown-content cascade
  plan.
- Use a frozen Root-owned rubric for prose/design changes and a gate outside the
  Opus worktree for objective code changes.
- Record live Opus feedback only after Root independently reviews the result.
- Keep `continue.md` current before handing the repository to another agent.

## Understanding checks for risky shared meanings

For risky shared meanings use the existing understanding turn with 1–2
source-bound distinguishing cases. Root freezes expected values first and checks
all declared outputs plus their explanation. A correct number with an invented
consumer consequence is not accepted understanding. A rebrief must not narrow
the oracle to only a downstream boolean. Keep project definitions scoped, record
real mismatches with their exact case, and stop after the one allowed rebrief.
See the canonical Scalens reverse-brief practice reference.
