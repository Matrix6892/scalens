# Current handoff — Orch

**Updated:** 2026-08-21
**Purpose:** current implemented truth, active scope and the single ordered
backlog. Product intent belongs in `README.md`; task-specific reading starts at
`LLM-INDEX.md`. The preceding chronological handoff is preserved in Git commit
`b6943dc`.

## Current implemented truth

- GPT-5.6 Sol (ChatGPT) is the sole root orchestrator, final planner, verifier,
  integrator, policy promoter and acceptance authority. Bounded delegated
  actors may coordinate children only inside a frozen parent packet.
- Orch's canonical plugin is
  `plugins/deepseek-harness-orchestrator/`. Its versioned route manifest,
  standard-library `orch-brief-v2` compiler, adaptive UnderstandingReceipt,
  per-actor AttemptReceipt and local confidence mechanism are implemented.
  Required understanding now covers observable effect/use, every deliverable
  and every frozen acceptance oracle before execution. Completion without a
  fresh external GateBundle remains `unverified`.
- The current Worker substrate is exact DeepSeek Harness `dsh-v0.1.0-rc.7` at
  commit `99f6f02fecdb7dff40c3fbc9470f5907c29f74ca`. Pro/max orchestration,
  Flash/max foreground subworkers, headless native standard-equivalent and
  headless code PTC-equivalent routes have bounded evidence.
- `scripts/run-deepseek-harness-worker.sh` is a machine-qualified connector for
  secret-free staged cells. It pins Harness, nono, RTK, Node and profile
  identities, keeps provider credentials behind the proxy and refuses primary
  checkout writes.
- `scripts/run-codex-luna-worker.py` is the only admitted Luna route: exact
  Codex CLI `0.148.0`, `gpt-5.6-luna`, ChatGPT auth, read-only sandbox,
  approvals `never`, frozen input digests, durable rollout attestation and a
  no-write proof. Luna is a Sol-dispatched shadow Critic only; it has no
  orchestration, integration or acceptance authority. The direct DeepSeek
  Harness Codex provider remains rejected before spend.
- OpenRouter `stealth/ox-alpha` has bounded OpenCode evidence at explicit
  `max`: seven of eight frozen Critic findings, coherent long-form P00/H1
  planning, five sequential zero-cost calls and no observed `429`. Exact
  Ox-specific minute/hour/day quotas remain unpublished. The anonymous preview
  retains prompts/completions, and one continued OpenCode call failed to exit
  after the provider response was durably complete. Ox is therefore admitted
  only as a secret-free, no-tool, read-only planning challenger with finite
  timeout and Sol review; it has no Critic, write, coordinator or acceptance
  authority.
- Two fixture-only Pro → Flash holdouts found all four seeded defects each,
  after one Understanding rebrief per holdout. The original Luna shadows were
  void; a runner-v2 counter-probe fixed frozen-packet delivery but missed one
  seeded defect and added one false finding. All routing remains `no_change`.
- `apps/session-command-center-preview/` is an implemented local Rust Preview.
  It discovers project-scoped Codex and DeepSeek sessions, stores normalized
  records and reviewed Closure memory in SQLite/FTS5, and owns immutable
  SHA-256 transcript snapshots. Provider files remain read-only; only local
  registry archive/unarchive is enabled.
- Delegate Opus remains an optional legacy compatibility adapter. Its exact
  `claude-opus-5`/Claude.ai Max preflight and bounded challenge path currently
  work; H00 durable disconnect/reconnect transport remains unproven.
- Worker Orchestration Product Alignment v4 is accepted through IA-0001–0003.
  IA-0003 adds P00 Proof Slice and economically adaptive N-level delegation;
  ADR-0040 composes progressive relay from existing Packet/Capsule/Request/
  Attempt/Evidence contracts instead of a new ContextRelay subsystem.
- Worker Orchestration beyond the named Preview remains planning-only. P00 is
  the next proof contract but has no implementation authority yet; it does not
  satisfy H00/S00–S10 or reduce the broad H1.
- No overnight automation is enabled; the heartbeat remains paused.

## Active scope

- Bundle A changed accepted planning/documentation only. The next separately
  authorized build bundle is P00: one real task from safe source snapshot
  through both reverse briefs, current Orch execution, deterministic checks,
  independent cheap Critic, bounded repair and Sol acceptance to a checked
  local `codex/...` commit plus Closure. No push/PR/merge/deploy or primary-
  checkout mutation is included.
- Product Owner UAT of the existing Preview remains the next evidence action
  that does not require P00 runtime construction; do not build more Preview UI
  before observed friction.
- `ponytail` and `orch-worker` remain required per actor until a real comparable
  cohort reaches three attempts, but no later than 2026-09-20. Fixture-only
  attempts do not retire the ritual. At the boundary Sol records an explicit
  keep or remove decision.
- `job_seam.rs` and lifecycle preview contracts are frozen walking-skeleton
  seams. Do not expand them or connect a fake to production UI without the real
  H00 consumer.
- The DeepSeek connector remains a qualified appliance for this machine. Do
  not turn its absolute paths and pins into a configuration framework; the
  repository gate now detects manifest/connector pin drift.
- Local `artifacts/`, `graphify-out/`, build products and runtime telemetry are
  deliberately unversioned.

## Ordered backlog

1. **P00 implementation — awaiting separate explicit permission.** Reuse the
   proven legacy dirty-source snapshot semantics behind one thin neutral Orch
   seam; do not import Opus authority or create another workspace framework.
   A single observation cannot promote route, delegation depth, lesson or the
   `ponytail`/`orch-worker` ritual.
2. **Product Owner UAT on 50–60 sessions.** Find one known Codex decision and
   one DeepSeek workstream, reveal both exact sources, write one reviewed
   Closure, restart, and find its decision without terminal navigation. Record
   observed friction before proposing code.
3. **Real UAT-derived Pro → Flash holdouts plus Luna-v2 shadows.** Reuse one
   frozen Quality Contract and `validate-attempt`; measure complete cost,
   rework and accepted/rejected Critic findings. Fixture evidence cannot
   promote routing, and a void shadow is not a model failure.
4. **Closure recovery/export UX only if UAT reproduces the need.** The accepted
   result must expose diagnostic evidence and an explicit recovery path without
   provider-byte mutation or silent overwrite. Otherwise remove this item.
5. **H00 durable-job adapter — blocked.** Resume only after E3 transport
   evidence can prove disconnect/reconnect returns the same job and result
   without duplicate launch or billing. Current synchronous access is not E3.

## Validation snapshot

As of 2026-08-21 the authoritative repository gate covers:

- Orch learning self-check: 32 checks;
- Brief/Understanding/Attempt self-check: 28 checks;
- native Luna runner identity, prompt-binding, schema and no-write self-check;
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
- `unlazy` is not installed. Orch adopted only its useful external-evidence
  invariant inside the existing Understanding/Attempt/GateBundle chain; do not
  add Worker-owned `GATES.md`, shell `CHECK`, a Claude-only Stop hook or a
  second acceptance ledger.
- P00, S01–S10, additional provider adapters, Execution Cells, Git Autopilot,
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
