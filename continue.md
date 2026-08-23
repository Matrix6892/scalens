# Current handoff — Orch

**Updated:** 2026-08-24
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
- Delegation learning has one atomic provider-neutral cycle. The canonical
  skill protocol (not a Rust scheduler hook) calls `delegation_cycle.py
  prepare`, which selects at most three already Sol-enabled scoped Candidate
  Lesson trials and binds the full selector receipt, resolved packet, compiled
  Brief, exact route/manifest, actual staged `SKILL.md` bytes and accepted
  UnderstandingReceipt for execution. `settle` validates the matching
  AttemptReceipt plus Sol event and idempotently records accepted, rejected and
  zero-delivery attempts in `delegation_ledger.py`. One prepared delegation
  cannot settle two different attempts; every rework/fallback gets a fresh
  selector, prepare and session. Recording never activates or mutates routing,
  policy or prompts. Activation requires two distinct logical packet and
  final-receipt identities, expiry/holdout/rollback and an explicit Sol
  decision. Crash, corruption, digest drift, malformed compiled plans,
  route-unbound requests, control characters, symlinks, chronology violations
  and cross-project selection fail closed. Current authority remains
  single-user host/skill authority, not H1 `AccessContext`/Sol lease.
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
  secret-free staged cells. It pins Harness, nono, RTK, Node, profile and patch
  identities, keeps provider credentials behind the proxy and refuses primary
  checkout writes. In addition to DeepSeek, exact flat DSH routes now exist for
  OpenRouter `stealth/ox-alpha@max` and OpenCode Go
  `ox-alpha-free@max`; their overlays disable DeepSeek, subdelegation,
  workflow and web surfaces. Per-dispatch credential/write/hardlink probe paths
  are process-unique; a deterministic concurrent check covers two runners that
  share one control directory without cross-cleaning each other's evidence.
- `scripts/run-codex-luna-worker.py` is the only admitted Luna route: exact
  Codex CLI `0.148.0`, `gpt-5.6-luna`, ChatGPT auth, read-only sandbox,
  approvals `never`, frozen input digests, durable rollout attestation and a
  no-write proof. Luna is a Sol-dispatched shadow Critic only; it has no
  orchestration, integration or acceptance authority. The direct DeepSeek
  Harness Codex provider remains rejected before spend.
- The exact Ox Alpha/max matrix now has four manifest routes qualified by
  saved live canary receipts: OpenCode CLI `1.18.21` or DSH RC7 crossed with OpenRouter
  `stealth/ox-alpha` or OpenCode Go `ox-alpha-free`. The two models remain
  distinct exact identities. DSH canaries are sessions
  `d46a0b32-d27b-488d-beec-adb0a1007b98` and
  `955948ec-e7bd-4350-bbb0-9d0f5cbbc15b`; both proved max reasoning,
  sequential `ponytail` then `orch-worker`, text delivery and managed phantom
  credentials in nono audits `38999aea635a5c8e` and `361530c909bdd0a0`.
  OpenCode CLI canaries are text/tool session pairs
  `ses_fcfb61251ffeZaYNH90MfmAjHf` / `ses_fcfb5d5d0ffeWYbx1GSGONKeKS`
  for OpenRouter and `ses_fcfb31a2dffehvFmAJU0AuL9m2` /
  `ses_fcfb2db5bffeHVGJSMWj9ryN7Q` for OpenCode Go. SQLite proves the exact
  provider/model/max identity, final text and sequential skill calls. These
  routes require isolated cells and do not claim DSH credential-proxy
  containment. The normal aggregate repository gate validates the saved pins,
  profiles and fallback logic; it does not repeat those live provider calls.
- `route_fallback.py` is a state-free smart fallback decision seam. It accepts
  only already-settled AttemptReceipt/ledger digests, moves one manifest axis
  per fresh attempt (provider before Harness), honors the packet's finite
  budget and opens a route circuit after two comparable zero deliveries.
  Re-entry requires fresh text and tool-call canaries. Missing skill, invalid
  machine output and validator rejection rebrief the same route;
  `incomplete_output`, nonempty output and unknown/present effects never switch
  providers. Every fallback requires a fresh selector call, Brief and session;
  it owns no launcher, scheduler, lesson activation or second ledger.
- The first DSH→OpenRouter qualification probe returned a pre-effect 401. Its
  durable DSH session `2d00fc1b-03ed-450a-8ef5-c0f48e9ce031` and nono audit
  `d38fe96ff7b5b275` showed `managed_credential_active=false`: the endpoint
  rule used a relative path while the request carried `/api/v1/...`. The
  repair pins full paths for both provider profiles and the profile validator
  now guards them. No model actor ran, so this is preserved connector-probe
  evidence rather than a fabricated delegated AttemptReceipt.
- Earlier OpenRouter and OpenCode Go attempts produced a repeatable failure
  mode: after correct long analysis they could finish or loop without the
  promised write/tool call. Empty delivery is recorded as a failed attempt;
  Ox receives no permanent routing, policy, primary/remote or final-acceptance
  authority. No confirmed `429` or quota failure occurred, so no quota
  automation was installed.
- Four scoped Ox Candidate Lesson trials are selection-eligible in local
  runtime state through 2026-09-23:
  sequential required-skill delivery, alternate routing after empty read-only
  execution, a raw-JSON first/last-byte contract, and a no-command-punctuation
  observation grammar. The latter was activated from independent W03 and W09
  records `deb09be79509f232d0ba48164798c5476757035fe3e6b4ad01e30d7aa8ec9762`
  and `3235fd1f38ec5f943756c3741959603e9152a59f364eb606a068370004f9233f`.
  Here registry `active` means only eligible for a bounded trial, never
  Validated Lesson, Active Policy, routing promotion or GEPA. Two earlier JSON
  lessons are inactive; provider/model identity stays only in exact runtime
  scope and no learning-policy source branch names Ox.
- The completed bounded W01-W10 Ox Alpha/max evidence wave is durable under
  `/Users/mshkurat/.codex/state/orch/waves/next-wave-uat-e3-learning-20260823/`.
  Every unsuccessful agent attempt was recorded: empty deliveries, a missing
  required skill, fenced JSON, forbidden observation punctuation and an
  aligned receipt with nonempty conflicts. W06 supplied the only accepted
  first-pass execution handoff. W08 showed accepted machine repair after one
  rebrief but its fenced execution was rejected. W10 applied three selected
  lessons and delivered a valid synthesis; an independent Critic found eight
  narrowing points and Sol accepted them in
  `evidence/W10-sol-adjudication.json`. The ledger had 48 records at that
  adjudication. W10 is one downstream observation of valid delivery under
  three selected lessons; it does not attribute improvement, prove reliable
  end-to-end execution or authorize routing promotion.
- The later UAT/E3 preparation wave is durable under
  `/Users/mshkurat/.codex/state/orch/waves/uat-e3-preparation-20260823/`.
  Exactly ten logical OpenRouter Ox Alpha/max actors received separate fresh
  understanding and reduced-context rework sessions. All twenty sessions
  ended `finish=stop` with zero tokens, text and skill calls. Every attempt was
  settled as rejected in the delegation ledger; execution was fail-closed
  blocked, no lesson was activated and no provider was substituted. This is a
  current route-delivery failure, not a permanent model-quality verdict. Sol
  independently authored the prepared UAT checklist and E3 protocol.
- The finishing `finish-discussed-backlog-20260824` wave is durable under
  `/Users/mshkurat/.codex/state/orch/waves/finish-discussed-backlog-20260824/`.
  It used exactly ten flat logical Ox Alpha/max actors, separate understanding
  and execution sessions, selector-bound Briefs and durable AttemptReceipts.
  W03 stopped correctly after both its defective Sol-authored packet and one
  bounded rework were rejected; W04, W08 and W10 recovered after one
  understanding rework. Fresh W09 produced eight adversarial findings, which
  Sol adjudicated individually before W10. W10's first understanding was
  rejected for a false capsule assumption; its fresh rework and execution were
  accepted with execution record
  `30fc7c4f2053b8aa48cb31ec86851528c4aba19e2107ed526663bf61054d4cd9`.
  Its selector returned zero lessons, so this result is not evidence that a
  lesson caused improvement and activates no policy or routing change.
- Two comparable OpenRouter Ox Change Artifact attempts ended at exactly
  32,000 output tokens with `finish=length`, one at max and one at high. This is
  an observed route boundary, not a proven provider cap or quota. The current
  runner can now preserve opt-in typed `incomplete_output` and `zero_delivery`
  failure receipts while rejecting partial/empty output and granting no retry
  permission. The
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
  that does not require P00 runtime construction. The runnable checklist is
  `docs/product/session-command-center-preview-uat-checklist.md`; do not build
  more Preview UI before observed friction.
- `ponytail` and `orch-worker` remain required per actor until a real comparable
  cohort reaches three attempts, but no later than 2026-09-20. Fixture-only
  attempts do not retire the ritual. At the boundary Sol records an explicit
  keep or remove decision.
- Legacy unnamespaced learning events remain historical observations. They can
  become activation evidence only through the generic provenance-preserving
  migration seam; migration records stay in a distinct namespaced confidence
  family and never merge with their unnamespaced source cohort.
- `job_seam.rs` and lifecycle preview contracts are frozen walking-skeleton
  seams. Do not expand them or connect a fake to production UI without the real
  H00 consumer.
- The DeepSeek connector remains a qualified appliance for this machine. Do
  not turn its absolute paths and pins into a configuration framework; the
  repository gate now detects manifest/connector/profile/overlay/auth-helper
  pin drift. DSH Ox route qualification must be repeated after any affected
  Harness, provider model, reasoning, profile or patch release change.
- Local `artifacts/`, `graphify-out/`, build products and runtime telemetry are
  deliberately unversioned.

## Ordered backlog

1. **Product Owner UAT on 50–60 sessions.** Find one known Codex decision and
   one DeepSeek workstream, reveal both exact sources, write one reviewed
   Closure, restart, and find its decision without terminal navigation. Record
   observed friction before proposing code. Use
   `docs/product/session-command-center-preview-uat-checklist.md`.
2. **Finish E3 with a real Codex Desktop disconnect/reconnect observation.**
   The credential-free MCP fixture now proves durable record, one spawn,
   server-observed disconnect, out-of-client completion and fresh-process get.
   It does not prove the real Desktop transport, so E3 and H00 remain blocked.
   A separately authorized run must follow
   `docs/architecture/codex-desktop-e3-observation-protocol.md`.
3. **After accepted E3 and separate authority, prove H00 durable jobs and E10,
   then complete S00 Session Manager.** Do not let the optional legacy adapter
   silently widen authority or skip honest unsupported lifecycle states.
4. **H1 Rust journal/runtime, then full Git Autopilot and deploy.** Delivery
   follows truthful reconnectable runtime state, but must not be deferred past
   the point where accepted work leaves the user with Git mechanics. When the
   Rust scheduler actually owns dispatch, move incomplete-output enforcement
   there with strict-subset, finite-budget and no-replay tests; do not expand
   the current external P00 command into a second scheduler.
5. **GEPA and measured scaling last.** Promote only after comparable real
   evidence exists; B8 remains offline `no_change`/`shadow_only` until then.

## Validation snapshot

As of 2026-08-24 the authoritative repository gate covers:

- Orch confidence plus the 33-scenario atomic ledger/lesson-selector self-check
  (namespace/provider isolation, crash safety, distinct attempts, chronology,
  safe migration) and guarded Critic-boundary corpus checks;
- Brief/Understanding/Attempt, smart fallback and durable OpenCode
  success/incomplete/zero-delivery receipt conformance;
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
