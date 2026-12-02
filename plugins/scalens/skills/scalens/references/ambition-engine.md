# Ambition × Empiricism Engine

Use for «амбициозно» or project policy `ambition: high`. The multiplier is
a question about the original baseline. Optimize the consumer outcome and
count full cost, including preparation, verification, recovery, and review.

For Rust, review the quality floor with
`scalens-v2 onboard --project . --profile ironclad`. Freeze the project inputs,
checker pin, and variant manifest before comparison. Capture the clean control
and variant results from `scalens-v2 gate mutate-check` and the results of
`scalens-gate --mode full` when the project supplies it. Record coverage as
detected variants over planned variants and retain the receipt digest and
observable consumer outputs at each accepted transition.

## Stage 0 — Project-First Frontier Goal Synthesis

Never treat the starter operators below as a closed checklist or limit goals
to the words the user typed. Before picking any target, inspect the project
itself and synthesize goals at the highest specialist depth the system rewards:

1. **Discover project-native quality axes.** Read the real artifact — code,
   manifests, entrypoints, hot paths, I/O boundaries, tests, benchmarks, and
   consumer outputs (`scalens-v2 ambition scan` plus `fplint --map` for Rust).
   Derive 5–10 orthogonal product and engineering axes that actually govern
   this project's value (for example: end-to-end throughput or tail latency,
   memory/cache footprint, numerical or statistical fidelity, determinism and
   reproducibility, crash durability and recovery, security and fail-closed
   invariants, operational uptime, cognitive simplicity and smaller codebase
   surface, ergonomics and time-to-first-value). Never hardcode a fixed domain
   template; let the codebase and consumer decide which axes matter most.
2. **Principal-specialist elevation (bridge expertise gaps).** Users often
   know the desired product leap without knowing the deepest specialist levers
   in the underlying stack. Translate product intent into staff/principal
   engineering hypotheses using exact domain mechanisms (CPU microarchitecture,
   cache locality, branch prediction, SIMD/data-oriented layout, zero-copy I/O,
   OS/kernel syscalls, compiler/type-level state machines, lock-free or
   deterministic concurrency, storage atomicity, numerical stability, formal
   invariants, or domain-native algorithms). Name the concrete physical or
   mathematical lever and its expected measurable delta — never empty jargon.
3. **Compounding quality avalanche (Amdahl re-ranking).** Do not stop after
   improving one axis. After every verified win, re-profile the whole system:
   once one bottleneck shrinks 10×–100×, the next dominant constraint (safety,
   simplicity, memory, reliability, UX, test fidelity, or a newly exposed hot
   path) becomes the highest-leverage frontier. Re-rank axes in whatever order
   compounds consumer value fastest so the product grows smaller, clearer,
   faster, safer, and more reliable wave after wave.
4. **Anti-hallucination anchor.** Higher ambition never lowers proof rigor.
   Every synthesized specialist goal must pass the Empiricism Lock below
   before implementation: observable metric and unit, frozen workload
   (`input_sha256`), ceiling probe, real consumer check, and kill/revert rule.

## Six starter frontier operators (floor, not ceiling)

| Operator | First discriminating experiment |
| --- | --- |
| 10× → 1000× speed or memory | Measure end-to-end runtime and peak RAM on a frozen workload. Replace the measured bottleneck with an oracle and compute the ceiling. |
| 50–90% surgical demolition | Remove the redundant path in isolation. Compare bytes or lines deleted, consumer outputs, failure handling, and recovery. |
| Bug → property test | Reduce a real regression to its smallest case. Generalize over the legal input domain and verify that the old behavior fails. |
| Implicit invariant falsification | State a hidden assumption as a property. Try its boundary, reordering, repetition, and recovery against an independent oracle. |
| O(1)-RAM / zero-blindspot | Stream bounded state. Check coverage with counts and conservation or round-trip evidence. Distinguish a proof from sampling. |
| Paradigm reframe | Change representation, ownership, or algorithm class. Compare to the incumbent under the same observable contract and cost accounting. |

## Three Level-100 mechanisms

1. **Oracle-Substitution Ceiling Probe.** Before coding, replace the hotspot in
   a bounded harness with cached correct outputs or estimate its zero-cost
   limit from the profile. Preserve downstream work and quality. If 50% of
   total latency disappears, the ceiling is 2×. Redirect the next probe if
   that ceiling defeats the target.
2. **Active Disagreement Discrimination.** Have incumbent and challenger name
   the single smallest valid input where their predictions differ. Freeze
   both predictions and units before running the independent oracle. If no
   disagreement is testable within budget, close the round.
3. **Review → Contract Mutation.** Convert a confirmed finding into a minimal
   faulty variant of the contract's implementation. Keep the generalized
   property only when correct behavior passes and the property catches that
   real minimal mutant. For randomized checks, record seed and cases.

## Empiricism Lock

Before each round freeze the consumer command, exact baseline and candidate
versions, workload and units, preserved quality floor, untouched holdout,
budget, and kill/delete trigger. Specify the smallest falsifier and comparison
conditions. Keep the incumbent reproducible. Use fresh holdout data after
every round of tuning and record denominators, costs, and negative results.
A sampled check establishes evidence only for the tested population.

## Auto-escalation FSM

| State | Transition |
| --- | --- |
| Baseline | Replay the real consumer and verify the floor. Freeze inputs and investigate the total-system ceiling. |
| R1 10× | Test the smallest reversible probe against baseline. |
| R2 100× | Enter only with remaining budget, a new mechanism or removed constraint, a viable ceiling, and a fresh holdout. |
| R3 1000× | Apply the same gate with a distinct mechanism and new holdout. |
| Close | Trigger on falsification, floor regression, exhausted budget, missing discriminating probe, or completion of R3. |

Apply the escalation gate at every transition. Retain a smaller verified gain
when it clears the recorded acceptance threshold. On the kill/delete trigger,
revert the candidate or discard only its authorized disposable outputs.
Record the hypothesis, command, measured effect, counterexample, and verdict.
