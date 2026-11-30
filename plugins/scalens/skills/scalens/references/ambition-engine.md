# Ambition × Empiricism Engine

Use for «амбициозно» or project policy `ambition: high`. The multiplier is
a question about the original baseline. Optimize the consumer outcome and
count full cost, including preparation, verification, recovery, and review.

## Six orthogonal frontier operators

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
