# Current: finish line F1–F6, latest-by-default models, 2026-09-23

Root in this session: Claude Opus 5.5 in Claude Code, by the user's choice.
Active plan: [finish line](docs/architecture/scalens-finish-line-20260922.md).
The user accepted F1–F6, deferred cycle composition E, chose a controller-run
check recipe for F4 (the model still gets no Bash), and then asked to retire
Opus 5.0, remove documentation drift and contradictions, and finish the
`orch`/`delegate-to-opus` → Scalens rename. Local commits are approved;
nothing is pushed.

Done and committed (each with a green `./scripts/check.sh`):

- `c1038c7` D1 durable invocation evidence.
- `23aceee` Opus 5.5 is the default and routed Opus; `353ec66` exact
  `claude-opus-5` is retired (refused as `model_not_allowed`, history
  readable).
- `bcc8f62`, `2698323` wave documents archived, Opus identity in docs,
  [worker trust ledger](docs/worker-trust-ledger.md).
- `61e189a` F3 shared 429 pause and F3b sealed harness pin.
- `1c80448` F4 controller self-check (prepared executions only;
  `auto_once` correction is refused as not implemented) and `HeldLock`: every
  flock is released explicitly, which removed the recurring `job_busy` flake.
- `7d80290` F5 `independent_review` class: read-only reviewers
  (`gpt-6-luna`/high default; opencode-go `deepseek-v4.1-flash`/max or
  `glm-5.3-flash`/max on request), write grants refused on read-only routes;
  Opus routes bind Claude Code 2.1.280. Gate: 628 tests, 104 evals.
- `b6165cb` C1 documentation contradictions and drift: AGENTS.md shortened
  with Root-only steps marked and the future Worker Orchestration rules moved
  to [change discipline](docs/architecture/change-discipline.md); R0/R1/R2
  table and ledger experiments in SKILL.md; Root is Astra or Opus 5.5; Opus
  5.5 `qualificationEvidence`; the duplicate-eval gate check now works.
- `ea4afa5` C3 rename in code: the `orch` binary is gone, MCP server
  `scalens` with tool `run_claude_task` (was `delegate_to_opus`), manifest
  connectors `scalens …`, default state `~/.codex/state/scalens` and
  `~/.codex/state/scalens-bridge`; old state paths are symlinks. Client
  configs (`~/.codex/config.toml`, backup `config.toml.bak-20260923-scalens-rename`,
  and Claude Code `claude mcp`) now name the server `scalens`. Restart
  ChatGPT.app so its MCP process uses the new binary.
- `56f6c4c` C2 the expired exact beta Flash route is retired;
  `simple_checked` is Luna only; `worker deepseek` has no default route and
  no `--code`.
- `3e375eb` documentation rename (Luna, chosen over GLM in an A/B) and
  top-level `scalens --help`.
- F6, three real tasks end to end:
  - `160bd7e` T3 (Opus 5.5/high): Codex auto-updated to 0.156.1 and the old
    pin hashed the version-invariant JS launcher. Harness `codex-cli-0.156.1`
    now pins the native vendor executable digest, the runner checks it before
    any spawn, `scalens doctor` has `codex_luna_pin`, and Luna routes carry
    their model (`codex-luna-6-max`, gpt-6-luna/max, is declared_unproven).
  - `ca5cc81` T1 (Opus 5.5/xhigh, full prepared R2 loop): every weekly model
    window from `/usage` and the endpoint reaches the reserve guard (the Fable
    window used to be dropped); a malformed weekly line fails closed. Checked
    live against the real `/usage`.
  - `bf13e31` T2 (DeepSeek Flash/max, ledger experiment): Luna cells refuse
    the bridge state, the validator refuses `cheapSecondaryRoute`, and the dead
    `worker deepseek --beta-config` option is gone.
  - Gate after F6: 657 tests, 109 evals.
- `3912a2b` T4 latest by default (user request 2026-09-23; Opus 5.5/xhigh):
  model versions live only in `modelFamilies` in the manifest. Code, tests
  and current prose name a family; the bridge launches the Claude Code alias
  (`opus` by default) and records the observed exact ID with `model_drift`;
  Luna resolves from the pinned Codex bundled catalog, OpenCode from
  `opencode models`; exact-ID and prepared calls stay strict.
  `scalens models status|sync [--apply]`, doctor `models`. Live: `opus`
  resolved to `claude-opus-5-5`, no drift. Gate: 681 tests, 111 evals.

Frozen on purpose, with the reason in SKILL.md: hash domains,
`orch-brief-v2`, `orch-adaptive-briefing`, the `orch-worker` skill ID, runner
versions and `.orch-cell*` markers (hashed or persisted), plus dated history,
ADR file names and research documents.

Blocked on the user:
- Live Luna runs through `scalens worker luna` fail closed with
  `rollout usage credits are enabled, nonzero, or unknown`: the ChatGPT
  account holds usage credits (`has_credits: true`, balance 193.26, unchanged
  across runs, so nothing was spent) since at least 2026-09-18. Turning
  credits off (or an explicit policy decision) unblocks the qualification of
  `codex-luna-6-max` and the `pendingHarnessObservation` of the 0.156.1 Luna
  routes. The guard stays as it is.

Known defects for the next front:
- The controller self-check sets `HOME` to a long per-step scratch path, so
  bridge tests that create provider scratch under `HOME` (44-byte native temp
  budget) fail inside the recipe. Not a product regression; recipes for this
  repository should avoid `--test opus_claude` until fixed.
- `opus_status` shows no per-family weekly windows (the snapshot has no field
  for them; the guard already counts them).
- `codex-luna-6-review-high` still pins Codex 0.148.0, which the runner now
  refuses; re-pin it with one observation.
- OpenCode auto-updated to 2.0.15, which no `opencode-cli` Harness pins, so
  `scalens models status` cannot resolve the Flash/Muse families and the
  Flash reviewer routes are unresolvable until re-pinned (same lesson as
  Codex: pin the real binary digest, one live observation).
- With latest by default, `codex-luna-max` (qualified on gpt-5.6-luna) and
  `codex-luna-6-max` both dispatch the latest Luna (gpt-6-luna). Root
  decision: qualification is per family; the first live run after the
  credits question is resolved is its evidence, and `codex-luna-6-max` can
  then be folded into `codex-luna-max`.
- Current prose outside the T4 scope still names versions: `README.md`,
  `LLM-INDEX.md`, `src/deepseek-worker-skills/orch-worker/SKILL.md`,
  `docs/architecture|product|research`. A cheap docs task.

Worker data: experience store rows `w1-*` … `w4-*`,
`opus55-route-migration-20260922`, `f4-*`, `f5-*`, `c2-*`, `c3-*`,
`docs-rename-*`, `f6-t1-*`, `f6-t2-*`, `f6-t3-*`, `t4-*`; summary in the ledger.

Earlier handoffs: [reliable cycle, 2026-09-22](docs/archive/2026-09-waves/continue-reliable-cycle-20260922.md)
and the [wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md).
