# Development guide

**2026-10-06 session ownership.** `ExecutionService` assigns a validated session
UUID and takes its exclusive stable lease before reading history. The shared
MCP/CLI/durable-job path holds ownership through provider cleanup, publication
and self-check. A durable marker excludes unknown owner loss; immutable
`session-complete.json` precedes marker removal after proven completion. Legacy
admission checks the intent-bound job even for fresh sessions and permits a
completed ordinary failed recipe only with proven cleanup. Refused pre-execution
contenders clear only their own marker. Tests: `opus_execution_service`,
`opus_execution`, `opus_recovery`, `opus_jobs_fsm` and `scalens_cycle`.
See [session ownership](../plugins/scalens/skills/scalens/references/claude-code-playbook.md#session-ownership).

**2026-10-06 workspace history pilot.** A strictly parsed optional policy in the
sealed execution binding enables raw before/after observations per execution or
correction under existing leases. `opus::workspace_history` owns bounded private
invocation evidence and the pure `opus workspace-history --state-dir DIR
--request FILE` reader. Missing or damaged history cannot fall back to the live
worktree. Provider errors still reach after-capture before self-check; existing
outcome, cost and cumulative diff stay authoritative. No restore or Git state
mutation is added. See [pilot contract](../plugins/scalens/skills/scalens/references/workspace-history.md).

**2026-10-02 backlog corrections.** Capture refuses a first source with a foreign
`--prior`; same-source corrections preserve history and card/ledger count the
highest generated numeric revision. OpenCode recovery with a fresh optional
failure path now persists early refusals, preserves typed errors and measures
runner time; capture retains requested identity while observed identity and
billing stay unknown. Cycle-owned admission refusals retain stable event
ordinals across retry for the proven pre-reservation source/cache codes;
`learning capture --cycle-refusal DIR --refusal-index N` reads them without
dispatch. Other submission failures do not receive a no-launch claim. Saved blocked
preparation uses `--cycle-blocked DIR`; direct bridge source/cache and synchronous
preflight receipts use `--bridge-refusal FILE` under the additive
`scalens.bridge-admission-refusal.v1` contract. Task-call absence does not imply
zero account/local probes or measured charge.
`cost root|codex` keeps missing token dimensions null,
uses cumulative differences and labels quota as account-wide with explicit
comparability reasons. `quota status` excludes incomplete subscriptions from
headroom advice. Runtime inventory observes surviving bridge processes even
without the current release and binds alias/PATH launches through loaded paths;
command-path fallback carries unknown identity and establishes no acceptance.
See [execution inventory](audits/scalens-backlog-execution-20261002.md).

**2026-09-22 shared execution slice.** `opus::execution::ExecutionService` now
owns the delegation scenario. MCP, durable jobs and `opus execute --state-dir
DIR --request FILE` call it directly. Parsing/wire errors and old public MCP
helper paths remain compatible. The accepted reliable-cycle plan
([reliable cycle](architecture/scalens-reliable-cycle-v1.md)) is reduced to the
[current finish line](architecture/scalens-finish-line-20260922.md), the one
active plan.

**2026-09-23 one-command cycle slice.** `scalens cycle
start|status|accept|reject|resume|finish` (`src/cycle.rs`) runs one prepared
(R2) Opus delegation as a persisted state machine in
`<bridge state>/cycles/<id>/`. The directory is 0700, its files are 0600, and
`cycle.json` is `scalens.cycle.v1`. The cycle composes `routing::select`,
`LearningCycle::prepare`, `brief::lint`, `opus::jobs::start|get`,
`opus::prepared::accept_understanding` and `LearningCycle::capture_experience`.
It adds no contract of its own and no validation of its own.

- The transition table is `State::after`. Each write is a temporary file plus an
  atomic rename under the per-cycle lock.
- Files are bound by SHA-256; a changed file is refused.
- `status` reads only job records and makes no provider call.
- `accept` is the only way to `sealed`; there is no auto-accept.
- `finish` adopts the single row a crash may have left, via the read-only
  `LearningCycle::bridge_job_rows`.

Tests: `cargo test --test scalens_cycle` and `cargo test --lib cycle::tests`. See
[the cycle](../plugins/scalens/skills/scalens/references/learning-and-recovery.md#one-command-sequence-scalens-cycle).

**2026-09-23 learning-after-delegation slice.** `learning capture` builds an
experience row from a bridge job record (with its invocation intent), a Luna
receipt, an OpenCode receipt or a retained cycle admission refusal
(`learning/experience/capture.rs`). Root types
only the verdict, cause, family and lessons, and unknown facts stay `unknown`.
The row goes through the existing append-only store with no schema migration:
captured facts are tags and evidence references, and `source:<kind>:<id>`
refuses a second capture without `--prior`. `learning card` and `learning ledger
--format md` (`learning/experience/card.rs`) are deterministic read-only views
grouped by model family through `models::registry()`. `brief lint` and `brief
lint-rules` (`brief/lint.rs`) check a brief against the Root-owned
`plugins/scalens/assets/brief-lint-rules.json`, and `experience-prepare` leaves
out and reports cards a rule covers. Fixtures are in `tests/fixtures/briefs/`
with `index.json`. Tests: `cargo test --test learning_capture`. See
[learning after every result](../plugins/scalens/skills/scalens/references/learning-and-recovery.md#learning-after-every-worker-result).

**2026-09-20 directional experience slice.** New exploratory records live in
SQLite owned by `learning/experience.rs`; see the
[contract and next steps](architecture-experience.md). CLI commands are
`learning experience-record --event FILE` and
`learning experience-query --query FILE`, both with optional `--state-root`.
They do not settle prepared attempts or activate lessons. The DB is primary
state, not a disposable index. Tests: `cargo test --test learning_experience`.

**2026-09-20 quota compatibility fix.** The authenticated usage endpoint's
`seven_day_breakdown` contains client shares (`rows[].percent`), not quota
utilization. The parser excludes only that descriptive key and still validates
all other non-null `seven_day_*` windows. Schema errors suggest inspecting the
response contract; auth errors retain the login instruction. The guard was not
disabled. A rebuilt binary and fresh MCP process passed live preflight and an
Opus 5/high job; an already-running desktop MCP may retain the old executable
until reconnected. See [pilot evidence](archive/2026-09-waves/architecture-pilot-20260920.md).

The Rust-first source gate now runs before Cargo and covers owned `apps`, `src`,
plugin and script trees, pruning build/dependency directories. It rejects
Python/JS/TS source, including JSX; it does not inspect or rewrite third-party
OpenCode/DSH installations. A future frontend exception must be explicit.

**Root** is the host-selected latest Astra at `high`, or the latest Opus when
the user runs Root in Claude Code (user decision 2026-09-22).
See [IA-0004](product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
for role authority and unchanged legacy wire/storage names.

## Scope

The repository and product name is **Scalens**; this guide covers the
implemented Rust runtime and the Scalens subscription bridge. Bounded Opus calls and
local durable jobs work today; they establish no broader H00 or H1 transport
authority. Scalens' canonical orchestration skill lives at
`plugins/scalens/`.

This guide governs the **implemented runtime, Scalens skill and MCP
bridge**. The H1 Worker Orchestration product is still planning-only beyond the implemented
Preview and separately authorized bounded P00 proof components; its accepted
v4 semantic/architectural foundation lives in
Product Alignment, ADRs, the agent-native foundation, technical specification
and executable plan. IA-0002 accepted the session-aware local application,
staged external Rust pilots and early Scalens subscription bridge hardening; the Preview
closed raw-history/lifecycle scope. IA-0003 adds P00 and economically adaptive
N-level delegation without reducing H1. Bounded P00 authority was exercised on
2026-08-22, and an accepted real repeat through the bounded command completed
on 2026-08-23; H1 still requires separate Product Owner permission. Do not
turn planned Worker behavior into current bridge behavior by implication.

The Scalens subscription bridge lets Root obtain one bounded pass from the
latest Claude Opus (Fable only when explicitly selected; retired IDs such as
`claude-opus-5` refused), through the user's Claude.ai Pro or Max subscription. Root retains planning,
validation, FUSE reduction, integration and final authority.

## Source and activation

- Canonical source: `plugins/scalens/skills/scalens/`.
- Active Codex skill path: `~/.codex/skills/scalens`, a direct symlink
  to the canonical source rather than a deployed copy.
- Runtime state, deliberately outside Git: learning `~/.codex/state/scalens`,
  bridge jobs, worktrees and profile `~/.codex/state/scalens-bridge`.
- MCP server name: `scalens`.
- Runtime command: `apps/session-command-center-preview/target/release/scalens opus mcp`.

Edit only the canonical source. After MCP command or configuration changes,
build the release binary, run the full checks, restart
`/Applications/ChatGPT.app` and reconnect the server in Claude Code (`/mcp`);
each persistent MCP process keeps the old binary until it restarts.

## Repository map

```text
README.md                           canonical product explanation
LLM-INDEX.md                        task-specific reading router
continue.md                         current handoff only
apps/session-command-center-preview/ Rust Preview plus the `scalens` command binary
plugins/scalens/                    canonical plugin, skill and route manifests
  .codex-plugin/plugin.json         plugin metadata
  assets/, scripts/                 pinned capability profiles, plugin icons and Critic corpus
  skills/scalens/SKILL.md           compact runtime contract and router
  skills/scalens/agents/openai.yaml Codex UI metadata
  skills/scalens/references/        progressive-disclosure operating guidance
apps/session-command-center-preview/src/opus/
                                    Rust Opus policy, MCP transport and state adapters
docs/audits/                         frozen current-runtime design evidence
docs/adr/                            accepted future-product decision records
docs/architecture/                   future-product contracts and build plan
docs/product/                        Product Alignment and PRD
docs/research/                       source evidence loaded only when relevant
scripts/                             thin bootstrap, validation and activation wrappers
config/nono/                         pinned provider-specific Worker Cell policies
src/deepseek-worker-skills/          cell-staged support skills, separate from the public skill
```

<a id="current-orch-worker-flow"></a>

## Current Scalens Worker flow

The anchor name `current-orch-worker-flow` is kept for existing links.

1. Root freezes a host-neutral CurrentOrchBriefInputV1 and uses
   `scalens route select --request FILE` for the Rust work-class policy’s
   executor/model/effort suggestion. This does not validate or dispatch an exact
   manifest route; preparation and the selected adapter perform that admission.
   The `workerRoutePolicy` in `plugins/scalens/assets/capability-profiles.json`
   names the current identities: `claude-code-opus-high` as primary,
   `claude-code-opus-xhigh` for consequential work, `codex-luna-max` as the cheap
   primary. The former `dsh-flash-beta-native` secondary is retired and cannot
   be selected. A packet that crosses a real component edge includes only its
   optional evidence-backed
   `boundary_contracts`; an internal change omits them.
2. `scalens learning prepare` requires exact `runtime_host_route_id`, calls
   the namespaced selector and then the Rust Brief compiler. Implementation,
   root-cause debugging and simplification stage and bind `ponytail` alongside
   the assigned Worker skill before this step, applied first; unrelated prose or
   research binds only its own skills. The request's `task_role` decides the
   compiled preparation controls: `implementation` binds `boundary-contract`,
   `independent-oracle`, `failure-paths` and `protected-oracle`, another
   declared role binds an explicit empty list, and an absent role records
   `unclassified_task_role`. The `LessonSelectionReceipt` and
   `PreparedDelegation` bind selection, resolved input, route manifest, actual
   staged `SKILL.md` bytes, the control marker and — for execution — the
   accepted UnderstandingReceipt digest. The Brief keeps stable cacheable
   protocol first, bounded context and lessons next, task data last.
3. New, interdisciplinary, medical/business or externally effective work
   passes an UnderstandingReceipt before execution. A mechanical verified
   repeat may skip it. A prepared understanding call runs in
   `isolated-worktree` mode as a no-edit phase the runtime enforces; the bridge
   rejects `filesystem_access: read-only` for a prepared call and rejects an
   understanding turn that wrote to the worktree. New compiled Briefs also bind
   the five-point decision frame: premises/problem, solution requirements,
   candidates, justified choice and expected observable result. Root supplies
   concrete premises and search constraints; use the prepared-aware skeleton
   and validation for the frame extension, preserving old unmarked envelopes.
   A matching frame never replaces oracle coverage or Root acceptance.
   Every supplied boundary maps
   to its Root-frozen oracle; an unknown or contradictory boundary blocks
   execution instead of being guessed by the Worker. Root seals its verdict with
   `scalens learning accept-understanding --prepared FILE --receipt FILE
   [--prior-conflicts N]`, which validates the receipt, preserves the same
   envelope and prints the sealed PreparedDelegation. It selects no lessons and
   touches no learning state; replacing an accepted receipt is refused and
   replaying the same acceptance is idempotent. `scalens cycle` is the default
   Root path through steps 2–3 and the capture after step 5. It runs these exact
   commands, and `cycle accept` stays Root's explicit verdict.
4. The connector stages only curated cell-local skills and runs an exact
   manifest route. Substantive implementation goes to the isolated Opus route
   through `start_claude_job`; cheap objectively checkable work goes to the
   qualified Codex Luna cell, and OpenCode Zen Muse/xhigh accepts explicitly
   public input only. The DSH Flash cells use the pinned `nono` boundary;
   that path is historical and has no selectable route. OpenCode's isolated
   cell does not claim equivalent credential-proxy
   containment.
5. Root validates deterministic gates, an independent Critic and a per-actor
   AttemptReceipt from durable session logs. `scalens learning settle`
   accepts only the matching PreparedDelegation plus Root event and records
   accepted, rejected and zero-delivery attempts. The Worker cannot accept
   itself; exact settlement replay is idempotent, while rework needs a fresh
   prepare/session.
6. Every adjudicated outcome enters the local ledger before another Brief.
   `scalens route fallback` may then propose one proven single-axis alternative
   for a typed zero-byte/no-effect failure. The next attempt still needs a fresh
   selector call and Brief; the policy cannot launch, activate lessons, widen
   budget or replay partial/possibly effective work.
   For a confirmed recurrence, Root additionally follows the canonical
   [recurrence review](../plugins/scalens/skills/scalens/references/recurrence-review.md).
   Closing accounting does not prove prevention. This is an orchestration
   instruction, not an implemented runtime recurrence/admission guard.
7. Failed jobs are recorded durably and stay recorded; the backlog is the view
   of the ones Root has not closed. `scalens opus failures --state-dir DIR`
   lists them and `scalens opus review-failure --state-dir DIR --job-id UUID
   --review FILE` records a review whose `state` is `investigate` or
   `verified_prevention`. Only a matching `verified_prevention` closes a backlog
   item, and closing retains the failure record and its reviews; a changed
   failure resurfaces, and the public projection differs from the private error
   digest. A backlog entry is a failed job, not a proven Worker coding mistake,
   and a cause the evidence does not decide stays `unknown`.

The Root-only `activate/select/deactivate` lifecycle belongs to
`scalens learning`. The preparation and settlement commands deliberately expose
no activation authority; preparing or recording an attempt cannot activate a
lesson.

For bounded P00 components, Rust owns the `plan → prepare → status → finalize`
state/effect boundary, typed evidence validation, structural review/adjudication
and deterministic Closure persistence. P00 is fully rust_native. Rust may invoke
the external `git` CLI for the final local commit, but no external script owns a
P00 stage. Product Alignment, model dispatch, Worker/Critic execution, repair
and Root adjudication remain current Scalens responsibilities outside the command.

Before recording a delivery intent or creating Git objects or refs, P00
`finalize` requires the accepted artifact manifest's `baseline_commit` to equal
the baseline frozen in its run. A different existing commit is rejected even
when the artifact digest matches the accepted checkpoint. Local delivery and
Closure accept full lowercase SHA-1 or SHA-256 Git object IDs; baseline, commit
and tree must use the same format within a receipt. Evidence digests remain
SHA-256 independently of the repository's Git object format.

Use `scalens learning settle` for prepared work. It derives required skill IDs
from the validated compiler's frozen `stable_prefix.skills`, never the actor's
self-declared role. Implementation settlement still requires assigned Ponytail;
unrelated prose may bind only its assigned Worker skill. Every assigned skill
must have actual durable-log evidence; a model's `skills_invoked` prose alone
is not evidence. Standalone `scalens brief validate-attempt` preserves the legacy
Ponytail+Worker check, so it is not the prose recovery path. Missing required
event fields return typed errors before journal writes; corrected replay keeps
the existing idempotence contract. Current registry `active` means
only selection-eligible bounded Candidate Lesson trial under single-user
host/skill authority, not H1 Active Policy.

## Trusted local Git

[`trusted_git.rs`](../apps/session-command-center-preview/src/trusted_git.rs)
is the shared command boundary for P00 source capture and local delivery, Opus
worktrees, CLI repository checks and DSH host checks.
It clears inherited Git configuration/environment overrides and disables
repository hooks, fsmonitor, signing, automatic maintenance and submodule
recursion. Source and review fingerprints use binary diffs with external diff
and textconv disabled, so repository diff helpers cannot replace the bytes
being accepted or run a program during inspection.

Trusted Git operations reject any effective local configuration defining
`filter.<name>.clean`, `.smudge` or `.process`, including unused or empty
settings. Use a repository without configured content filters for this path;
Scalens does not bypass them and silently commit transformed or untransformed
bytes. Conditional includes are checked too: snapshots first create an empty
worktree with `--no-checkout`, then inspect that worktree's effective
configuration before checkout. A filter enabled only for the destination
worktree therefore fails before its helper can execute.

## Current runtime flow

1. Root reads the compact router and decides between `SOL_ONLY` and one Opus
   pass: `PRODUCE`, candidate-visible `CHALLENGE`, or blind `INDEPENDENT`.
2. Root freezes an independent validation method: deterministic gate, source
   verification or Root-owned rubric.
3. The bridge proves Claude.ai Pro or Max subscription routing, disabled extra usage,
   quota reserve and an allowed model family or exact ID before spend.
4. The bridge maps only allowlisted workflows, effort, web, fan-out and
   filesystem boundaries. Unknown or silently degraded authority fails closed.
5. Root validates the result. `FUSE` is Root's reducer over substantive
   independent views, never a Claude slash workflow or fan-out alias.
6. Root may record compact outcome evidence. Raw prompts, answers, credentials
   and OAuth material do not enter the adaptive profile.

Stable pass tags are `opus-produce`, `opus-challenge` and
`independent-opinion`; `sol-opus-fuse` is valid only with the independent pass.
Generic execution tags may be telemetry, but must not contaminate
domain-specific adaptive notes.

## Invariants that code must enforce

- Claude access is Claude.ai Pro or Max subscription only, the latest Opus by
  default; Fable is accepted only when explicitly selected and retired IDs
  such as `claude-opus-5` are refused, with no Anthropic API billing, usage
  credits or provider fallback.
- ChatGPT (Codex/Luna) account credits may be spent (user decision
  2026-09-23: they come from invites). A Luna rollout records the credit
  balance at start and end in its receipt and fails closed only when the
  credit state is unknown or `unlimited`.
- A model outside the requested family, a retired ID or an unresolvable
  latest fails closed. Model versions live only in the manifest's
  `modelFamilies`; see [model families](#model-families-latest-by-default).
- Missing or malformed billing, model, quota, credential, sandbox or capability
  evidence blocks the exact call.
- Opus never writes to the primary workspace. Any write-capable pass uses a
  bridge-owned isolated worktree.
- The bridge never merges, pushes, opens a PR, deploys, publishes or
  automatically cleans a worktree.
- Public web, fan-out, slash workflows, effort and filesystem access stay
  within the runtime allowlists and quota reserves.
- Learning can improve routing and prompts only after comparable Root-reviewed
  evidence. It cannot loosen an invariant or accept its own output.
- Deterministic tests, hashes, source checks, lint and type checks take
  precedence over model confidence.

Every enforcement change needs a deterministic negative test. A prose promise
or self-review is not an enforcement mechanism.

## Which documents to update together

| Change | Minimum synchronized surfaces |
| --- | --- |
| Routing semantics or when Opus adds value | Runtime skill contract, orchestration router, MCP description if observable, evals |
| Claude Code workflow, timeout, liveness or filesystem behavior | Claude Code playbook, bridge implementation, deterministic tests, MCP description |
| Billing, identity, quota, credentials or sandbox | Bridge enforcement, tests, runtime contract, relevant ADR/research if the future boundary changes |
| Public skill behavior or arguments | Runtime contract, UI metadata, MCP schema/description, evals and tests |
| Boundary contract schema, terminology or receipt mapping | Boundary and terminology reference, canonical internal Worker skill, `brief.rs` packet validation, evals |
| Cheap route price, admission window or write qualification | Route policy reference only, plus the capability manifest and the routing/admission Rust modules |
| Storage budget, cache class or cell lifecycle | `storage.rs` and `storage/cells.rs`, their tests, the storage admission reference and this guide's build cache section |
| `scalens cycle` states, files or exit codes | `src/cycle.rs` and its tests, the cycle section of the learning-and-recovery reference, the runtime skill task loop, the `AGENTS.md` runtime command list, evals |
| Brief lint rule (Root-owned) | `plugins/scalens/assets/brief-lint-rules.json` with a bad and a fixed fixture in `tests/fixtures/briefs/` plus `index.json`, and `brief lint-rules` against the real store |
| Future Worker Orchestration decision only | Product Alignment or Intent Amendment, ADR with motivation/outcome, technical/product spec and executable plan as affected; no current runtime edit |

For current collaboration work, read the orchestration router. For Claude Code
execution, read the Claude Code playbook. For a shared component edge or an
ambiguous term, read the boundary and terminology reference. Load other
references only when the change touches them.

The internal Scalens Worker skill (stable binding ID `orch-worker`) at `src/deepseek-worker-skills/orch-worker/SKILL.md`
is a bound input when assigned to a packet. Its hash is checked after execution,
so that packet cannot also edit it. For skill maintenance, assign a separate
immutable authoring skill or let the Worker propose bytes in an allowed output;
Root reviews and integrates them. The current canonical version is accepted.
Keep this internal skill out of the user's global picker: it is loaded by its
explicit packet binding. If a separate local registration exposes it, disable
that canonical `SKILL.md` path with Codex `skills/config/write` or
`[[skills.config]] enabled = false`; `allow_implicit_invocation: false` alone
still permits `$` selection. Public activation registers only `scalens`.

## Development workflow

On the first checkout or after a dependency change:

```bash
./scripts/bootstrap.sh
```

For a normal change:

1. inspect `git status --short` and preserve unrelated work;
2. run `./scripts/check.sh` to establish the actual baseline;
3. edit canonical source and synchronized documentation/evals;
4. add deterministic tests for every new enforceable boundary;
5. rerun `./scripts/check.sh`;
6. run `apps/session-command-center-preview/target/release/scalens activate --check`;
7. restart ChatGPT and reconnect Claude Code's MCP before a live MCP smoke test
   if MCP source changed.

Compare against the last green gate of the current HEAD and quote your own
fresh counts; an older number is never a substitute for a fresh run.

For fast feedback before the full gate, run the affected module's existing
tests. Documentation changes can start with:

```bash
taskpolicy -b nice -n 19 cargo test --manifest-path apps/session-command-center-preview/Cargo.toml --test docs_drift
```

Use temporary state and explicit fixture CLI paths when testing a diagnostic's
logic. Keep installed-CLI checks in the host gate rather than making an ordinary
regression depend on the developer's sessions or CLI release. The model-drift
doctor case in `tests/model_registry.rs` is an example. These focused checks
give feedback earlier; final acceptance still requires the full gate above.

`check.sh` validates Scalens learning, guarded Critic corpus, Brief, Luna,
OpenCode-receipt, P00 checkpoint/Git, identity and profile contracts; runs Rust
fmt/test/clippy and release builds; validates skills, profiles and eval XML.
It does not run a dependency vulnerability audit. Before tests, it runs
`scalens doctor --repository-root "$repo_root"` through Cargo, so missing host
prerequisites stop the gate early with repair guidance. Always use fresh gate
output rather than copying old test counts into a completion claim.

Both response-only and isolated-write Codex dispatch require an initially fresh,
inspectable receipt path before probes or cell lifecycle admission. Existing
files, directories and symlinks are preserved; final `write_json_new` still
refuses a path created later without overwriting it. This precheck does not
reserve the path or qualify a write route.

The release binary owns success and failure receipts. A terminal incomplete
output is recorded as a rejected attempt with identity, usage, launch and
partial-text digest/byte-count evidence; the partial text itself and any retry
permission stay out of the receipt. Retry and reslicing remain Root decisions.

The controller self-check gives each recipe step a fresh 0700 `HOME` directly
under `/tmp` (`/private/tmp/scXXXX` on macOS, at most 24 bytes). The step's
sandbox profile allows writes there just as it does for the step scratch, and
the home is removed together with the scratch. `TMPDIR` stays in the step
scratch, and `CARGO_HOME`/`RUSTUP_HOME` still resolve from the bridge's real
`HOME`. The home has to be this short because bridge tests such as
`--test opus_claude` create the provider scratch under `HOME`, and that scratch
must fit Claude Code's 44-byte native temp budget. A controller that cannot
create the home reports `not_run` with `evidence_unavailable`. The same cause
makes the `self_check` bench unit tests fail in a Worker sandbox that denies
writes to `/tmp`: that failure comes from the environment, not the code.

The self-check controller may reuse the ignored root target of a proven bridge
worktree under controller/worktree leases and a separate exclusive build lease
outside target. Existing storage accounting and terminal-cache collection own
its lifecycle. Unknown/foreign/unmarked/symlink/protected targets or contention
fall back to per-invocation output; scratch and step homes stay fresh and are
removed. The Worker receives no extra capability. A real fixture verifies Cargo
`Fresh` on repeat and rejection of a later type error; production latency gains
remain unmeasured. Focused checks: `cargo test --lib opus::self_check::tests`.

## Live testing

Use only the `scalens` MCP surface. Never invoke `claude` directly or
add an Anthropic API key to make a smoke test pass. A successful live receipt
must prove:

- `billing_mode: claude.ai_subscription`;
- every observed model is a non-retired ID of the requested family (the
  latest Opus by default, Fable only when requested) or equals the requested
  exact ID; a newer one than the registry is reported as `model_drift`, and
  retired `claude-opus-5` never appears;
- extra usage and fallback are disabled;
- requested and effective web, fan-out, filesystem and workflow boundaries
  match.

A denied unnecessary operation is containment evidence, not a reason to widen
the sandbox. Narrow the brief or supply bounded context instead.

## Current Worker connectors

The release binary is the only Scalens runtime entry point. Use
`scalens worker luna` for the Codex routes and `scalens worker opencode` for
OpenCode recovery. `scalens worker deepseek` is the DSH runner; no DSH route is
selectable for production today (see below).

Read-only `scalens worker luna` dispatch failures leave a `status:"failed"`
receipt with `runner_wall_ms` and `dispatch.worker_process_launched` when a
fresh receipt path can be written. These receipts are capturable by
`scalens learning capture`; the launch flag records whether exec was attempted.

The shared Luna/OpenCode process runner uses one monotonic elapsed-time budget
for sending stdin, waiting for process exit and draining stdout/stderr. Each
stage consumes the same budget, including output pipes held open by a
child process after the main CLI exits. Reaching the deadline terminates the
launched process group and returns `timed_out`; input/output errors also clean
up the group. This process budget does not replace per-route preflight checks.

The manifest's primary route is `claude-code-opus-high`, the isolated Opus
Worker; consequential work uses `claude-code-opus-xhigh`.

The cheap primary route is `codex-luna-max`: the `luna` family, qualified on
`gpt-6-luna` at max reasoning, with ChatGPT authentication, a read-only sandbox
and durable rollout evidence on the `codex-cli` harness family. Its read-only
route passed live requalification on Codex CLI `0.157.1` with the narrowing
`--disable` options in use; it cannot write a checkout. The separate
`codex-luna-isolated-write` route runs the same family under a named managed
permission profile and is also promoted based on older `0.153.4` deliveries,
but each dispatch still requires a matching exact-cell `WriteQualification`
over `src`, `target`, `scratch` and `tmp`, recorded on the Codex release
observed at that dispatch. Its new-release write observation remains pending.
No release is pinned: at each dispatch the runner resolves the
native vendor executable behind `~/.local/bin/codex` (never the npm launcher
script, which does not change between releases), hashes it, reads its
`--version`, checks the required `exec` options in `codex exec --help` and
records `harness_observed`. It takes the model family and reasoning from the
route (`--route`), resolves the exact model from the observed CLI's refreshed
catalog (`codex debug models`), checks the digest again before the
spawn and requires the rollout to record the observed release;
`scalens doctor` prints a `harnesses` line per family and
`scalens harness status` the full observation, so an update shows up as a first
observation before any dispatch. `codex-luna-6-max` is a superseded declaration
for the same family and remains unselectable; `codex-luna-max` is the live
read-only route. Cell creation and
qualification have library APIs only; there is no generic public create
command.

The former cheap secondary route `dsh-flash-beta-native` (exact
`deepseek-v4.1-flash-expires-on-0910`) expired on 2026-09-10 and is retired;
its evidence stays readable. The intended cheaper-window policy is history:
`admit_exact_beta` now selects Luna for every request, and no DSH route is
selectable. Read-only research in an isolated cell is not production
qualification. The retired `deepseek-v4-` generation is never its successor. The
DSH connector requires a prepared directory under `~/.dsh/worker-cells/`, pinned
Harness/nono/RTK/patch identities, cell-local Ponytail and Scalens Worker skills
and a passing per-dispatch preflight. Workers may not receive this repository
as their writable cell.

Independent review (`route select` class `independent_review`) selects a
read-only reviewer: the latest Codex Luna at max by default, or on explicit
request Luna at high, the latest opencode-go `deepseek-flash` or `glm-flash`
at max, or the latest opencode-go `mimo` at high. The selected default review
route is `codex-luna-review-max`, currently `declared_unproven`, as are the
other dedicated review routes. The proven `codex-luna-max` response-only route
serves `simple_checked`; it does not qualify a dedicated reviewer. Selection
does not authorize dispatch: prepared review routes require qualification;
direct native candidate calls remain supervised trials. The OpenCode review routes use the
`read-only-worker` profile and refuse any `writable_paths`.

### Model families: latest by default

The manifest's `modelFamilies` registry is the one place a model version
lives (`src/models.rs` embeds and reads it; the fields and resolvers are in
[route policy](../plugins/scalens/skills/scalens/references/route-policy.md)).
Routes, requests, code and current prose name a family; a model target's
`model` is the ID its route was qualified on. The Claude bridge launches the
family alias, the Luna runner refreshes the attested `codex debug models` catalog, and the
OpenCode runner checks `opencode models`; each fails closed before spawn when
the family cannot be resolved.

A model release therefore needs no migration. The bridge accepts and records
the newer same-family ID and reports `model_drift`. Root reads
`scalens models status` (read-only, no provider call, no tokens; it reads
Codex's bundled catalog; `scalens doctor` shows one
amber `models` line on drift) and, when convenient, runs
`scalens models sync --manifest FILE` to print the patch and `--apply` to
write it. `--apply` is Root-only: it edits only `latest` values of a regular
file inside a Git checkout, never one inside the bridge state or a Worker cell.

Tests that mean "the current default" read `models::latest(...)`; tests about
history keep their literal IDs. `tests/model_registry.rs` moves every
family's `latest` and shows that nothing else needs an edit. Never pin a
version string in code; the registry is the one place.

### Harness families

CLI releases work the same way. The manifest's `harnessFamilies`
(`claude-code`, `codex-cli`, `opencode-cli`) declare the entry point, the
`--version` pattern, the help probes and the required and optional
capabilities; routes bind a family and `src/harness.rs` observes it at each
dispatch (native executable, release, SHA-256, capabilities; cached per digest
under `<bridge state>/harness/`). A CLI update needs no code or manifest edit:
the next dispatch records `harness_observed` with `first_observation: true`,
and `scalens harness status [--json] [--claude-bin|--codex-bin|--opencode-bin
FILE] [--bridge-state DIR]` shows it without recording anything. An adapter
that starts using a new option adds it as an optional capability with its
`gain`; a family that declares an authority-widening option fails validation.

`src/quota.rs` builds `scalens quota status`: the Claude rows reuse the job
preflight's auth check and usage fetch (`opus::claude::quota_subscription_usage`,
harness observed with `Recording::ReadOnly`, skipped during a bridge cooldown);
the Codex rows read at most 2 MiB from the end of the most recently modified
rollout in the three newest day directories. `quota::from_readings` is the test
seam. `doctor` calls `quota::codex_status` so the gate stays offline.
`src/storage.rs` collects worktree caches under two leases: the controller
lease `execution.lease` (executions shared, collector exclusive) and one lease
per worktree, `<state>/leases/<sha256 of the canonical worktree path>.lease`,
which `execution.rs` (new, resumed and continued delegations), worktree
creation and finalization hold shared. When the controller lease is busy the
collector takes each candidate's worktree lease exclusively. Open job records
protect only their worktrees (record path, delegation or session mapping); a
job with readable arguments and no session is fresh and claims no existing
worktree. `tests/storage_open_jobs.rs` covers the rules; the race between plan
and removal is guarded by the candidate lease and covered by review only.
`src/cost.rs` builds `scalens cost root|codex`: the Codex side streams rollouts
started up to the interval's end and modified within seven days before it, and
a window missing from a newer event counts as absent rather than reusing an
older reading.

Tests never pin a release. Fake CLIs live in `tests/fixtures/fake_harness.rs`
(native fakes compiled with `rustc`, help texts built from the required
options), and `tests/luna_codex_pin.rs` shows that changing a fake's release
string needs no other edit.

### Environment variables

| Variable | Effect |
| --- | --- |
| `OPUS_BRIDGE_CLAUDE_PATH` | use this Claude Code entry point instead of `~/.local/bin/claude`; it must resolve to a native executable; disables the sealed-release versions-directory lookup |
| `CODEX_HOME` | Codex home for Luna rollouts and skill activation |
| `CLAUDE_CONFIG_DIR` | Claude Code configuration directory used for credentials |
| `DEEPSEEK_HARNESS_DIR` | overrides the DSH harness root |
| `DEEPSEEK_HARNESS_ALLOW_LOCAL_UNSAFE` | allows an unpinned local DSH harness (diagnostics only) |
| `OPUS_BRIDGE_STATE_DIR`, `OPUS_BRIDGE_CREDENTIALS_PATH` | honoured only when `NODE_ENV=test` (test isolation) |
| `OPUS_BRIDGE_E3_FIXTURE[_STOP_AFTER_RECORD]` | E3 fixture tools for tests |
| `SCC_*` | Session Command Center preview settings (see the app README) |

The tertiary route is `opencode-zen-muse-spark-free-xhigh`. OpenCode CLI
`1.18.23` attested provider `opencode`, model
`muse-spark-1.2-contributor-free`, variant `xhigh` and zero observed catalog and
session cost. `xhigh` is the largest exposed variant. Because the provider may
use prompts and completions to train future Meta models, the Rust Brief compiler
rejects this route unless the packet explicitly says
`data_classification: public`.

The DSH connector remains an external Node CLI adapter. Rust validates the
route, cell, credentials and sandbox boundary before starting it; the Harness
and Worker never receive the stored provider key. The adapter has no broker,
routing or fallback authority, and its route identity is checked against the
versioned manifest.

OpenRouter `stealth/ox-alpha` and OpenCode Go `ox-alpha-free` remain separate
historical identities. Their saved qualification evidence and generic endpoint
regression checks remain useful, and the manifest preserves each retired route
under `retiredRouteEvidence` with its `retiredOn`, `retiredReason`, model and
digests. The profile validator refuses a retired id that is still an active
route and refuses a fallback group that contains one, so those ids are absent
from the active catalog rather than switched off inside it.
`routing::retired_model_identity` is the single dispatch decision point, reading
the registry's retired data and applied by the manifest validator, the fallback
policy, the DeepSeek adapter and every family resolver, so
neither the Brief compiler nor the fallback policy may dispatch one for new
work. `Route::parse_historical` still resolves historical DSH route ids for
reading receipts and ledger records, while `Route::parse` adds the retirement
check for anything about to run.

The normal aggregate repository gate validates saved route identities and
contracts but does not repeat live provider calls.

Use RTK only for noisy `cargo test` output and keep the raw external gate. A
credential, Keychain, sibling-cell or unrelated-read probe failure blocks the
route; it is never converted into an adaptive permission. Legitimate friction
such as the observed ambient-PATH `spawn EPERM` may be fixed only with the
smallest counter-probed configuration change. Full provenance and lifecycle
boundaries are in ADR-0039 and the linked research record.

## Build cache and Worker cell storage

Two admission surfaces share one Rust core:

```bash
apps/session-command-center-preview/target/release/scalens storage plan --state-dir DIR --source-root DIR
apps/session-command-center-preview/target/release/scalens storage enforce --state-dir DIR --source-root DIR
apps/session-command-center-preview/target/release/scalens storage cells plan --store-root DIR --source-root DIR [--cell-root DIR]
apps/session-command-center-preview/target/release/scalens storage cells enforce --store-root DIR --source-root DIR [--cell-root DIR]
```

`storage` covers durable Opus job caches, `storage cells` covers the DSH and
Luna cell store. `plan` is read-only, `enforce` evicts only eligible terminal
caches, both print the accounting, and both exit `3` when blocked. Optional
`--cache-bytes`, `--disk-reserve-bytes` and `--job-headroom-bytes` set an
explicit operation budget over the 8 GiB cache, 12 GiB disk reserve and 1 GiB
headroom defaults. The 8 GiB accounting is independent per project within each
Opus state or cell store, not an aggregate host cap. Free space is observed on
the real volume. These checkpoints do not continuously limit a running process.

An entry whose size cannot be read blocks admission by itself, independently of
its cache class: an unmeasured directory is never counted as zero bytes, while an
absent one is a known zero. Ownership is a separate decision, so an already owned
cell can legitimately report an unknown size and still stay owned, preserved and
uncollected. Unknown, foreign and active caches, source checkouts, worktrees,
jobs and receipts are preserved, and the semantics of leases, schema 2 identity
and unmanaged invalidation live in the skill reference
[storage admission](../plugins/scalens/skills/scalens/references/learning-and-recovery.md#storage-admission).

## Pinned local host dependencies

Diagnose the local prerequisites with the built binary:

```bash
apps/session-command-center-preview/target/release/scalens doctor
apps/session-command-center-preview/target/release/scalens doctor --json --repository-root /path/to/scalens
```

`scalens doctor [--json] [--repository-root DIR] [--bridge-state DIR]
[--claude-bin|--codex-bin|--opencode-bin FILE]` performs local inspections and
qualified tool probes. It prints one `harnesses` line per harness family from
the read-only observation (`--version` and help listings only): green (with
`first observed <time>` once a dispatch recorded the release), amber for a
first observation (ready), red for a missing required capability or an
unresolvable executable (not ready). It checks build/check tools on `PATH`.
DSH-only checkout, Node/nono/RTK, patch, sandbox, skill, cell-root and credential
metadata checks run only if a DSH route is selectable. With all DSH routes
retired, missing DSH installations do not block current Scalens work. The
connector's own host-inspection tests and per-dispatch checks remain intact.
Exit status is `0` when all checks pass and `2` when a prerequisite is missing,
invalid or mismatched. Text output lists failures with repair guidance; JSON
returns `schema_version`, `ready` and individual `checks`.

Doctor creates no cells, installs nothing and makes no provider calls. Its
success establishes these local prerequisites; exact route, account, quota,
credential usability and per-dispatch containment still need their normal
checks. Restore the pinned components below rather than loosening their
version or digest checks.

The qualified DSH checkout is `~/.dsh/harness-checkouts/dsh-v0.1.0-rc.7` at
`99f6f02fecdb7dff40c3fbc9470f5907c29f74ca`. Its locked dependencies and
`build:lib:host` output must exist before the host containment gate.
The qualified `nono 0.74.0` executable lives at
`~/.local/share/scalens/tools/nono/0.74.0/nono`, outside Homebrew's moving symlink.
The existing SHA-256 and version checks remain mandatory. On this host, the
exact bytes came from the Homebrew `0.74.0` `arm64_tahoe` bottle, blob
`6258568f63774b692fc04539644b8d92faf3439f88a392ab4ca59beee3ee386d`;
the executable digest is `NONO_SHA256` in the Rust adapter.
`bootstrap.sh` currently runs the gate; it does not provision these dependencies.

## Activation contract

`scalens activate --check` confirms that the stable skill path resolves to
canonical source. `scalens activate --apply` may create a direct symlink only
when its target is absent; it refuses occupied paths, copied trees, broken
links and links to another source.

There is intentionally no synchronization or copy step. Never point the MCP
configuration at a temporary worktree, generated audit copy or unverified
build. Do not commit runtime telemetry, credentials, OAuth material, managed
worktrees or untracked build artifacts.

## Future Worker Orchestration route

Before discussing or implementing the future product, follow the route in
`LLM-INDEX.md`. Its core boundary is Product Alignment before planning,
Worker-aware plans before dispatch, isolated and author-independently
verifiable Work Packets, heterogeneous criticism, Root adjudication and a
quality-first economic comparison. The full accepted semantics belong to the
linked normative documents, not to this maintenance guide.

## Fable and long calls (2026-09-07)

The dated qualification used `claude-fable-5-1`. Current explicit Fable requests launch the `fable` family alias; Opus remains the default. `start_claude_job` returns a durable ID, and `get_claude_job` retrieves the persisted result across MCP connections. Defaults: four hours of execution, maximum twelve. The worker is a separate `scalens opus job-run` process; short MCP disconnects do not kill it. State lives in the private bridge `jobs/` directory. Preserve subscription, credit, identity, quota and sandbox guards. This scoped local bridge extension is not acceptance of future H1 lifecycle features.

## Model/effort changes and process provenance

For a few user statements or a new release, use the canonical
[adaptation reference](../plugins/scalens/skills/scalens/references/model-adaptation.md).
`route select --request FILE --manifest FILE` validates and previews a proposal
without dispatch. After a policy change rebuild the embedded cycle policy.
Sol candidates use the existing native `worker luna --route ID` command;
read-only candidate evidence never grants a production write cell.

`doctor --json` now includes `runtime`: PID/start time, loaded executable
device/inode versus the current release file, open jobs and registered
worktrees. Unknown observations remain unknown. `different_loaded_file` means
a retained process still loaded other bytes; reconnect its owner after a build.
This report stops nothing and never declares a worktree accepted or disposable.
