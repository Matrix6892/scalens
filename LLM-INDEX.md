# LLM reading router

**Snapshot:** 2026-08-30
**Audience:** a model entering without conversation history
**Goal:** load the smallest authoritative context needed for the current task.

## Always read first

1. [README](README.md) — product promise, problem, current/future boundary and
   historical lineage.
2. [Agent rules](AGENTS.md) — repository-specific authority and safety
   constraints.
3. [Current handoff](continue.md) — present state, validation and next safe
   action.

Do not load every document “for completeness”. The full corpus is evidence on
demand, not a default prompt. After the three files above, choose one route.

## One runtime entry point

The product commands live in the Rust release binary
`apps/session-command-center-preview/target/release/orch`:
`learning`, `brief`, `route`, `critic`, `checkpoint`, `source`, `worker luna`,
`worker opencode`, `worker deepseek`, `credential`, `profiles`, `validate`,
`receipt`, `activate`, `p00` and `opus mcp`.
Rust owns the contracts, receipts and safety checks, while bounded adapters may
launch third-party `git`, Claude Code, Codex, OpenCode and DSH Node CLI
processes. The shell commands used for setup and repository gates are thin
wrappers and are not a second product runtime.

## Choose one route

| Intended work | Load next | Load only if needed |
| --- | --- | --- |
| Orchestrate work through Orch's current Worker routes (Luna/max first; Flash/max second; Muse/xhigh for explicitly public input only) | [Canonical orchestration skill](plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/SKILL.md), then the pinned capability manifest | [Route policy](plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/references/route-policy.md), learning mechanism and exact Worker-cell receipts only when the packet needs them |
| Prepare, settle, record, select, activate or evaluate delegation learning evidence | The release binary `apps/session-command-center-preview/target/release/orch learning ...`, especially `prepare`, `settle` and `evaluate-lessons`; the [current handoff](continue.md) explains the receipt chain | New events/registry are explicitly namespaced; legacy unnamespaced evidence remains a separate historical cohort. Load only cited runtime handles, never commit runtime state or infer cross-project/H1 authority |
| Maintain or use the optional Delegate Opus bridge or skill (bounded exact-Opus planning/challenge; H00 durability still blocked) | [Runtime skill contract](src/delegate-to-opus/SKILL.md), [development guide](docs/DEVELOPMENT.md), then the directly relevant runtime reference | Existing FUSE audit or source files named by the contract |
| Discuss what Worker Orchestration should be | [Product Alignment v4](docs/product/worker-orchestration-product-alignment.md), accepted [IA-0001](docs/product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md), [IA-0002](docs/product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md) and [IA-0003](docs/product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md) | [PRD](docs/product/worker-orchestration-product-spec.md), relevant ADR and research |
| Plan Worker Orchestration implementation | Complete the product route, then [agent-native foundation](docs/architecture/agent-native-engineering-foundation.md), [technical specification](docs/architecture/worker-orchestration-technical-spec.md), [executable plan](docs/architecture/worker-orchestration-executable-plan.md) | [Glossary](CONTEXT.md), relevant ADR and source-backed research |
| Review a decision or understand its motivation | [ADR index](docs/adr/README.md), then the named ADR | The research or challenge/adjudication linked by that ADR |
| Compare a harness, model, sandbox, skill, router or optimizer | Relevant document under `docs/research/` | Technical contract and ADR governing the experiment; do not infer capability from research alone |
| Continue a bounded manual DeepSeek evidence wave (heartbeat automation paused) | [Overnight wave plan](docs/research/deepseek-harness-overnight-wave-plan-2026-08-15.md), then the `deepseek-harness-orchestrator` plugin profile | Full Matt audit, ADR-0039 and exact Worker-cell receipts only when the packet needs them |
| Work on the local application, session lifecycle or external pilot | [Session-management and pilot research](docs/research/session-management-and-pilot-selection-2026-08-09.md), [ADR-0036](docs/adr/0036-make-the-mvp-a-session-aware-local-application.md), then S00/S03 in the executable plan | Exact ACP/native adapter source and target-project files named by the Work Packet |
| Maintain the accepted bounded P00 path or inspect/rerun its proof | [Current handoff](continue.md), P00 in the [executable plan](docs/architecture/worker-orchestration-executable-plan.md), the Preview app and its Rust P00 modules | P00 state, snapshot, checkpoint and Git-stage checks are rust_native; the accepted repeat proves a local commit and Closure, not H1 authority |
| Continue H1 implementation after planning-only mode is explicitly lifted | Executable plan slice, all its declared dependencies, current handoff | Only the contracts and source surfaces in that Work Packet; P00 evidence never substitutes H00/S00–S10 |

## Runtime references are progressive disclosure

- Collaboration/routing change:
  [orchestration router](src/delegate-to-opus/references/orchestration-router.md).
- Claude Code execution change:
  [Claude Code playbook](src/delegate-to-opus/references/claude-code-playbook.md).
- Delegation judgment or prompting change:
  [delegation guidance](src/delegate-to-opus/references/delegation-guidance.md).
- Evaluation change: the relevant eval file and its linked runtime contract.

Reading every reference before a bounded maintenance change defeats the
repository's own context-minimization principle.

## Authority when documents disagree

Do not silently blend incompatible statements. Use this order:

1. accepted Product Alignment plus accepted Intent Amendments and external
   Product Owner receipts;
2. `AGENTS.md` and the runtime skill contract for current Delegate Opus
   behavior; future-product bullets in `AGENTS.md` are a derived safety summary
   and never override accepted Product Alignment, ADRs or the technical
   specification;
3. accepted ADRs;
4. agent-native foundation and technical specification;
5. executable plan;
6. PRD for product-language interpretation;
7. research and model challenges as evidence, not authority;
8. `continue.md` for current state, never for silently changing product intent.

A material unresolved conflict is an Open Product Decision. Return it to Sol or
the Product Owner; never make a Worker guess.

## Before acting, answer these checks

1. Is this current Delegate Opus or future Worker Orchestration?
2. Is Worker Orchestration still planning-only for this scope?
3. Which accepted product artifact and ADR own the requested behavior?
4. Can its user-visible consequence be explained without decision-bearing
   jargon?
5. Is the task a product choice, an evidence experiment or an implementation
   slice?
6. Which uncertainty is genuinely unresolved, and which fact is already
   recorded?
7. Does the proposed action preserve Sol authority, quality floor, isolation,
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
