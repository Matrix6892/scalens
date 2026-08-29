# Orch — development entry point

This repository is the staged development source of **Orch**. GPT-5.6 Sol
(ChatGPT) is the sole root orchestrator and final acceptance authority. The
current Worker policy uses Luna/max first, Flash/max second and Muse/xhigh only
for explicitly public input. The product runtime is a single Rust release
binary, `apps/session-command-center-preview/target/release/orch`; it keeps the
legacy `delegate-to-opus` subscription bridge as a bounded optional adapter.
H1 Worker Orchestration stays planning-only beyond the separately authorized
Preview and bounded P00 proof components; those P00 components grant no H1
authority.

## Orch

- GPT-5.6 Sol (ChatGPT) is the sole root orchestrator, final planner, verifier,
  integrator, policy promoter and acceptance authority. A bounded delegated
  actor may coordinate children only inside its frozen parent packet; it never
  becomes a second final authority.
- The versioned manifest owns Worker routing: Codex Luna/max is primary,
  DeepSeek Harness Flash/max is secondary, and OpenCode Zen Muse/xhigh is a
  public-input-only tertiary route. Ox Alpha is retained as historical evidence
  but disabled for new selection. Models and harnesses are adapters behind
  replaceable seams, not hardcoded semantic roles.
- Delegation learning is recorded in local runtime state and validated through
  `orch learning score|record|select|prepare|settle|evaluate-lessons`. One
  anecdote never changes routing; recommendations are prospective, Sol-owned
  and versioned.
- The Delegate Opus bridge currently passes exact `claude-opus-5`, Claude.ai
  Max and disabled-extra-usage preflight for bounded planning/challenge calls.
  H00 durable jobs remain blocked: a successful synchronous call does not
  prove disconnect/reconnect transport. No overnight automation is enabled
  (the heartbeat automation is paused).

## Start here

1. On a cold start, read `README.md` for the product promise and the strict
   current implemented versus future Worker Orchestration boundary.
2. Read `LLM-INDEX.md` and choose one task-specific route. Do not load the full
   documentation corpus by default.
3. Read `continue.md` for current state and the next safe action.
4. For legacy adapter work, read `src/delegate-to-opus/SKILL.md`,
   `docs/DEVELOPMENT.md`, and only the directly relevant reference. Start with
   `orchestration-router.md` for collaboration changes or
   `claude-code-playbook.md` for Claude Code execution changes.
5. For future Worker Orchestration work, follow the product or implementation
   route in `LLM-INDEX.md`; never infer current behavior from planned docs.
6. Run `git status --short` and `./scripts/check.sh` before editing.

## Source and activation

- Canonical Orch skill:
  `plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/`
- Active Orch skill link:
  `/Users/mshkurat/.codex/skills/orchestrate-deepseek-harness` -> the canonical
  Orch skill above.
- Canonical repository alias: `/Users/mshkurat/repos/orch` ->
  `/Users/mshkurat/repos/delegate-to-opus`. The old physical path remains the
  compatibility target until a separately verified cutover.
- Compatibility adapter source: `src/delegate-to-opus/`
- Compatibility skill link: `/Users/mshkurat/.codex/skills/delegate-to-opus` ->
  `/Users/mshkurat/repos/delegate-to-opus/src/delegate-to-opus`
- Orch learning state: `/Users/mshkurat/.codex/state/orch/`
- Delegate Opus state: `/Users/mshkurat/.codex/state/delegate-to-opus/`
- MCP (протокол вызова инструментов) configuration:
  `/Users/mshkurat/.codex/config.toml`, server name `opus_subscription`; the
  command is `orch opus mcp`.

Edit only the appropriate canonical source. Active skill paths are deliberately
direct symlinks, not copied deployments. Build the release binary with
`cargo build --release --bin orch --manifest-path
apps/session-command-center-preview/Cargo.toml`, run `./scripts/check.sh`, and
confirm activation with
`apps/session-command-center-preview/target/release/orch activate --check`.
Restart the
canonical `/Applications/ChatGPT.app` after the MCP command or its config
changes so the persistent MCP process starts the new binary. Use
`apps/session-command-center-preview/target/release/orch activate --apply`
only if a link is absent; the Rust command refuses to replace any occupied
path.

Do not commit runtime telemetry (`events.jsonl`, `profile.json`), credentials,
OAuth material, worktrees, or untracked build artifacts.

## Product runtime entry point

Use the release binary after building it:

```text
apps/session-command-center-preview/target/release/orch learning ...
apps/session-command-center-preview/target/release/orch brief ...
apps/session-command-center-preview/target/release/orch worker luna ...
apps/session-command-center-preview/target/release/orch worker opencode ...
apps/session-command-center-preview/target/release/orch worker deepseek ...
apps/session-command-center-preview/target/release/orch opus mcp
```

`orch worker deepseek` is the Rust controller for the pinned DSH route.
`orch learning prepare` must call the selector before every Brief;
lessons are never inserted by a provider-specific branch. Invalid output,
missing skills and validator rejection remain durable rejected attempts.

Rust owns the product contracts and checks. It launches the external `git`,
Claude Code, Codex CLI, OpenCode CLI and DSH Node CLI only as bounded adapters;
those programs do not become Orch authorities. Shell remains only for the
short repository build and aggregate check entry points.

## Non-negotiable invariants

- GPT-5.6 Sol remains the sole root orchestrator, verifier, integrator, FUSE
  reducer, policy promoter and final authority. Nested coordinators may narrow
  work but never widen parent intent, Quality Contract, GateBundle, routes,
  surfaces, cumulative budget or authority.
- Claude access is Claude.ai Max subscription only, exact
  `claude-opus-5`, with no API billing, fallback provider, or usage credits.
- Unknown billing, model, quota, credential, or sandbox state fails closed.
- Muse is allowed only when the packet explicitly declares public data; private
  or implicit classification fails closed because the provider may use inputs
  to train future Meta models.
- Opus never edits the primary workspace. Writes require a bridge-owned
  isolated worktree; merge, push, PR creation, and cleanup are never automatic.
- Public web, fan-out, slash workflows, effort, and filesystem access remain
  bounded by the existing allowlists and quota thresholds.
- Learning may improve routing and prompts only after comparable evidence; it
  must never weaken a safety invariant.

## Change discipline

Future Worker Orchestration bullets in this section are a derived safety and
editing summary. Accepted Product Alignment and ADRs own product intent; the
technical specification owns exact planned contracts. This entry file never
overrides them.

- Preserve backward compatibility unless a concrete enforcement gap requires
  an interface change.
- Keep collaboration semantics separate from validation and Claude execution.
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
  Sol-owned workspace outside the Worker Workspace. When a Work Packet crosses
  a component boundary, its optional `boundary_contracts` bind only the stable
  contract ID, `consumes | provides | changes` relation, exact evidence handle
  and Sol-frozen oracle; omit them for internal changes. Every executing actor
  maps each supplied boundary to that oracle in its UnderstandingReceipt and
  stops rather than guessing an undocumented or contradictory boundary.
- Build material behavior through one executable walking skeleton with visible
  boundary fakes and consumer contracts before parallel real modules. Fakes
  never satisfy final eligibility for a Product-Owner-accepted `real_required`
  adapter, effect or product promise.
- One accepted real P00 repeat has completed through the current-Orch path and
  produced a verified local commit plus Closure without primary or remote
  effects. The bounded Rust `orch p00` command composes
  `plan`, two-phase `prepare`, read-only `status` and `finalize` around the
  implemented Understanding/skill, durable receipt, review/adjudication,
  guarded learning and trusted local-Git contracts. Product Alignment, model
  dispatch, Worker/Critic execution and Sol adjudication remain external.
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
  domain boundary from one anecdote; use the Sol-owned evolution and marginal-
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
- Use a frozen Sol-owned rubric for prose/design changes and a gate outside the
  Opus worktree for objective code changes.
- Record live Opus feedback only after Sol independently reviews the result.
- Keep `continue.md` current before handing the repository to another agent.

## Validation

Run:

```bash
./scripts/bootstrap.sh   # first checkout or dependency change
./scripts/check.sh       # normal full gate
apps/session-command-center-preview/target/release/orch activate --check
apps/session-command-center-preview/target/release/orch activate --apply # only when absent
```

The full gate must finish green before claiming completion.
