# Scalens — development entry point

Root is GPT-6 Astra (`gpt-6-astra`) at high effort, the single orchestrator,
or Claude Opus 5.5 (`claude-opus-5-5`) when the user runs Root in Claude Code
(user decision 2026-09-22).
Read [IA-0004](docs/product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
for root identity, legacy field compatibility and historical evidence.

This repository is the staged development source of **Scalens**. Root
(ChatGPT, or Claude Code when Root is Opus 5.5) is the sole root orchestrator
and final acceptance authority. The current Worker policy uses exact Opus
5.5/high for substantive implementation, xhigh for consequential or complex
code, and qualified Luna/max for simple
objectively checkable work. The exact Flash 4.1/max cheap secondary is defined
but not selectable for production until its Harness qualifies, so cheap work
lands on Luna today. The product runtime is a single Rust release
runtime, `apps/session-command-center-preview/target/release/scalens`, with
`orch` as a compatible command alias; it keeps the
legacy `delegate-to-opus` subscription bridge as a bounded optional adapter.
H1 Worker Orchestration stays planning-only beyond the separately authorized
Preview and bounded P00 proof components; those P00 components grant no H1
authority.

The [accepted Scalens wave](docs/product/scalens-wave-20260909.md) authorizes
A–E implementation, extended by the user's automatic improvement and native
environment repair requests (F/G). Its routing policy is Opus/high (Opus 5 at
authorization, exact Opus 5.5 since 2026-09-22) for substantive implementation,
xhigh for financial/recovery/complex work; qualified Luna/max or exact
DeepSeek 4.1/max for simple work. V4 and Ox remain historical only. That is the wave's authorized intent; the exact Flash route is
still not selectable for production, so read the active manifest and
`continue.md` for what may actually be dispatched today. The active manifest
records exact route qualification.
Max requires an explicit request. No nested fan-out; at most two Workers.

## Scalens

- Root is the sole root orchestrator, final planner, verifier,
  integrator, policy promoter and acceptance authority. A bounded delegated
  actor may coordinate children only inside its frozen parent packet; it never
  becomes a second final authority.
- The versioned manifest owns Worker routing: Opus/high is primary with
  consequential xhigh; qualified Luna/max serves simple work, and the exact
  Flash 4.1/max entry `dsh-flash-beta-native` keeps `selectionEnabled: false`
  pending a clean pinned Harness artifact and overlay digest.
  OpenCode Zen Muse/xhigh remains explicitly public-input-only. Ox Alpha and
  V4 are outside the active catalog: their evidence stays readable through
  `retiredRouteEvidence` and `Route::parse_historical`, while
  `routing::retired_model_identity` refuses any new dispatch naming them.
  Models and harnesses are adapters behind
  replaceable seams, not hardcoded semantic roles.
- Delegation learning is recorded in local runtime state and validated through
  `orch learning score|record|select|prepare|settle|evaluate-lessons`. One
  anecdote never changes routing; recommendations are prospective, Root-owned
  and versioned.
- The Scalens subscription bridge currently passes exact `claude-opus-5-5` by
  default (`claude-opus-5` only when explicitly selected), Claude.ai
  Max and disabled-extra-usage preflight for bounded isolated implementation
  and analysis. Explicit-phase prepared calls and recoverable local durable
  jobs are implemented; broader H00/H1 claims still need their own evidence.
  No overnight automation is enabled
  (the heartbeat automation is paused).

## Start here

1. On a cold start, read `README.md` for the product promise and the strict
   current implemented versus future Worker Orchestration boundary.
2. Read `LLM-INDEX.md` and choose one task-specific route. Do not load the full
   documentation corpus by default.
3. Read `continue.md` for current state and the next safe action.
4. For delegated work, read `plugins/scalens/skills/scalens/SKILL.md`,
   `docs/DEVELOPMENT.md`, and only the directly relevant reference. Start with
   `orchestration-router.md` for collaboration changes or
   `claude-code-playbook.md` for Claude Code execution changes.
5. For future Worker Orchestration work, follow the product or implementation
   route in `LLM-INDEX.md`; never infer current behavior from planned docs.
6. Run `git status --short` and `./scripts/check.sh` before editing.

## Source and activation

- Canonical skill: `plugins/scalens/skills/scalens/`.
- Active link: `/Users/mshkurat/.codex/skills/scalens` -> the canonical skill.
- Physical repository: `/Users/mshkurat/repos/scalens`.
- Temporary compatibility link: `/Users/mshkurat/repos/delegate-to-opus` ->
  `/Users/mshkurat/repos/scalens`. Preserve it while historical jobs use it.
- The intermediate `repos/orch` alias and both old active skills are retired.
- Subscription adapter: `apps/session-command-center-preview/src/opus/`;
  Claude/DeepSeek instructions are internal references of `$scalens`.
- Scalens learning state (legacy path): `/Users/mshkurat/.codex/state/orch/`
- Scalens bridge state (legacy path): `/Users/mshkurat/.codex/state/delegate-to-opus/`
- MCP (протокол вызова инструментов) configuration:
  `/Users/mshkurat/.codex/config.toml`, server name `opus_subscription`; the
  command is `scalens opus mcp`; existing tool IDs stay unchanged.

Edit only the appropriate canonical source. Active skill paths are deliberately
direct symlinks, not copied deployments. Build the release binary with
`cargo build --release --bin scalens --bin orch --manifest-path
apps/session-command-center-preview/Cargo.toml`, run `./scripts/check.sh`, and
confirm activation with
`apps/session-command-center-preview/target/release/scalens activate --check`.
Restart the
canonical `/Applications/ChatGPT.app` after the MCP command or its config
changes so the persistent MCP process starts the new binary. Use
`apps/session-command-center-preview/target/release/scalens activate --apply`
only if a link is absent; the Rust command refuses to replace any occupied
path.

Do not commit runtime telemetry (`events.jsonl`, `profile.json`), credentials,
OAuth material, worktrees, or untracked build artifacts.

## Product runtime entry point

Use the release binary after building it. `scalens` is the canonical command
name and `orch` remains a compatibility alias of the same implementation, so
either spelling works in existing scripts and receipts:

```text
apps/session-command-center-preview/target/release/scalens learning ...
apps/session-command-center-preview/target/release/scalens brief ...
apps/session-command-center-preview/target/release/scalens route select ...
apps/session-command-center-preview/target/release/scalens storage plan ...
apps/session-command-center-preview/target/release/scalens storage cells plan ...
apps/session-command-center-preview/target/release/scalens worker luna ...
apps/session-command-center-preview/target/release/scalens worker opencode ...
apps/session-command-center-preview/target/release/scalens worker deepseek ...
apps/session-command-center-preview/target/release/scalens opus mcp
```

`scalens worker deepseek` is the Rust controller for the pinned DSH route.
`scalens learning prepare` must call the selector before every Brief;
lessons are never inserted by a provider-specific branch. Invalid output,
missing skills and validator rejection remain durable rejected attempts.

Rust owns the product contracts and checks. It launches the external `git`,
Claude Code, Codex CLI, OpenCode CLI and DSH Node CLI only as bounded adapters;
those programs do not become Scalens authorities. Shell remains only for the
short repository build and aggregate check entry points.

## Build cache discipline

Generated caches have a separate lifecycle from retained source, worktrees and
receipts. Default Opus admission allows 8 GiB of project caches while preserving
12 GiB of free disk plus 1 GiB next-job headroom. These are admission thresholds,
not a continuous hard quota. Every synchronous/durable bridge execution holds
the stable controller lease; never replace it with a lock inside `target`.

Use `scalens storage plan --state-dir DIR --source-root DIR` for read-only
accounting, and `scalens storage enforce` with the same flags for bounded
collection. Optional `--cache-bytes`, `--disk-reserve-bytes` and
`--job-headroom-bytes` set an explicit operation budget. Exit 3 means blocked;
unknown, foreign and active caches stay preserved. Source checkout caches,
including the running release, require a separate Root-owned cleanup decision.
Retain warm eligible caches while below budget. Do not delete worktrees, prune
Git registrations, or treat an arbitrary target-like directory as disposable.
Use the primary build target for Root checks and dev/test `debug=0`,
`incremental=false`; keep required release/helper binaries.

The DSH/Luna cell lifecycle is integrated and uses its own store-scoped
commands, `scalens storage cells plan|enforce --store-root DIR --source-root DIR
[--cell-root DIR]`, with the same optional byte-budget flags. Store-owned
`.orch-cells/<cell-name>` keeps the activity lease and lifecycle record outside
Worker-writable paths, schema 2 binds the actual filesystem incarnation, and an
unreadable size blocks admission on its own regardless of the cache class,
because an unmeasured directory is never counted as zero.

## Non-negotiable invariants

- Root remains the sole root orchestrator, verifier, integrator, FUSE
  reducer, policy promoter and final authority. Nested coordinators may narrow
  work but never widen parent intent, Quality Contract, GateBundle, routes,
  surfaces, cumulative budget or authority.
- Claude access is Claude.ai Max subscription only, exact
  `claude-opus-5-5` by default, exact `claude-opus-5` only when explicitly
  selected, or explicitly requested `claude-fable-5-1`, with no API billing,
  fallback provider, or usage credits.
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

## Validation

For risky shared meanings use the existing understanding turn with 1–2
source-bound distinguishing cases. Root freezes expected values first and checks
all declared outputs plus their explanation. A correct number with an invented
consumer consequence is not accepted understanding. A rebrief must not narrow
the oracle to only a downstream boolean. Keep project definitions scoped, record
real mismatches with their exact case, and stop after the one allowed rebrief.
See the canonical Scalens reverse-brief practice reference.

Run:

```bash
./scripts/bootstrap.sh   # first checkout or dependency change
./scripts/check.sh       # normal full gate
apps/session-command-center-preview/target/release/scalens activate --check
apps/session-command-center-preview/target/release/scalens activate --apply # only when absent
```

The full gate must finish green before claiming completion. The last Root-run
wave gate passed 390 Rust tests, Clippy, release, activation and 77 XML eval
definitions; quote your own fresh output instead of reusing that count.

## Explicit bridge extension — 2026-09-07

The user authorized Fable support and long-response recovery. The compatibility adapter now offers detached local jobs with explicit exact model selection; this scoped bridge work does not authorize future H1 orchestration. Use the updated runtime skill for waiting and retrieval.
