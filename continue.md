# Current handoff — Orch

**Updated:** 2026-08-23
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
- Work Packets now have a backward-compatible optional `boundary_contracts`
  view for real component edges: stable contract identity, packet relation,
  exact evidence handle and frozen oracle. The compiler binds it into context,
  and an aligned UnderstandingReceipt must cover every supplied boundary.
  Internal changes add nothing; unknown or contradictory boundaries stop
  instead of becoming model-specific folklore.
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
- OpenRouter `stealth/ox-alpha` and OpenCode Go `ox-alpha-free` were admitted
  only inside frozen isolated coordinator/Worker/Critic branches with
  deterministic gates and Sol acceptance. No confirmed `429` or quota failure
  occurred, so no quota automation was installed. Both routes also produced a
  repeatable failure mode: after correct long analysis they could finish or
  loop without the promised write/tool call. Empty delivery is recorded as a
  failed attempt and rerouted; Ox receives no permanent routing, policy,
  primary/remote or final-acceptance authority.
- Two comparable OpenRouter Ox Change Artifact attempts ended at exactly
  32,000 output tokens with `finish=length`, one at max and one at high. This is
  an observed route boundary, not a proven provider cap or quota. The current
  runner can now preserve an opt-in typed `incomplete_output` failure receipt while
  still rejecting the partial output and granting no retry permission. The
  Orch route policy pre-slices terminal artifacts by independently verifiable
  semantic units and permits at most one fresh strict-subset reslice.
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
- All eight Ox8 bundles and the bounded P00 foundation are accepted and merged
  in the current canonical checkout: B1 synchronized canonical documentation,
  B2 added the bounded
  repeatable Rust `orch p00` command, B3 added Understanding/skill preflight,
  B4 the novice journey story test, B5 durable OpenCode receipt conformance,
  B6 Rust review/adjudication/Closure contracts, B7 trusted local Git-stage
  provenance and B8 the guarded offline Critic corpus. B4 is not new UI or
  human UAT; B5 is not reconnectable H00; B8 forces
  `routing_action=no_change` and `gepa=shadow_only`.
- A fresh real P00 repeat completed end to end through the bounded command and
  external execution boundary. Run
  `5c0e5854-9dd0-459e-9343-5ed1359e8c5e` produced local branch
  `codex/p00-provider-neutral-recovery-v7`, verified commit
  `f1b0b8f183ca3f82b01bb61da303056495b60354` and Closure without primary or
  remote effects. P00 still satisfies none of H00/S00–S10 and does not reduce
  or authorize broad H1.
- No overnight automation is enabled; the heartbeat remains paused.

## Active scope

- Ox8 and the bounded P00 foundation are merged and active through the canonical
  Orch skill link. No push, PR, remote merge or deploy occurred. The clean P00
  repeat is complete. Earlier direct-write v3 was rejected for unauthorized
  external writes; write-less v4 and split v5/v6 supplied the incomplete-output
  and malformed-artifact evidence that the accepted v7 route avoided.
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

1. **Product Owner UAT on 50–60 sessions.** Find one known Codex decision and
   one DeepSeek workstream, reveal both exact sources, write one reviewed
   Closure, restart, and find its decision without terminal navigation. Record
   observed friction before proposing code.
2. **Finish E3 with a real Codex Desktop disconnect/reconnect observation.**
   The credential-free MCP fixture now proves durable record, one spawn,
   server-observed disconnect, out-of-client completion and fresh-process get.
   It does not prove the real Desktop transport, so E3 and H00 remain blocked.
3. **H1 Rust journal/runtime, then full Git Autopilot and deploy.** Delivery
   follows truthful reconnectable runtime state, but must not be deferred past
   the point where accepted work leaves the user with Git mechanics. When the
   Rust scheduler actually owns dispatch, move incomplete-output enforcement
   there with strict-subset, finite-budget and no-replay tests; do not expand
   the current external P00 command into a second scheduler.
4. **GEPA and measured scaling last.** Promote only after comparable real
   evidence exists; B8 remains offline `no_change`/`shadow_only` until then.

## Validation snapshot

As of 2026-08-23 the authoritative repository gate covers:

- Orch learning and guarded Critic-boundary corpus self-checks;
- Brief/Understanding/Attempt and durable OpenCode receipt conformance;
- native Luna runner identity, prompt-binding, schema and no-write self-check;
- P00 checkpoint, trusted Git-stage and Rust Preview/P00 fmt/test/clippy gates;
- Delegate Opus TypeScript tests and dependency audit;
- both skill validators and unique XML evals;
- receipt writer regression, shell syntax, profile/pin checks and diff hygiene.

Run:

```bash
./scripts/check.sh
```

`./scripts/activate-local.sh --check` passes because the canonical skill link
already resolves into this checkout. `--apply` is unnecessary while that link
exists.

## Parked, blocked and safety prohibitions

- Web `minimal`, `cordis/creation` and same-Worker continuation across an
  understanding gate remain unproven or unsupported. Admit them only for a
  concrete consumer with a new counter-probe.
- `unlazy` is not installed. Orch adopted only its useful external-evidence
  invariant inside the existing Understanding/Attempt/GateBundle chain; do not
  add Worker-owned `GATES.md`, shell `CHECK`, a Claude-only Stop hook or a
  second acceptance ledger.
- H00/S00–S10, additional provider adapters, Execution Cells, full Git
  Autopilot, deploy/publish effects and GEPA promotion remain conditional
  roadmap items. Bounded P00 proof authority does not authorize them.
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
