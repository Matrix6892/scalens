# Current handoff — Orch

**Updated:** 2026-08-30
**Purpose:** current implemented truth, open verification and the ordered
backlog. Product intent belongs in `README.md`; task-specific reading starts at
`LLM-INDEX.md`. Older wave narratives remain recoverable from Git and runtime
evidence instead of staying in this always-read handoff.

## Current implemented truth

- GPT-5.6 Sol is the sole root orchestrator, integrator, policy promoter and
  final acceptance authority.
- The product runtime is one Rust release binary:
  `apps/session-command-center-preview/target/release/orch`. It exposes
  `learning`, `brief`, `route`, `critic`, `checkpoint`, `source`, `worker`,
  `credential`, `profiles`, `validate`, `receipt`, `activate`, `p00` and
  `opus mcp`. `worker deepseek` is the current Rust controller for the pinned
  DSH routes.
- The canonical Orch skill is
  `plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/`.
  Its active Codex path is a direct symlink to this checkout.
- `assets/capability-profiles.json` now owns the Worker order:

  1. `codex-luna-max`: Codex CLI `0.148.0`, exact `gpt-5.6-luna`, reasoning
     `max`, ChatGPT auth and read-only sandbox.
  2. `dsh-flash-native`: DSH `dsh-v0.1.0-rc.7`, exact
     `deepseek-v4-flash`, reasoning `max`, one flat Worker with descendant
     execution surfaces disabled.
  3. `opencode-zen-muse-spark-free-xhigh`: OpenCode CLI `1.18.23`, Zen exact
     `muse-spark-1.2-contributor-free`, variant `xhigh`, explicitly public
     read-only input only.

- Luna passed a durable read-only canary in thread
  `01a04eef-8f0c-7f73-aa24-a1e62af2788a` without file changes.
- Flash's first canary was rejected because Ponytail and Orch Worker ran in
  parallel. The fresh rework invoked them sequentially and passed. Both the
  rejected and accepted attempts are in the learning ledger.
- Muse passed a public read-only canary in session
  `ses_fb10be54affesJirRT4wA5kZAa`. SQLite attests provider `opencode`, exact
  model, `xhigh`, OpenCode `1.18.23`, sequential skill calls, final text and
  zero session cost. The live model catalog exposes no `max`; `xhigh` is its
  largest variant and currently reports zero input/output/cache cost.
- Muse's provider may use prompts and completions to train future Meta models.
  The Rust Brief compiler therefore defaults unspecified data to private and
  rejects Muse unless the packet explicitly declares
  `data_classification: public`.
- All Ox Alpha routes retain historical evidence but have
  `selectionEnabled: false`. Brief compilation and route fallback reject them
  for new work.
- The canonical skill now follows an agent-writing hierarchy: one short ordered
  main loop, completion criteria per step and context pointers to route and
  learning/recovery references. `writing-for-agents` is guidance only; Workers
  do not need it installed.
- Rust owns routing, contracts, receipts, isolation and acceptance checks. It
  starts external `git`, Claude Code, Codex CLI, OpenCode CLI and DSH Node CLI
  processes as bounded adapters. The setup and gate shell commands are thin
  wrappers and do not contain a second product runtime.

## Current learning boundary

- `orch learning prepare` selects every active scoped Candidate Lesson
  when at most three apply and binds selection, packet, exact route, staged
  skill bytes and the accepted UnderstandingReceipt.
- Four or more applicable lessons produce `PreparationBlocked` with
  `lesson_capacity_conflict`, no Brief/AttemptReceipt and CLI exit code 3.
- `settle` records every considered attempt, including empty output, invalid
  machine data, missing skills and validator rejection. It derives exact
  lesson ID/version attribution from the validated PreparedDelegation.
- `evaluate-lessons` is read-only. It reports source evidence, independent
  attributed outcomes, counterevidence, staleness and guard candidates without
  changing activation, expiry, routing or policy.
- Current registry `active` means only “eligible for a bounded trial.” It does
  not mean validated, mandatory, routing-changing or H1 Active Policy.
- Activation needs two distinct logical packet/final receipt identities, exact
  namespace and route scope, expiry, holdout and rollback. Selection excludes
  expired, inactive, cross-namespace and scope-mismatched lessons.
- One rebrief is allowed for the same packet. A second mismatch stops that
  packet, not the user's root task. Sol settles the evidence and then splits the
  task, adds a named source, chooses another proven route or returns a real
  product decision to the owner.

## Designed for S08/H1, not implemented in H0

- Proposed lifecycle:
  `candidate → trial → default → guard → retired`.
- One success never promotes a lesson. `default` needs independent accepted
  attempts and a holdout without the lesson.
- Only a deterministic safety/correctness rule may become mandatory `guard`.
- `stale` is a computed flag. Release drift, expiry, counterevidence or
  quality/cost degradation stops an ordinary lesson until revalidation; a stale
  safety guard blocks the affected operation until replacement or re-proof.
- The current capacity of three never silently excludes a fourth applicable
  lesson. Future dynamic `N` applies only to optional experiments; mandatory
  guards and validated ordinary rules stay outside the context economy.

## Git Autopilot boundary

Git Autopilot is not waiting for manual user confirmation. The implemented P00
boundary can create and verify only a local commit plus Closure. Remote push,
PR, merge and deploy controllers, credentials, effect journal and compensation
adapters belong to future S05/S06 and are neither implemented nor authorized.

## Verification snapshot

Passed on 2026-08-30:

- `cargo fmt --check`, the complete Rust test suite, Clippy with warnings as
  errors and the optimized `orch` build;
- a real local DSH containment check, including two concurrent checks, without
  a provider call;
- the Rust MCP stdio process and its exact five production tools, without a
  Claude call;
- learning, Brief, routing, confidence, Critic, P00, Opus policy/profile,
  isolated worktree, E3 fixture, activation, profile and skill contracts;
- both active skill links, JSON, XML, repository identity and
  `git diff --check`;
- no executable Python, JavaScript or TypeScript product source remains.

The Rust release binary and toolchain are installed locally. Completion or a
commit still requires a fresh `./scripts/check.sh` after the last change.

## Ordered backlog

1. Run Product Owner UAT on the existing Preview with 50–60 real sessions and
   record observed friction before more UI code.
2. With separate live-action authority, perform one real Codex Desktop E3
   disconnect/reconnect observation.
3. After accepted E3 and separate implementation authority, prove H00 durable
   jobs and E10, then complete S00 Session Manager.
4. Continue S01–S10 in dependency order. Git Autopilot remote effects arrive in
   S05/S06; reversible learning lifecycle arrives in S08; GEPA follows in S09.
5. Requalify any Worker route when model, provider, harness, reasoning, billing
   or sandbox identity changes. Muse's free price and public-input policy are
   evidence with an expiry, not a permanent product promise.

## Safety boundaries

- Workers never receive real provider credentials, shared Git/remote authority
  or primary-checkout write access.
- Unknown billing, identity, sandbox, quota or effect state fails closed.
- Runtime learning state and live canary evidence stay outside Git.
- No overnight automation, push, PR, merge, deploy or destructive provider
  action is enabled by this change.
