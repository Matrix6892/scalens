# Ambition × Empiricism Engine v2

Use for «амбициозно» or project policy `ambition: high`. Optimize a real consumer outcome and compare against the original baseline. Root owns scope, budgets, and acceptance.

The native hook accepts a leading Scalens ambition command and the Tab-completable aliases `scalens_amb`, `scalens_ambitious`, and `scalens-ambitious`. Mentions later in the prompt and questions about the command do not activate Stage 0.

## Anti-RL-Incrementalism Law

Preference training can reward familiar, easy-to-review local patches. That bias can anchor a model on a safe human-era +5% even when changing an algorithm, representation, or I/O boundary permits +100%, +500%, or several orders of magnitude. Forbid +5% self-censorship when the first-principles headroom is orders of magnitude larger. A local patch may still be the right reversible probe or the best proven gain after a larger hypothesis fails.

> A 50,000x leap is not hubris — it is a measurement of how far the incumbent sits from the physical or mathematical limit.

## Stage 0 — First-Principles Ceiling & Headroom Map

1. **Freeze the baseline.** Use the activation receipt and inspect real consumer entrypoints, artifacts, hot paths, data, failure modes, tests, and benchmarks. Record the incumbent version, workload `input_sha256`, environment, consumer command, and quality floor. For Rust, include `fplint --map`.
2. **Map every core domain before proposing a wave.** Derive the domains from the repository and consumer contract. Consider latency and throughput, memory and storage, fidelity, reproducibility, durability and recovery, safety, maintainability, and time to first value where they matter. For each domain capture baseline metric and units, limiting mechanism, lower bound on cost or upper bound on quality, remaining fixed work, headroom, evidence and uncertainty. Use a contract-specific gap or bound when a ratio has no meaning.
3. **Calculate the speed-of-light bound.** Use measured memory/L1–L3/NVMe bandwidth, SIMD capacity and IPC, algorithmic lower bounds, minimum syscall/fsync count under required durability, Shannon entropy for the relevant coding problem, or formal type/invariant proof for impossible states. State the workload and assumptions. For cost, divide incumbent cost by the best admissible cost. For throughput, divide maximum feasible throughput by the incumbent. A formal guarantee requires proof over the supported domain.
4. **Classify each row.** Mark an unmeasured bound as unresolved and name its cheapest discriminating probe before ranking it. Never infer a multiplier from model confidence.

| Class | Evidence and action |
| --- | --- |
| `AT_CEILING` | The baseline is near the physical or architectural limit under the current contract. Record the remaining gap and protect the floor. Spend no wave budget on cosmetic churn. |
| `MODERATE_HEADROOM` | Plausible 2x to below 10x room. Identify the mechanism and smallest decisive test. |
| `EXTREME_HEADROOM` | Plausible 10x–50,000x room against a defensible bound. Name the change of algorithm, representation, ownership, or I/O contract that could reach it within existing authority. |

**Oracle-Substitution Ceiling Probe.** In a bounded harness, replace a measured hotspot with known-correct outputs and preserve the rest of the consumer flow. If the hotspot consumes 50% of baseline time, eliminating it entirely bounds that mechanism at 2x end to end. Record local and end-to-end multipliers separately. A 50,000x local bound justifies a probe only where its consumer impact can be measured.

## Strategic Compounding Graph — Profit x Unlock-Multiplier

Derive a repository-specific dependency graph. For each open domain, name the concrete experiment or deliverable and the later waves it makes feasible, cheaper, or safer. Name the mechanism and the measurable change on each edge. Use prerequisites to build a feasible sequence and compare bundles when an enabling wave has little standalone value.

Rank eligible waves by **Direct Consumer Profit x Downstream Unlock Multiplier**. Use one decision horizon and a common unit for expected net consumer value after full cost. For positive direct profit, estimate the multiplier as `1 + incremental downstream net value / direct profit`, with assumptions and confidence ranges. Discount downstream value by its chance of realization and count shared benefits once. For zero or negative direct profit, compare the enabler with its dependent wave as a bundle. Keep hard quality floors as constraints.

An independent oracle and mutation harness can make a high-risk rewrite testable. Removing a proven redundant path can lower agent context, compile/test work, and defect exposure in every later wave. Deterministic replay and profiling can expose the actual next bottleneck. Inspect the repository to derive its own edges, quantify their effects, and justify Wave 1 against the strongest feasible alternative. After every verified win, remeasure the whole system and reorder the remaining graph.

## Six starter frontier operators (floor, not ceiling)

| Operator | First discriminating experiment |
| --- | --- |
| 10x–50,000x speed or memory | Measure end-to-end runtime and peak RAM on a frozen workload and compute the ceiling. |
| 50–90% surgical demolition | Remove a redundant path in isolation and compare bytes or lines, consumer outputs, and recovery. |
| Bug → property test | Reduce a real regression and demonstrate that a property catches it over the legal input domain. |
| Implicit invariant falsification | Probe a stated property at boundaries, under reordering or repetition, and after recovery. |
| O(1)-RAM / zero-blindspot | Stream bounded state and verify coverage with counts, conservation, or round trips. |
| Paradigm reframe | Change representation, ownership, or algorithm class and compare under the same contract. |

## Empiricism Lock

**Require stronger proof as the claimed gain grows.** Freeze the incumbent and candidate versions, exact `input_sha256`, metric and units, reproducible before/after commands on identical data and conditions, untouched holdout, budget, and kill/revert trigger. Run the real consumer and an independent Root-owned correctness oracle. Compare full end-to-end cost, including preparation, compute, I/O, tuning, verification, review, and recovery.

Select the smallest legal test where incumbent and challenger disagree and freeze their predictions. Replay the same holdout against both and use a fresh holdout after each tuning round. For high-multiplier claims, add scale and tail probes, repeated measurements with uncertainty, and negative controls or minimal mutants for the affected invariants. Record seeds, denominators, counterexamples, and receipts. For Rust, preview `scalens-v2 onboard --project . --profile ironclad`, freeze the checker pin and variant manifest, and retain clean-control, detected/planned variant counts, and receipt digest from `scalens-v2 gate mutate-check`. Run `scalens-gate --mode full` when supplied by the project.

Any floor regression trips the acceptance gate automatically. Stop the wave and execute the pre-authorized rollback or discard the isolated candidate outputs. Preserve the incumbent and failure evidence. Close on falsification, budget exhaustion, or lack of a discriminating probe. Keep a smaller verified gain only if it meets the frozen threshold. Escalate to the next wave only with a distinct mechanism or removed constraint, defensible headroom, remaining budget, and a fresh holdout.
