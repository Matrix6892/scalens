# LLM reading router

**Root identity in Scalens v2:** Gemini 4 Neon at `high`, or `xhigh` for
consequential math, recovery, or security. Sol and Astra are Workers and QA.
[IA-0006](docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md) defines the host workflow.
[IA-0004](docs/product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
continues to define legacy wire compatibility.

**Snapshot:** 2026-10-07. **Current work and open obligations:**
[continue.md](continue.md), [maintenance backlog](docs/audits/scalens-maintenance-backlog-20260929.md)
and [recent-session reconciliation](docs/audits/scalens-session-reconciliation-20260930.md).
The [backlog execution inventory](docs/audits/scalens-backlog-execution-20261002.md)
records the October corrections and external prerequisites. Opus is temporarily
paused by the owner; initial seven Sol/high Workers were authorized for this
pass only, later capped at five concurrently.
The [T3-derived execution inventory](docs/audits/t3-scalens-upgrade-execution-20261006.md)
tracks the mandatory decision frame and five bounded packages; its completion
evidence is separate from the earlier research proposal.
The [quality matrix](docs/research/scalens-quality-holdouts-20261002.md) and
[Q02 primary-source evidence](docs/research/q02-public-benchmark-evidence-20261002.md)
separate executable checks from model/public-benchmark claims.
The [dated finish line](docs/architecture/scalens-finish-line-20260922.md)
preserves F1–F6 and risk-sized rituals R0/R1/R2; it is not a second active queue.
For a user-facing explanation of current capabilities, defaults, options and
isolation, read [current usage](docs/product/scalens-current-usage.md). For
optimization/eval choices, read the [DSPy/GEPA assessment](docs/research/scalens-optimization-evaluation-20260930.md).
The dated entries below preserve the scope and evidence of their own wave.
Current response-only refusal work: [accepted specification](docs/product/scalens-readonly-failure-receipts-20260930.md)
and [Opus → Sol evidence](docs/experiments/opus-sol-failure-receipts-20260930.md).
**Earlier accepted intent:** [IA-0005](docs/product/worker-orchestration-intent-amendment-0005-quality-throughput-and-rust.md)
adds quality growth, throughput, full-cost learning and owned-workflow Rust.
Read it before the older product route. The [2026-09-10 wave](docs/product/scalens-wave-quality-and-rust-20260910.md)
records that wave's Sloy task and proposed Scalens packets, not today's running jobs.
**Audience:** a model entering without conversation history
**Goal:** load the smallest authoritative context needed for the current task.

**Bounded implementation, 2026-09-20:** [directional experience and SQLite](docs/architecture-experience.md) records the owner-authorized backlog pilot, Opus work and Flash budget of about $5. This additive slice does not activate the broader plan.

Next-task advice: [experience-prepare CLI](docs/architecture-experience-prepare-cli.md)
loads reviewed source IDs from SQLite and produces bounded sourced advice. It
does not activate lessons, qualify Flash or modify sealed prepared envelopes.

Batch fact evaluation: [preflight reducer](docs/worker-preflight.md) describes the
pure Rust rule and CLI. Caller-supplied validity is not a live credential probe
or production route qualification.

Latest measured coordination: [five Opus groups and25 Flash](docs/archive/2026-09-waves/five-pods-results-20260920.md).
Follow-on bounded work: [receipt mapping proposal](docs/experience-receipt-ingestion-cases.md)
and [selection cases](docs/experience-selection-cases.md). These two documents
are proposals; only the separately checked preflight slice is implemented.

**Design checkpoint, 2026-09-20:** the user requested a documentation-only
architecture review and simpler economical routing. Start that discussion with
[target architecture](docs/architecture.md), [migration plan](docs/architecture-plan.md),
[product decisions](docs/architecture-decisions.md) and, only for cited facts,
[evidence](docs/architecture-evidence.md). Explicit answers are separated from
recommendations. These proposals do not activate new runtime policy or lift the
implementation pause.

**Later clarification, 2026-09-20:** [adaptive direction](docs/architecture-adaptive.md)
and the updated [decision register](docs/architecture-decisions.md) supersede
mandatory peer review, fixed retry recommendations and a public-only pilot.
The user explicitly authorized Opus recovery and useful bounded Opus/Flash
experiments. [Today's pilot](docs/archive/2026-09-waves/architecture-pilot-20260920.md) records actual
results; this is not activation of the full proposed controller.

## Always read first

1. [README](README.md) — product promise, problem, current/future boundary and
   historical lineage.
2. [Agent rules](AGENTS.md) — repository-specific authority and safety
   constraints.
3. [Current handoff](continue.md) — present state, validation and next safe
   action. Its superseded checkpoints live in the
   [wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md),
   which is dated evidence rather than current guidance.

Do not load every document “for completeness”. The full corpus is evidence on
demand, not a default prompt. After the three files above, choose one route.

## Scalens v2

Start with the [canonical skill](plugins/scalens/skills/scalens/SKILL.md).
Read the playbook for the active trigger. The v2 CLI commands require a host
with that runtime.

- Frontier experiments → [Ambition × Empiricism](plugins/scalens/skills/scalens/references/ambition-engine.md)
- Briefs and acceptance → [Neon–Astra/Sol protocol](plugins/scalens/skills/scalens/references/neon-astra-protocol.md)
- External project attach → [Rust FP onboarding](plugins/scalens/skills/scalens/references/rust-fp-onboarding.md)
- Incident learning → [Failure classes](plugins/scalens/skills/scalens/references/failure-classes.md)

## Existing Rust runtime entry point

The product commands live in the Rust release binary
`apps/session-command-center-preview/target/release/scalens`:
`cycle`, `route`, `brief`, `learning`, `critic`, `opus mcp`, `opus execute`,
`opus job-run`, `opus job-wait`, `opus open-jobs`, `opus failures`,
`opus review-failure`, `opus workspace-history`, `worker luna`, `worker opencode`, `worker deepseek`,
`worker deepseek-probe`, `worker preflight-evaluate`, `worker pilot-prepare`,
`doctor`, `quota`, `cost`, `models`, `harness`, `storage`, `storage cells`,
`checkpoint`, `source`, `receipt`, `validate`, `profiles`, `credential`,
`activate` and `p00`. `scalens --help` prints the top-level usage;
see [the development guide](docs/DEVELOPMENT.md) for command examples.
Rust owns the contracts, receipts and safety checks, while bounded adapters may
launch third-party `git`, Claude Code, Codex, OpenCode and DSH Node CLI
processes. The shell commands used for setup and repository gates are thin
wrappers and are not a second product runtime.

## Choose one route

| Intended work | Load next | Load only if needed |
| --- | --- | --- |
| Maintain documentation, shorten the handoff or continue the maintenance audit | [Current handoff](continue.md), [maintenance backlog](docs/audits/scalens-maintenance-backlog-20260929.md), then [development workflow](docs/DEVELOPMENT.md#development-workflow) | `tests/docs_drift.rs` for file-link, command-group and handoff-size checks; dated archive only for the cited historical decision |
| Orchestrate work through the shipped Rust CLI policy (latest Opus/high for substantive work, latest Opus/xhigh for financial, recovery and complex code, latest Luna/max for simple checkable work, latest Luna/max for default read-only review, latest Luna/high for read-only review only on explicit request, Flash reviewers only on explicit request, latest MiMo/high through OpenCode Go for read-only review only on explicit request, Muse/xhigh for explicitly public input only) | [Canonical orchestration skill](plugins/scalens/skills/scalens/SKILL.md), then the model and harness registry | [Route policy](plugins/scalens/skills/scalens/references/route-policy.md), learning mechanism and exact Worker-cell receipts only when the packet needs them |
| Freeze a shared component boundary or an ambiguous term before parallel Workers | [Boundary and terminology](plugins/scalens/skills/scalens/references/boundary-and-terminology.md), then the source its `evidence` handle names | The Rust packet validator in `apps/session-command-center-preview/src/brief.rs` when the machine-checked fields are in question |
| Cover a known September 8 failure family in a new packet | [Scoped known failures](plugins/scalens/skills/scalens/references/known-failures-2026-09-08.md) | Only the row that matches the packet; these are historical source-error records, not accepted-execution evidence |
| Prepare, settle, record, select, activate or evaluate delegation learning evidence | The release binary `apps/session-command-center-preview/target/release/scalens learning ...`, especially `prepare`, `settle` and `evaluate-lessons`; the [current handoff](continue.md) explains the receipt chain | New events/registry are explicitly namespaced; legacy unnamespaced evidence remains a separate historical cohort. Load only cited runtime handles, never commit runtime state or infer cross-project/H1 authority |
| Judge what the local release already covers before promising a capability | [Current handoff](continue.md), then the «Что уже работает» table in [README](README.md) | [Release status](docs/product/scalens-release-status-20260909.md) as the dated 2026-09-09 baseline and the [drift inventory](docs/audits/scalens-documentation-drift-20260909.md) when a document seems to disagree with the runtime |
| Plan or account for build caches and Worker cell storage | `scalens storage plan` and `scalens storage cells plan`, then [storage admission](plugins/scalens/skills/scalens/references/learning-and-recovery.md#storage-admission) | The Rust modules `src/storage.rs` and `src/storage/cells.rs` when a budget, class or lifecycle decision is in question |
| Repair local prerequisites or an early repository-gate failure | Run `scalens doctor [--json] [--repository-root DIR]`, then [pinned local host dependencies](docs/DEVELOPMENT.md#pinned-local-host-dependencies) | Doctor reports local checks and repair guidance; it does not install dependencies or establish complete Worker/provider readiness |
| Maintain or use the Opus subscription bridge (bounded exact-Opus work plus local durable jobs; broad H00/H1 transport authority is still not established) | [Legacy bridge contract](plugins/scalens/skills/scalens/references/legacy-bridge-reference.md), [development guide](docs/DEVELOPMENT.md), then the directly relevant runtime reference | Existing FUSE audit or source files named by the contract |
| Discuss what Worker Orchestration should be | [Product Alignment v4](docs/product/worker-orchestration-product-alignment.md), accepted [IA-0001](docs/product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md), [IA-0002](docs/product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md) and [IA-0003](docs/product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md) | [PRD](docs/product/worker-orchestration-product-spec.md), relevant ADR and research |
| Plan Worker Orchestration implementation | Complete the product route, then [agent-native foundation](docs/architecture/agent-native-engineering-foundation.md), [technical specification](docs/architecture/worker-orchestration-technical-spec.md), [executable plan](docs/architecture/worker-orchestration-executable-plan.md) | [Glossary](CONTEXT.md), relevant ADR and source-backed research |
| Review a decision or understand its motivation | [ADR index](docs/adr/README.md), then the named ADR | The research or challenge/adjudication linked by that ADR |
| Compare a harness, model, sandbox, skill, router or optimizer | Relevant document under `docs/research/` | Technical contract and ADR governing the experiment; do not infer capability from research alone |
| Continue a bounded manual DeepSeek evidence wave (heartbeat automation paused) | [Overnight wave plan](docs/research/deepseek-harness-overnight-wave-plan-2026-08-15.md), then the `scalens` plugin profile | Full Matt audit, ADR-0039 and exact Worker-cell receipts only when the packet needs them |
| Work on the local application, session lifecycle or external pilot | [Session-management and pilot research](docs/research/session-management-and-pilot-selection-2026-08-09.md), [ADR-0036](docs/adr/0036-make-the-mvp-a-session-aware-local-application.md), then S00/S03 in the executable plan | Exact ACP/native adapter source and target-project files named by the Work Packet |
| Maintain the accepted bounded P00 path or inspect/rerun its proof | [Current handoff](continue.md), [current runtime and trusted Git contracts](docs/DEVELOPMENT.md#current-orch-worker-flow), P00 in the [executable plan](docs/architecture/worker-orchestration-executable-plan.md), then its Rust modules | The frozen baseline is checked before delivery; Closure validates consistent SHA-1/SHA-256 receipts; P00 evidence grants no H1 authority |
| Continue H1 implementation after planning-only mode is explicitly lifted | Executable plan slice, all its declared dependencies, current handoff | Only the contracts and source surfaces in that Work Packet; P00 evidence never substitutes H00/S00–S10 |

## Runtime references are progressive disclosure

- Collaboration/routing change:
  [orchestration router](plugins/scalens/skills/scalens/references/orchestration-router.md).
- Claude Code execution change:
  [Claude Code playbook](plugins/scalens/skills/scalens/references/claude-code-playbook.md).
- Delegation judgment or prompting change:
  [delegation guidance](plugins/scalens/skills/scalens/references/delegation-guidance.md).
- Boundary contract, ambiguous term or receipt mapping change:
  [boundary and terminology](plugins/scalens/skills/scalens/references/boundary-and-terminology.md).
- Scalens Worker skill change (stable binding ID `orch-worker`): the canonical
  [Worker contract](src/deepseek-worker-skills/orch-worker/SKILL.md).
- Git snapshot, fingerprint or local delivery change:
  [trusted local Git](docs/DEVELOPMENT.md#trusted-local-git); configured content
  filters fail closed, including conditional destination-worktree configuration.
- Several isolated author packets and Root delivery:
  [Git workflow](plugins/scalens/skills/scalens/references/git-workflow.md).
- Historical execution/correction file observations:
  [bounded workspace history](plugins/scalens/skills/scalens/references/workspace-history.md).
- Scalens hosted in T3 or external cross-provider execution:
  [T3 host reference](plugins/scalens/skills/scalens/references/t3-code.md).
- Luna/OpenCode process timeout or pipe-liveness change:
  [current Worker connectors](docs/DEVELOPMENT.md#current-worker-connectors);
  one monotonic process budget covers stdin, exit and descendant-held output.
- Evaluation change: the relevant eval file and its linked runtime contract.

Reading every reference before a bounded maintenance change defeats the
repository's own context-minimization principle.

## Authority when documents disagree

Do not silently blend incompatible statements. Use this order:

1. accepted Product Alignment plus accepted Intent Amendments and external
   Product Owner receipts;
2. `AGENTS.md` and the runtime skill contract for current Scalens
   behavior; the future-product rules in
   [change discipline](docs/architecture/change-discipline.md) are a derived
   safety summary and never override accepted Product Alignment, ADRs or the
   technical specification;
3. accepted ADRs;
4. agent-native foundation and technical specification;
5. executable plan;
6. PRD for product-language interpretation;
7. research and model challenges as evidence, not authority;
8. `continue.md` for current state, never for silently changing product intent.

A material unresolved conflict is an Open Product Decision. Return it to Root or
the Product Owner; never make a Worker guess.

## Before acting, answer these checks

1. Is this current Scalens or future Worker Orchestration?
2. Is Worker Orchestration still planning-only for this scope?
3. Which accepted product artifact and ADR own the requested behavior?
4. Can its user-visible consequence be explained without decision-bearing
   jargon?
5. Is the task a product choice, an evidence experiment or an implementation
   slice?
6. Which uncertainty is genuinely unresolved, and which fact is already
   recorded?
7. Does the proposed action preserve Root authority, quality floor, isolation,
   heterogeneous criticism, provenance and compensable external effects?

Only then load the narrower evidence required to act.

## Archive note

The **Core Pack** contains this router, the README, agent rules, current handoff
and archive index for fast orientation. Links to deeper documents intentionally
resolve only in the repository or **Full Evidence Pack**. The Full Evidence Pack
preserves all Markdown, including ADRs and research, but is not intended to be
inserted into one model context. The reason for this split and the duplication
measurements are recorded in the [documentation information-architecture
audit](docs/research/documentation-information-architecture-audit-2026-08-09.md).

For new models or reasoning/cost observations, use
[model adaptation](plugins/scalens/skills/scalens/references/model-adaptation.md)
and [the current experiment](docs/experiments/model-adaptation-20260930.md).
