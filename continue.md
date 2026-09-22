# Current: finish line F1–F6 and cleanup, 2026-09-23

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
- Documentation rename (Luna, chosen over GLM in an A/B) and top-level
  `scalens --help`: the last commit of this series.

Frozen on purpose, with the reason in SKILL.md: hash domains,
`orch-brief-v2`, `orch-adaptive-briefing`, the `orch-worker` skill ID, runner
versions and `.orch-cell*` markers (hashed or persisted), plus dated history,
ADR file names and research documents.

Next: F6 (three real tasks end to end).

Open Root decisions: unreachable historical beta admission code in
`worker::deepseek` (pricing windows, `--beta-config`) could be deleted;
migrate the cheap `simple_checked` Luna runner from `gpt-5.6-luna` to `gpt-6-luna` only after a live run through the Scalens Luna runner; the `/usage` regex still expects the text "Opus 5 only".

Worker data: experience store rows `w1-*` … `w4-*`,
`opus55-route-migration-20260922`, `f4-*`, `f5-*`, `c2-*`, `c3-*`,
`docs-rename-*`; summary in the ledger.

Earlier handoffs: [reliable cycle, 2026-09-22](docs/archive/2026-09-waves/continue-reliable-cycle-20260922.md)
and the [wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md).
