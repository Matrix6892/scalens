# Scalens — development entry point

Scalens lets one expensive orchestrator (**Root**) hand bounded tasks to
cheaper Workers and accept the results without lowering quality. This
repository is its staged development source. The product runtime is one Rust
release binary, `apps/session-command-center-preview/target/release/scalens`.

**Root** is the latest Astra (high effort) in the Codex host, or the latest
Opus when the user runs Root in Claude Code (user decision 2026-09-22,
[IA-0004](docs/product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)).
Root is the sole orchestrator, planner, verifier, integrator, policy owner and
final acceptance authority.

## Who follows what

- **Root** follows this whole file.
- **A Worker** (any model running a Scalens packet, a Codex/OpenCode cell or
  an isolated Claude worktree) follows its Brief. The steps marked
  *Root only* below are not a Worker's: do not run `./scripts/check.sh` or the
  full test suite unless the Brief assigns it, and never write outside the
  paths the Brief grants.

## Start here (Root only)

1. Cold start: `README.md` for the product promise and the strict boundary
   between what is implemented today and planned Worker Orchestration.
2. `LLM-INDEX.md`: choose one task-specific route. Do not load the whole
   documentation corpus.
3. `continue.md`: current state and the next safe action.
4. Delegated work: `plugins/scalens/skills/scalens/SKILL.md`,
   `docs/DEVELOPMENT.md` and only the directly relevant reference.
5. Planned Worker Orchestration (H1) work: the product route in
   `LLM-INDEX.md` plus
   [change discipline](docs/architecture/change-discipline.md). Never infer
   current behavior from planned documents. H1 stays planning-only; the
   bounded P00 proof grants no H1 authority.
6. `git status --short` before editing. Run `./scripts/check.sh` first when
   the last green gate is not from the current HEAD.

## Routing today

The versioned manifest `plugins/scalens/assets/capability-profiles.json` owns
routes and model families; `scalens route select --request FILE` is the
executable decision. In short:

| Work | Worker |
| --- | --- |
| substantive implementation | latest Opus at `high` |
| financial, recovery, complex code | latest Opus at `xhigh` |
| simple, objectively checkable | latest Luna on the qualified route at `max` |
| independent review (read-only) | latest Luna at `max` (`high` on request); Flash reviewers only on explicit request |
| mechanical | deterministic Rust or Root |

- **Latest by default.** `modelFamilies` in the manifest is the one place a
  model version lives. Routes, requests, code, tests and current prose name a
  family (`opus`, `fable`, `astra`, `luna`, `deepseek-flash`, `glm-flash`,
  `muse`); the runner resolves its latest at dispatch (the Claude Code alias,
  `codex debug models`, `opencode models`). A new release needs no code, test
  or document change: the bridge records the observed exact ID and reports
  `model_drift`, and Root reviews `scalens models status` and runs
  `scalens models sync --manifest FILE --apply` when convenient. An exact ID
  request stays strict, and a prepared delegation keeps the exact ID bound at
  prepare time. Never pin a version string in code.
- **Observed harnesses.** Routes bind a harness family (`claude-code`,
  `codex-cli`, `opencode-cli`), never a CLI release. Each dispatch resolves the
  native executable, reads its release and digest, checks the required options
  in the real `--help` output (no tokens, no network) and records
  `harness_observed`; a release never seen before runs as
  `first_observation: true` for Root to review with `scalens harness status`.
  A CLI update needs no code, manifest or test edit. A prepared delegation
  refuses `harness_changed_since_prepare` after an update; prepare it again.
  Optional options are used only when they narrow a call; never adopt a
  fallback model, a permission or sandbox bypass or network access because a
  CLI offers it.

- Match the ritual to the risk (R0 review, R1 ordinary change, R2
  recovery/money/concurrency); see the table at the top of the SKILL task loop.
- For Opus, `max` needs an explicit user request. At most six Workers run at
  the same time (user decisions 2026-09-24/25, was two): at most three of them
  write (isolated worktrees with local builds) and at most two are Opus (they
  share the subscription window with Root); read-only reviewers and research
  fill the rest. A reviewer is never from the author's model family or vendor
  (Luna may assist Sol but does not review Sol's work). No nested fan-out.
- The exact beta Flash identity expired on 2026-09-10 and is not dispatchable.
  Ox Alpha, V4 and `claude-opus-5` are retired as registry data
  (`modelFamilies.*.retired`); their evidence stays readable
  (`retiredRouteEvidence`, `Route::parse_historical`) and
  `routing::retired_model_identity` refuses any new dispatch naming them.
- OpenCode Zen Muse is allowed only for packets that explicitly declare public
  data.
- Root may run a narrow task on a model outside the manifest as a *ledger
  experiment* (see SKILL.md). That records an observation in
  `docs/worker-trust-ledger.md`; it is not a route and grants nothing.
- Delegation learning lives in local runtime state and goes through
  `scalens learning score|record|select|prepare|settle|evaluate-lessons`.
  One anecdote never changes routing; recommendations are Root-owned and
  versioned.

## Non-negotiable invariants

- Root stays the only final authority. A delegated coordinator may narrow work
  inside its frozen packet but never widens intent, quality contract, gates,
  routes, surfaces, budget or authority. A model claiming a root identity is
  still a Worker.
- Claude access is the Claude.ai Max subscription only: the latest Opus by
  default, Fable only on explicit request. No API billing, fallback provider
  or usage credits.
- Unknown billing, quota, credential or sandbox state fails closed. A model
  outside the requested family, a retired ID or an unresolvable latest fails
  closed.
- Model versions live only in the `modelFamilies` registry. Code, tests and
  current-state prose name a family; dated history and qualification evidence
  keep their exact IDs.
- Muse only with explicitly public data; private or implicit classification
  fails closed, because the provider may train on inputs.
- An Opus Worker never edits the primary checkout. Its writes happen only in a
  bridge-owned isolated worktree; merge, push, PR creation and cleanup are
  never automatic. Root integrates.
- Public web, fan-out, slash workflows, effort and filesystem access stay
  within the existing allowlists and quota thresholds.
- Worker output is an untrusted draft. Root runs the private gate outside the
  Worker's workspace; self-review is never acceptance.
- Learning may improve routing and prompts only after comparable evidence and
  never weakens a safety invariant.
- Do not commit runtime telemetry (`events.jsonl`, `profile.json`),
  credentials, OAuth material, worktrees or untracked build artifacts.

## Source and activation

- Physical repository: `/Users/mshkurat/repos/scalens`. Canonical skill:
  `plugins/scalens/skills/scalens/`; the active link
  `/Users/mshkurat/.codex/skills/scalens` points at it directly (a symlink,
  not a copy). Edit only the canonical source.
- Compatibility symlinks outside the repository, kept for history only:
  `/Users/mshkurat/repos/delegate-to-opus` -> this repository (the Git links
  of 47 historical worktrees resolve through it), and the former state paths
  `~/.codex/state/orch`, `~/.codex/state/delegate-to-opus` and
  `~/.local/share/orch` -> their new locations, so absolute paths in old
  records stay readable. New code and documents never use these names.
- Subscription adapter: `apps/session-command-center-preview/src/opus/`.
  Its Claude/DeepSeek instructions are internal references of the skill.
  No overnight automation is enabled (the heartbeat automation is paused).
- State (default paths): learning `/Users/mshkurat/.codex/state/scalens`, bridge
  `/Users/mshkurat/.codex/state/scalens-bridge`.
- MCP server `scalens`, command `scalens opus mcp`, configured in
  `/Users/mshkurat/.codex/config.toml` and in Claude Code (`claude mcp list`).
  After the binary or its config changes, restart `/Applications/ChatGPT.app`
  and reconnect the server in Claude Code (`/mcp`) so the persistent process
  runs the new binary.
- Build and activate:
  `cargo build --release --bin scalens --manifest-path apps/session-command-center-preview/Cargo.toml`,
  then `scalens activate --check`. Use `scalens activate --apply` only when a
  link is absent; it refuses to replace an occupied path.

## Runtime commands

`scalens` is the command:
`learning`, `cycle start|status|wait|accept|reject|resume|continue|redispatch|reroute|finish`, `brief`,
`route select`, `models status|sync`, `harness status`, `quota status`,
`cost root|codex`, `storage plan|enforce`, `storage cells plan|enforce`,
`worker luna|opencode|deepseek`, `p00`, `opus mcp`. `scalens models status`
and `scalens harness status` are read-only, make no provider call and spend no
tokens; `scalens doctor` prints one `models` line that turns amber on drift
and one `harnesses` line per family (green; amber for a first observation; red
for a missing required option or an unresolvable executable). `scalens quota
status` shows every subscription's limit windows (Claude through the bridge's
existing zero-token usage reading, Codex from its rollout files; OpenCode Go and
OpenRouter stay `unknown`); `doctor` adds a `quota` line from the Codex files
only and stays offline. `scalens cost root|codex` measure what an interval
cost: Root's tokens from a Claude Code transcript, and the Codex weekly-limit
delta and tokens from the rollouts. Both are read-only views; routing does not
consume them yet. `scalens learning prepare`
calls the selector before every Brief; invalid output, missing skills and
validator rejection stay durable rejected attempts. `scalens cycle` is the default
path for one prepared Opus delegation. It composes route select, `learning
prepare`, `brief lint`, the durable jobs, `accept-understanding` and `learning
capture` into a persisted state machine under `<bridge state>/cycles/<id>/`.
`cycle accept` is Root's explicit judgment; there is no auto-accept. `cycle
status` recovers from job records with no provider call. Rust owns the product contracts and launches `git`, Claude Code,
Codex CLI, OpenCode CLI and the DSH Node CLI only as bounded adapters. Shell
remains only for the build and aggregate check scripts.

The bounded `scalens p00` command (plan, two-phase prepare, status, finalize)
has completed one accepted real repeat with a verified local commit. It never
touches the primary checkout or remote state and satisfies none of H00/S00–S10.

## Build caches

Caches have their own lifecycle, separate from source, worktrees and receipts.
Opus admission allows 8 GiB of project caches while keeping 12 GiB free disk
plus 1 GiB next-job headroom (admission thresholds, not a hard quota). Every
bridge execution holds the stable controller lease (shared) and, for each
worktree it uses, that worktree's lease under `<state>/leases/`; never replace
either with a lock inside `target`. While executions run, the collector removes
only a finished worktree's cache whose own lease it can take exclusively. An
open job protects only its worktree (a continuation resolves it through its
session); an open job whose worktree cannot be resolved, or a live execution
holding only the controller lease (an older binary), still protects every
cache. After a binary update restart every bridge process before relying on
scoped collection.

- `scalens storage plan|enforce --state-dir DIR --source-root DIR` accounts and
  collects bridge caches; `storage cells plan|enforce --store-root DIR
  --source-root DIR [--cell-root DIR]` does the same for DSH/Luna cells.
  Optional `--cache-bytes`, `--disk-reserve-bytes`, `--job-headroom-bytes`.
  Exit 3 means blocked.
- Unknown, foreign, active and unmeasurable caches are preserved; an
  unreadable size blocks admission. Source checkout caches (including the
  running release) need a separate Root decision.
- Retain warm eligible caches while below budget. Root checks use the primary
  build target with dev/test `debug=0`, `incremental=false`; keep required
  release/helper binaries.
- Never delete worktrees, prune Git registrations or treat an arbitrary
  target-like directory as disposable.

## Change rules

- Preserve backward compatibility unless a concrete enforcement gap requires
  an interface change. Keep collaboration semantics separate from validation
  and Claude execution.
- When behavior changes, update `SKILL.md`, the relevant references, MCP
  descriptions and evals together.
- Add a deterministic test for every enforceable invariant. Model self-review
  never replaces tests, hashes, lint, type checks or source checks.
- Implementation, root-cause debugging and simplification bind the internal
  Ponytail skill (`src/deepseek-worker-skills/ponytail/SKILL.md`) before the
  Worker skill (standing user preference); not for unrelated prose/research.
- Correction briefs carry criterion IDs, expected/actual facts and readable
  contracts; a protected Root gate path in a stacktrace is never an instruction
  to read it. Attribute Worker, brief, source, validator and environment
  failures separately.
- Record live Opus feedback only after Root reviews the result independently.
- Material Worker Orchestration behavior, product contracts and boundaries:
  follow [change discipline](docs/architecture/change-discipline.md).
- Keep `continue.md` current before handing the repository to another agent.

## Validation (Root only)

```bash
./scripts/bootstrap.sh   # first checkout or dependency change
./scripts/check.sh       # normal full gate
apps/session-command-center-preview/target/release/scalens activate --check
```

The full gate must finish green before claiming completion. Quote your own
fresh output (test and eval counts) instead of an older number.

The machine-wide rule is to build Rust on the Virginia VPS. It does not
apply to this gate:

- The tests exercise macOS-only surfaces: `sandbox-exec`, the Keychain,
  darwin vendor binaries of Claude Code and Codex, and `.app` paths.
- The release binary must be the Mac one.

`./scripts/check.sh` therefore stays local. It keeps the heat down with dev/test
`debug=0` and `incremental=false`. Do not copy this repository to the VPS
without the user's confirmation.

## Explicit bridge extension — 2026-09-07

The user authorized Fable support and long-response recovery. The compatibility adapter now offers detached local jobs with explicit exact model selection; this scoped bridge work does not authorize future H1 orchestration. Use the updated runtime skill for waiting and retrieval.
