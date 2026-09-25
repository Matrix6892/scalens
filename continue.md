# Current: finish line F1–F6, latest by default, observed harnesses, `scalens cycle`, 2026-09-25

Root in this session: Claude Opus 5.5 in Claude Code, by the user's choice.
Active plan: [finish line](docs/architecture/scalens-finish-line-20260922.md).
Commits up to `59f00b9` are on the private remote `origin`
(`github.com/Matrix6892/scalens`); `d6f362e` and later are local and wait for
the user's push.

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

- `2d31c7c` credits (user decision 2026-09-23): the ChatGPT invite credits
  may be spent; the Luna rollout records the balance at start and end and
  still fails closed on an unknown or unlimited state. `codex-luna-max` is
  proven on gpt-6-luna; `codex-luna-6-max` is superseded.
- `63fd998` B learning without Root context: `scalens learning capture`
  writes an experience row from a bridge job record, `brief lint` turns
  lessons into zero-context checks, `learning card` is a routing card of at
  most 1500 bytes, `learning ledger --format md` renders the ledger.
- `73925ce` D bridge fixes: native Write into the per-call scratch is
  granted, the self-check `HOME` is short (under `/tmp`), `opus_status`
  shows the weekly model windows.
- `5515b52` the Claude stream bound is 32 MB (was 8 MB; job A was killed by it).
- `f2c9ad2` A observed harnesses: routes bind `claude-code`, `codex-cli`,
  `opencode-cli` families, never a release. Each dispatch reads the release
  and digest, checks the required options in `--help`, records
  `harness_observed`; `scalens harness status`, doctor `harnesses`. A prepared
  delegation refuses `harness_changed_since_prepare`.
- E `scalens cycle start|status|accept|reject|resume|finish`: one prepared
  Opus delegation as a persisted state machine under
  `<bridge state>/cycles/<id>/`, composing route select, `learning prepare`,
  `brief lint`, the durable jobs, `accept-understanding` and `learning
  capture`. `cycle accept` is Root's judgment; there is no auto-accept.
- C documentation sweep (Luna ledger experiment): current prose names model
  families; dated history and qualification evidence keep exact IDs.
- t3code orchestration v2 re-check (2026-09-24, user request): `scalens cycle
  wait` / `scalens opus job-wait` (Opus worker, R1) and read-only `scalens opus
  open-jobs` (ledger experiment: GPT-6 Sol/xhigh via codex exec). Hidden Root
  oracles 4/4, mutants caught. Gate: 757 tests, 120 evals (+1 eval after).
  Remaining t3code candidates are listed in
  [architecture evidence](docs/architecture-evidence.md#повторная-проверка-2026-09-24).
  Local builds run under `taskpolicy -b nice -n 19` (user asked for less heat).
- t3code transfer, second wave (2026-09-24, user request "дожмём"):
  `scalens cycle continue` continues an interrupted or timed-out execution
  once, only on Root's command, in the same session and worktree (Opus/xhigh,
  first real `scalens cycle` run: understanding 7 min, execution 21 min);
  provider failure text is redacted before it is persisted (Sol/xhigh plus
  one correction turn); `details.retry_after` is an RFC3339 UTC time rounded
  up (quota reserve, provider pause, 429) and gates `resume`/`continue`
  (Sol/xhigh, Root fixed truncation); recorded Claude Code 2.1.281 and Codex
  0.156.1 transcripts replay through the real parsers and `harness status`
  names releases without one (Sol/xhigh). Hidden Root oracles 9/9, 5
  mutants caught. Gate: 794 tests, 124 evals.
- 2026-09-24/25 (Sol/xhigh or high via `codex exec` for most code, Root
  hidden oracles and mutants for each):
  - `d6f362e` `cycle redispatch|reroute` after a preflight refusal (no model
    call, the one continuation is not spent), manifest `effortTiers`, six
    Workers (≤3 writers, ≤2 Opus), reviewer from another family and vendor.
  - `d7bca87` `scalens quota status` (all subscription windows; `doctor`
    reads only Codex files), `scalens cost root|codex`, reliability pack.
  - `aea783b` storage: per-worktree leases and the open-job worktree set, so
    a finished packet's cache is collected while unrelated work runs.
  - `a716f35` `opus/process.rs` runner, AGENTS.md 261 → 81 lines.
  - MiMo reviewer route (user request): `opencode-go-mimo-review-high`
    (`declared_unproven`, only on explicit request), OpenRouter fallback
    `openrouter-mimo-review-high` declared and disabled (0 of 4 live runs
    finished). The runner reads `opencode debug config` before spawn and
    refuses an undefined variant or an OpenRouter model without a model-level
    `data_collection: "deny"`; Scalens never writes OpenCode config (the
    variants live in the user's global config, backup
    `opencode.json.bak-20260925-mimo-variants-deny`). Runner fixes found by
    the live run: streaming hash of the 1.7 GB OpenCode DB and the OpenCode
    2.0 `session_message` store. Live `scalens worker opencode` on MiMo
    `#high`: `recovered`.

Frozen on purpose, with the reason in SKILL.md: hash domains,
`orch-brief-v2`, `orch-adaptive-briefing`, the `orch-worker` skill ID, runner
versions and `.orch-cell*` markers (hashed or persisted), plus dated history,
ADR file names and research documents.

Open Root decisions:
- `cycle::wait` / `jobs::wait` loop forever on a zero interval with a nonzero
  timeout; only the CLI bounds (1..=300) prevent it.
- A adds `codex exec --disable` for host features, so the Codex argv differs
  from the qualified Luna runs; one live Luna re-qualification is advisable.
- `scalens harness status` exits 0 even on red; `INSTALLED_CODEX_BIN` is still
  a hardcoded path.
- The brief lint rules carry no evidence IDs yet, so `scalens brief
  lint-rules` exits 1; the routing card's `covers_cards` is empty.
- `scalens cycle` still has no test with a dead job owner; `interrupted` is
  now continuable once with `cycle continue`.
- Bridge admission is blocked by about 29 MB over the cache budget: the
  primary `target` holds 5.5 GB (a `cargo clean` needs a Root/user
  decision) and worktree `254c09da` keeps a 2 GB `unknown_marker` target.
- GLM Flash `#max` fails with provider 400 "reasoning_effort is not allowed".
- Bridge processes started before `aea783b` still use the old lease model;
  restart them before relying on scoped cache collection.

Backlog (user decision 2026-09-24): the effort tiers in the manifest
(`effortTiers`: strong medium/high/xhigh, max only on request; cheap
high/xhigh/max, default max) are a temporary hand-set policy. Replace them with
benchmark-driven selection: download published benchmark results, match a task
to similar benchmark examples and choose the reasoning level by the ratio of
task-quality percentage to price, fed by `learning` rows that record the
requested and observed effort per accepted result.

Backlog idea (user, 2026-09-24): use Linear as the shared work queue for Root
and Workers: issues as frozen packets, status as the cycle state, comments as
understanding receipts and review findings, so a Root session, a Worker and
the user see one queue across projects. Evaluate against the local cycle and
job records first: Linear would mirror them, never replace the durable local
state, and no packet with private data leaves the machine without a decision.

- A manifest with `effortTier`/`effortTiers` is refused by binaries built
  before P3 (`unknown field effortTier`): rebuild the release binary together
  with the manifest change, and keep new manifest fields optional for old
  readers where possible.

Review panel (user request 2026-09-24): Sol xhigh as the main independent
reviewer plus cheap reviewers (Luna max, DS Flash max, GLM Flash max). The
order is set by data, not by hand: during exploration every reviewer sees the
same result in parallel; Root's verification plus hidden oracles and mutants
is ground truth; per reviewer record confirmed, false and missed findings,
minutes and cost. After enough comparable reviews, the cascade that keeps
recall at the lowest cost and Root time becomes the default; a new model or
version (seen by `models status`) re-enters exploration automatically.

Known bridge behavior: any single permission denial fails the whole job even
when the diff is complete (kept fail-closed; the worktree retains the work).
Briefs say "do not probe paths outside the worktree and `$TMPDIR`".

Worker data: experience store rows `w1-*` … `w4-*`,
`opus55-route-migration-20260922`, `f4-*`, `f5-*`, `c2-*`, `c3-*`,
`docs-rename-*`, `f6-t1-*`, `f6-t2-*`, `f6-t3-*`, `t4-*` and
`capture-bridge-job-*` (B, D, A, E); summary in the
[ledger](docs/worker-trust-ledger.md).

Earlier handoffs: [reliable cycle, 2026-09-22](docs/archive/2026-09-waves/continue-reliable-cycle-20260922.md)
and the [wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md).
