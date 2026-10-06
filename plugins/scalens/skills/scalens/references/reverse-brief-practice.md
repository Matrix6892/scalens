# Reverse brief practice

Read this when the outcome of a packet depends on the meaning of a term, a unit,
an identity axis, an error spelling or the next consumer step. It says what Root
freezes in the packet and where a Worker puts the answer inside the **existing**
`UnderstandingReceipt`. It adds no field, no service and no runtime check.

## What Root freezes in the packet

Include a term or invariant only when a different reading changes the observable
outcome of this task. Take the meaning from the target project's own types,
schemas and docs, and put the exact versioned bytes into the packet rather than a
link to a document that can change under the Worker.

1. the observable outcome and its intended use;
2. the meaning of each material term with its unit and identity axis;
3. the actual producer and the actual consumer, not a hypothetical one;
4. a small discriminating scenario whose result the Worker must predict;
5. the invariant that must survive failure, replay and the next lifecycle step;
6. the concrete fact to request by name when it is missing.

Selection rules:

- no hard top-N cut. Over context budget, narrow the task or consolidate
  duplicate terms; never silently drop an applicable one.
- no per-task global terminology scan and no project-wide glossary. A simple
  internal slice can legitimately need no term row and no boundary entry.
- meaning is scoped to this project and this contract. The same word elsewhere is
  a different question: transfer a definition explicitly or not at all.
- Root freezes the expected answer to the scenario **before** reading the Worker
  output and compares it against the source contract. Two models agreeing, or a
  copied contract ID, is consistency, not correctness.

## Where each item goes in the existing receipt

The base receipt keeps its nine exact fields. New marked preparations also
require the compiler's versioned `decision_frame` extension, validated through
the prepared-aware entry point. Term predictions still use the fields below;
never add `term_prediction`, `assumed_consumer` or another unbound key.

| Reverse-brief item | Existing field |
| --- | --- |
| Observable outcome and intended use | `restated_outcome` |
| Meaning, unit, identity axis, missing-value spelling | `constraints` for a supplied rule, `assumptions` for your own reading |
| Actual producer and consumer | the observation of the mapping that covers that work |
| Predicted result on the supplied edge case | `restated_outcome` or `assumptions`, and inside a real boundary mapping observation |
| Invariant across failure, replay and the next lifecycle step | `constraints` |
| Concrete missing fact | `conflicts`, with `status` `needs_context` |

## Mapping lines

Three shapes are accepted, one per line, all indices zero-based and taken from
the frozen packet:

```text
deliverables[i] -> acceptance_oracles[n]: observation
boundary_contracts[i] -> acceptance_oracles[n]: observation
acceptance_oracles[n] -> irrelevant: reason grounded in the Brief
```

A boundary line must use the oracle its packet entry names, and a packet with no
`boundary_contracts` has no boundary line at all. The observation may not repeat
the oracle text verbatim and may not contain `;`, a backtick, `&&`, `||` or `$(`.
Every entry is a real mapping: no decorative summary, no control-name line.

Illustrative example. The indices belong to this example only:

```text
deliverables[0] -> acceptance_oracles[0]: settled balance 1000 minus 300 reserve with a 200 pending deposit returns 700 minor units, and the pending deposit stays outside the available amount
boundary_contracts[0] -> acceptance_oracles[1]: the ledger consumer reads the same settled amount after replay, and an unobserved fee is serialized as unknown rather than 0
acceptance_oracles[2] -> irrelevant: the packet declares no migration deliverable
```

## Proportional checks

Check both the predicted values and their explanation. Name which declared
output each example distinguishes. A wrong numeric value is still observable
when a later boolean happens to stay the same; conversely, do not claim the
boolean changed when it did not. Keep actual cases and counterfactual examples
explicitly separate. A rebrief may repair a statement, never narrow the frozen
acceptance criteria. After the one allowed rebrief, a remaining mismatch stops
the packet even when the structural validator and arithmetic checks pass.

Before sealing understanding, Root records whether each supplied prediction
matches the frozen source-derived answer. A missing or different prediction
requires the bounded rebrief, even if the structural validator says `execute`.
Use the existing failure workflow for a real mismatch: project and contract,
exact source epoch, case, expected and observed answers, model/harness/effort,
cause and the guard that would catch a repeat. Record ambiguity or a wrong Root
oracle as such; do not label it a Worker failure. A scoped candidate lesson is
selected through normal preparation, never inserted into unrelated projects.

On a change, select only affected meanings and actors for new cases. Each actor
must answer for its own frozen packet: one model's receipt is never another's
proof. Reuse is limited to the same validated envelope; changing a bound source,
skill, contract or route requires fresh preparation and acceptance. This is
targeted packet construction, not a new incremental semantic cache.

- Write the public behavior check before the implementation when the behavior is
  material. A check written after the fact can freeze a wrong reading.
- Use a property test only for a true invariant with an explicit input domain,
  stated exceptions, units, an independent oracle and a reproducible
  counterexample. "balance is never negative" is not an invariant of every
  account. A deterministic example or consumer test is enough when it catches the
  defect.
- Check the next real step, not only the local component. Cache eviction must
  preserve source and receipts **and** still permit an actual cell reopen and
  rebuild; the surviving directory shape proves nothing about the worker's real
  permissions or path accounting.
- Prefer an existing real boundary and a narrow interface. No interface per
  struct, no mandatory layer and no target-project refactor.
- Run only the public checks the Brief assigns and report their exact commands
  and exit codes. Root owns the independent final oracle.

## What the runtime does and does not do

Rust enforces mapping coverage, boundary identity and prepared-envelope identity.
It does not judge term semantics and does not discover ambiguity. Root selects
the terms and judges the predictions, so this practice travels as an instruction
in the Brief and is not a machine semantic gate.
