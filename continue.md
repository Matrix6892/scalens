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

In flight (retrieve these job IDs; never resubmit):

- C2 retire the expired beta Flash route: Opus 5.5/high job
  `44726b54-d323-4c51-beb7-14946b270b27`, brief
  `~/.codex/tmp/workers/c2-retire-beta-task.md`.
- C3 rename in code (drop the `orch` binary, MCP tool `delegate_to_opus` →
  `run_claude_task`, server name `scalens`, connectors, default state paths):
  Opus 5.5/xhigh job `d5c41546-27e5-409f-aef9-1b9659e14ad2`, brief
  `~/.codex/tmp/workers/c3-rebrand-code-task.md`. After integration Root
  updates the MCP client configs, moves `~/.codex/state/orch` and
  `~/.codex/state/delegate-to-opus` to their new names with symlinks at the
  old locations, and runs `git worktree repair`.
- C1 documentation cleanup by Root (uncommitted in the primary checkout):
  AGENTS.md shortened with Root-only steps marked and the future Worker
  Orchestration rules moved to
  [change discipline](docs/architecture/change-discipline.md); R0/R1/R2 table
  and ledger experiments in SKILL.md; Root identity Astra or Opus 5.5
  everywhere; Opus 5.5 `qualificationEvidence`; stale pointers fixed.

Next: F6 (three real tasks end to end).

Open Root decisions: migrate the cheap `simple_checked` Luna runner from
`gpt-5.6-luna` to `gpt-6-luna` only after a live run through the Scalens Luna
runner; the `/usage` regex still expects the text "Opus 5 only".

Worker data: experience store rows `w1-*` … `w4-*`,
`opus55-route-migration-20260922`, `f4-*`, `f5-*`; summary in the ledger.

Earlier handoffs: [reliable cycle, 2026-09-22](docs/archive/2026-09-waves/continue-reliable-cycle-20260922.md)
and the [wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md).
