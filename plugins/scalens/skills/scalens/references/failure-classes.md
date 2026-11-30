# Cross-project failure classes

After Root triage, use `scalens-v2 memory record` and
`scalens-v2 memory compress` where available. For each reproducible incident,
retain the class, verified cause, smallest failing case, expected/observed
result, command, scope, cost, and preventive check. Keep sensitive evidence
in its authorized project. Share only approved, sanitized class summaries.

| Class | Symptom | Smallest preventive check |
| --- | --- | --- |
| FC-1 Paranoia Spiral | Review grows without changing the decision | Tie each finding to a decision and repro. Apply expected-value cutoff after two confirmed findings. |
| FC-2 One-Sided Pendulum | A correction meets one bound and breaks the other | Freeze floor and ceiling. Exercise a case at each boundary. |
| FC-3 False-Green Synthetic Tests | Fixtures pass while the consumer fails | Run a pinned consumer scenario plus a material failure. Make the check reject a minimal faulty variant. |
| FC-4 Silent Empty/Exit-0 Success | A successful process yields no usable output | Check schema, expected artifact count and whether zero is a legal result. Emit an actionable failure. |
| FC-5 Context Inertia & Phantom Abstractions | Stale assumptions or unused interfaces keep growing | Recheck the source of truth and trace live consumers before adding a layer. |
| FC-6 Boundary/Unit Drift | A producer and consumer disagree about units, ranges or ownership | Pin units and ownership at the boundary. Test a known conversion and its edge cases. |
| FC-7 Shared-State Collisions | Writers overwrite results or accept stale evidence | Enforce disjoint write sets and exclusive leases. Bind evidence to exact input versions. |
| FC-8 Codex Cyber-Filter False Triggers | An authorized QA brief is refused or an unrelated failure looks like a refusal | Keep the exact diagnostic and stated action. Use precise QA terms and adjudicate the refusal before any further action. |

## Principle Compression & Retirement Law

1. Fix the confirmed defect, then map the incident to its cause and class.
   Track distinct incidents, including counterexamples and false positives.
   A class record does not grant workflow, route or data authority.
2. After two or three converging incidents, encode one zero-prompt-token check
   at the contract owner in `fplint` or `brief lint` where mechanically possible.
   Test a minimal real failure and a legal neighbor before activation. Give
   Root the evidence and false-positive cost for approval.
3. Once active, delete the redundant prose rule and duplicate incident
   prescriptions. Keep compact evidence pointers and a concise human rule
   only for judgments the check cannot express.
4. On model upgrades, rerun the original failures plus a fresh holdout.
   Retire model-specific rules whose evidence no longer supports them.
   Preserve product and safety invariants and their deterministic checks.
