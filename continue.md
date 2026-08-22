# Current handoff — Orch

**Updated:** 2026-08-22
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
- OpenRouter `stealth/ox-alpha` and OpenCode Go `ox-alpha-free` were admitted
  only inside frozen isolated coordinator/Worker/Critic branches with
  deterministic gates and Sol acceptance. No confirmed `429` or quota failure
  occurred, so no quota automation was installed. Both routes also produced a
  repeatable failure mode: after correct long analysis they could finish or
  loop without the promised write/tool call. Empty delivery is recorded as a
  failed attempt and rerouted; Ox receives no permanent routing, policy,
  primary/remote or final-acceptance authority.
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
- Six functional Ox8 bundles are accepted and merged in the isolated
  integration branch at `340d95c`: B3 Understanding/skill preflight, B4 novice
  journey story test, B5 durable OpenCode receipt conformance, B6 Rust
  structural review/Closure candidate, B7 trusted local Git-stage provenance
  and B8 guarded offline Critic corpus. B4 is not new UI or human UAT; B5 is not
  reconnectable H00; B8 forces `routing_action=no_change` and
  `gepa=shadow_only`.
- One real P00 has completed as a managed engineering operation. Bounded P00
  proof authority was exercised, but P00 satisfies none of H00/S00–S10 and
  does not reduce or authorize broad H1.
- No overnight automation is enabled; the heartbeat remains paused.

## Active scope

- Ox8 is active only in isolated local worktrees. B2 is implementing the thin
  repeatable Rust P00 command surface; B1 is synchronizing documentation and
  the full gate. Neither branch is activated, the primary checkout is
  unchanged, and no push/PR/remote merge/deploy is authorized.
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

1. **Accept and merge B2, then finish B1/full local gate.** Keep the Rust P00
   surface thin around fixed Node/Python adapters; no H1 or remote effects.
2. **Repeat one real task through the resulting P00 surface.** Prove that the
   productized path reproduces the managed proof without primary-checkout or
   remote changes.
3. **Product Owner UAT on 50–60 sessions.** Find one known Codex decision and
   one DeepSeek workstream, reveal both exact sources, write one reviewed
   Closure, restart, and find its decision without terminal navigation. Record
   observed friction before proposing code.
4. **H00 durable-job adapter.** Resume only after E3 transport
   evidence can prove disconnect/reconnect returns the same job and result
   without duplicate launch or billing. Current synchronous access is not E3.
5. **H1 Rust journal/runtime, then full Git Autopilot and deploy.** Delivery
   follows truthful reconnectable runtime state, but must not be deferred past
   the point where accepted work leaves the user with Git mechanics.
6. **GEPA and measured scaling last.** Promote only after comparable real
   evidence exists; B8 remains offline `no_change`/`shadow_only` until then.

## Validation snapshot

As of 2026-08-22 the authoritative repository gate covers:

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

`./scripts/activate-local.sh --check` is not a B1 completion gate: from this
deliberately inactive integration worktree it is expected to reject until a
separately accepted canonical integration/activation step. Never run `--apply`
from the isolated branch.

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
