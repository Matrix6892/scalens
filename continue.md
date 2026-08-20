# Current handoff — Orch

**Updated:** 2026-08-20
**Purpose:** current implemented truth, active scope and the single ordered
backlog. Product intent belongs in `README.md`; task-specific reading starts at
`LLM-INDEX.md`. The preceding chronological handoff is preserved in Git commit
`b6943dc`.

## Current implemented truth

- GPT-5.6 Sol (ChatGPT) is the sole orchestrator, planner, verifier, integrator
  and acceptance authority.
- Orch's canonical plugin is
  `plugins/deepseek-harness-orchestrator/`. Its versioned route manifest,
  standard-library Brief compiler, adaptive UnderstandingReceipt,
  per-actor AttemptReceipt and local confidence mechanism are implemented.
  One adjudicated attempt cannot mutate routing, prompts or policy.
- The current Worker substrate is exact DeepSeek Harness `dsh-v0.1.0-rc.7` at
  commit `99f6f02fecdb7dff40c3fbc9470f5907c29f74ca`. Pro/max orchestration,
  Flash/max foreground subworkers, headless native standard-equivalent and
  headless code PTC-equivalent routes have bounded evidence.
- `scripts/run-deepseek-harness-worker.sh` is a machine-qualified connector for
  secret-free staged cells. It pins Harness, nono, RTK, Node and profile
  identities, keeps provider credentials behind the proxy and refuses primary
  checkout writes.
- `apps/session-command-center-preview/` is an implemented local Rust Preview.
  It discovers project-scoped Codex and DeepSeek sessions, stores normalized
  records and reviewed Closure memory in SQLite/FTS5, and owns immutable
  SHA-256 transcript snapshots. Provider files remain read-only; only local
  registry archive/unarchive is enabled.
- Delegate Opus remains an implemented but unavailable legacy compatibility
  adapter. Claude/Opus live dispatch is disabled while exact subscription
  access is unavailable.
- Worker Orchestration beyond the named Preview remains planning-only. The
  executable plan describes conditional slices, not an active feature backlog.
- No overnight automation is enabled; the heartbeat remains paused.

## Active scope

- The next product action is real Product Owner UAT of the existing Preview,
  not more UI construction.
- `ponytail` and `orch-worker` remain required per actor until the comparable
  cohort reaches three attempts, but no later than 2026-09-20. At that boundary
  Sol records an explicit keep or remove decision; this handoff does not change
  the receipt schema.
- `job_seam.rs` and lifecycle preview contracts are frozen walking-skeleton
  seams. Do not expand them or connect a fake to production UI without the real
  H00 consumer.
- The DeepSeek connector remains a qualified appliance for this machine. Do
  not turn its absolute paths and pins into a configuration framework; the
  repository gate now detects manifest/connector pin drift.
- Local `artifacts/`, `graphify-out/`, build products and runtime telemetry are
  deliberately unversioned.

## Ordered backlog

1. **Product Owner UAT on 50–60 sessions.** Find one known Codex decision and
   one DeepSeek workstream, reveal both exact sources, write one reviewed
   Closure, restart, and find its decision without terminal navigation. Record
   observed friction before proposing code.
2. **Two comparable Pro → Flash holdouts.** Reuse the same Quality Contract and
   `validate-attempt`; measure complete cost including rework, waiting, Critic
   and Sol time. Do not promote routing from a single pilot.
3. **Closure recovery/export UX only if UAT reproduces the need.** The accepted
   result must expose diagnostic evidence and an explicit recovery path without
   provider-byte mutation or silent overwrite. Otherwise remove this item.
4. **H00 durable-job adapter — blocked.** Resume only after real Claude access
   and E3 transport evidence can prove disconnect/reconnect returns the same
   job and result without duplicate launch or billing.

## Validation snapshot

As of 2026-08-20 the authoritative repository gate is green:

- Orch learning self-check: 27 checks;
- Brief/Understanding/Attempt self-check: 27 checks;
- Session Command Center Preview: Rust fmt, 47 integration tests and clippy;
- Delegate Opus compatibility bridge: 27 TypeScript tests;
- dependency audit: zero findings (`hono 4.13.3`, `fast-uri 3.1.5`);
- both skill validators and all 42 unique XML evals;
- receipt writer regression, shell syntax, profile/pin checks and diff hygiene.

Run:

```bash
./scripts/check.sh
./scripts/activate-local.sh --check
```

The activation check must resolve both
`~/.codex/skills/orchestrate-deepseek-harness` and
`~/.codex/skills/delegate-to-opus` to their canonical repository sources.

## Parked, blocked and safety prohibitions

- Web `minimal`, `cordis/creation` and same-Worker continuation across an
  understanding gate remain unproven or unsupported. Admit them only for a
  concrete consumer with a new counter-probe.
- S01–S10, additional provider adapters, Execution Cells, Git Autopilot,
  deploy/publish effects and GEPA promotion remain conditional roadmap items.
  They are not authorized by this handoff.
- Unknown billing, model, quota, credential, sandbox, source attribution or
  difficult-effect state fails closed.
- Workers never receive real provider credentials, policy authority, shared
  Git/remote authority or write access to the primary checkout.
- No automatic merge, push, PR, deploy, publication, cleanup or destructive
  provider mutation.
- Raw transcripts remain immutable evidence and are never automatic fresh
  context. Accepted memory consists only of reviewed decisions, closures,
  unresolved obligations and selected artifacts.
- Never commit credentials, OAuth material, runtime ledgers, managed worktrees,
  `node_modules`, generated `dist`, Rust `target`, local evidence packs or
  Graphify output.
