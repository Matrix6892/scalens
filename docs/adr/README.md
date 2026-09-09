# ADR writing standard

Current implementation and routing are tracked in the
[Scalens wave](../product/scalens-wave-20260909.md) and [handoff](../../continue.md).
The decisions below preserve their original context and model names. References
to Luna/Flash as the principal Workers or to a TypeScript bridge do not override
today's Rust runtime and Opus-first substantive route. Conditional peer review
and retained cost telemetry do not impose an ROI-proof gate on ordinary work.

**Root model update:** [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
prospectively replaces Sol-exclusive model binding with one host-selected Root
(Sol or Astra). Original ADR text and historical acceptance evidence are retained.

Every accepted architectural decision in this project records the complete decision story rather than only its final sentence:

1. **Context and motivation** — the problem, relevant preconditions, trade-off, and the user's reasoning when it is known.
2. **Decision** — the chosen product or architectural rule and its important boundaries.
3. **Expected result** — what should become measurably or observably better if the decision is implemented.
4. **Consequences** — included when non-obvious costs, follow-up obligations, or future options need to remain visible.

Do not invent motivation or expected outcomes. When either is inferred rather than stated, label the inference explicitly. Keep evidence and later verification separate from the expectation recorded at decision time.

## Decision index

1. [Separate Worker Orchestration from Delegate Opus](0001-separate-worker-orchestration.md)
2. [Keep adaptive policy under Sol](0002-sol-governed-adaptive-policy.md)
3. [Use GEPA as an offline Policy Laboratory](0003-gepa-offline-policy-laboratory.md)
4. [Compose worker policy at three levels](0004-three-level-worker-policy.md)
5. [Give each worker one clear brief and escalate conflicts](0005-one-worker-brief-with-escalation.md)
6. [Have Sol adjudicate work and peer critique](0006-sol-adjudicates-work-and-peer-critique.md)
7. [Record every run but promote only recurring patterns](0007-record-every-run-promote-recurring-patterns.md)
8. [Let Task Families evolve only with Sol approval](0008-govern-task-families-with-sol-approved-evolution.md)
9. [Trigger policy maintenance adaptively with a mandatory backstop](0009-trigger-policy-maintenance-adaptively-with-a-backstop.md)
10. [Keep policy memory reversible and tiered](0010-keep-policy-memory-reversible-and-tiered.md)
11. [Own a thin Rust kernel, keep external systems replaceable, and converge only on value](0011-own-a-thin-rust-kernel-and-replace-the-edges.md)
12. [Give each run an immutable Skill Capsule](0012-give-each-run-an-immutable-skill-capsule.md)
13. [Require Sol-owned adaptive planning before execution](0013-require-sol-owned-adaptive-planning-before-execution.md)
14. [Isolate every Worker run and integrate through one trusted writer](0014-isolate-worker-runs-and-integrate-through-one-writer.md)
15. [Adapt the execution safety envelope without learning away protection](0015-adapt-the-safety-envelope-without-learning-away-protection.md)
16. [Use pinned modular subscription Host Adapters](0016-use-pinned-modular-subscription-host-adapters.md)
17. [Persist every orchestration run in an embedded Rust journal](0017-persist-runs-in-an-embedded-rust-journal.md)
18. [Make Delegate Opus delegations reconnectable jobs](0018-make-delegate-opus-delegations-reconnectable-jobs.md)
19. [Make planning worker-aware and evolutionary](0019-make-planning-worker-aware-and-evolutionary.md)
20. [Route a heterogeneous Worker portfolio instead of fixing roles](0020-route-a-heterogeneous-worker-portfolio.md)
21. [Make Git Autopilot the default product experience](0021-make-git-autopilot-the-default-experience.md)
22. [Keep product compaction reversible and host-independent](0022-keep-product-compaction-reversible-and-host-independent.md)
23. [Optimize the model–harness combination, not prompts alone](0023-optimize-the-model-harness-combination.md)
24. [Select complete resource-aware delivery routes, not isolated model calls](0024-select-complete-resource-aware-execution-plans.md)
25. [Rotate Sol context through verified epochs while durable artifacts remain truth](0025-rotate-sol-context-through-verified-epochs.md)
26. [Use tiered split-plane Execution Cells instead of one universal sandbox](0026-use-tiered-split-plane-execution-cells.md)
27. [Keep the Evidence Archive local-first without making it a growth ceiling](0027-keep-evidence-local-first-with-namespaced-growth.md)
28. [Govern economics with quality floors and marginal-value gates](0028-govern-economics-with-quality-floors-and-marginal-value.md)
29. [Design for bounded agent context, not ceremonial layers](0029-design-for-bounded-agent-context.md)
30. [Translate accepted requirements into tiered executable contracts](0030-translate-requirements-into-executable-contracts.md)
31. [Evolve boundaries from observed context friction under Sol control](0031-evolve-boundaries-from-context-friction.md)
32. [Apply the agent-native leverage loop to both the control plane and target projects](0032-apply-agent-native-leverage-to-target-projects.md)
33. [Require deliberate Product Alignment before technical planning](0033-require-deliberate-product-alignment.md)
34. [Build through a contract-first walking skeleton and evidence-triggered fakes](0034-build-through-a-contract-first-walking-skeleton.md)
35. [Version material goal changes as Intent Amendments](0035-version-material-goal-changes.md)
36. [Make the MVP a session-aware local application](0036-make-the-mvp-a-session-aware-local-application.md)
37. [Prove portability through staged Rust-project pilots](0037-prove-portability-through-staged-rust-project-pilots.md)
38. [Harden Delegate Opus before Worker Orchestration runtime](0038-harden-delegate-opus-before-worker-runtime.md)
39. [Run DeepSeek Workers in nono cells with bounded RTK](0039-run-deepseek-workers-in-nono-cells-with-bounded-rtk.md)
40. [Govern delegation depth by economic value and relay context progressively](0040-govern-delegation-depth-by-economic-value.md)

## Accepted intent amendments

- [IA-0001: Make consequential decisions plain-language and recognition-based](../product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md)
- [IA-0002: Session-aware local product and delivery sequence](../product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md)
- [IA-0003: Proof Slice and economically adaptive delegation](../product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)

- [IA-0004: Root model compatibility](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)

## Decision quality audits

- [2026-08-04: accepted, incomplete, and open Worker Orchestration decisions](../research/decision-quality-audit-2026-08-04.md)
- [2026-08-08: Product Alignment and autonomous-execution source synthesis](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md)
- [2026-08-08: Product Alignment Opus challenge and Sol adjudication](../research/product-alignment-opus-challenge-2026-08-08.md)
- [2026-08-09: session-aware candidate-v3 Opus challenge and Sol adjudication](../research/session-aware-candidate-v3-opus-challenge-2026-08-09.md)
