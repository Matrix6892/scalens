# Boundary contracts and shared terminology

Read this reference when a packet crosses a real component or project boundary,
when two Workers must agree on the meaning of a term, or when a supplied
boundary looks incomplete or contradictory.

Shared meaning across manufacturers is the central value of Scalens. Opus, Luna,
Flash and any future Worker only compose if the same words denote the same
observable things. This reference strengthens the existing `boundary_contracts`
workflow and its runtime checks. There is no contract registry service, and none
should be described as if it existed.
[`reverse-brief-practice.md`](reverse-brief-practice.md) is the short field guide
for writing the packet and the receipt.

## What the runtime actually checks

`brief.rs` validates each optional `boundary_contracts` entry with exactly four
fields:

| Field | Rule |
| --- | --- |
| `contract_id` | Non-empty text, unique within the packet |
| `relation` | Exactly `consumes`, `provides` or `changes` |
| `evidence` | Non-empty handle naming the readable source of the meaning |
| `oracle_index` | Zero-based index that must reference an existing acceptance oracle |

A `boundary_contracts` list that is absent or empty is normal. A non-empty list
adds the `boundary_contract` reason to the effective understanding policy and
enters the context digest, so a changed boundary invalidates an old accepted
understanding. An `oracle_index` pointing past the end of `acceptance_oracles`
is rejected: this is the phantom-boundary check, and it is the reason a Worker
must never invent `boundary_contracts[0]` for a packet that supplies none.

Rust checks mapping coverage, boundary identity and prepared-envelope identity.
It judges no term meaning and discovers no ambiguity, so nothing below becomes a
machine semantic gate: Root selects the terms and judges the predictions.

## What Root freezes behind the evidence handle

The four machine-checked fields carry identity, not meaning. Before parallel
work Root freezes the meaning itself in the readable source that `evidence`
names, and the Context Capsule carries only the task-relevant part of it:

1. stable contract ID and relation;
2. exact readable source and its version or snapshot;
3. input/output types, units, identity axes and serialized missing-value representation;
4. error semantics, including which errors are observable at the boundary;
5. invariants the consumer may rely on;
6. one discriminating counterexample that a wrong reading would accept;
7. the consumer oracle that decides the behavior.

Root compares the producer's and the consumer's stated meaning against that same
source before dispatching either slice. Put only decision-relevant details into
the capsule and request a named missing source instead of loading a corpus.
The Root oracle uses this public schema too; an unstated spelling such as `null`
versus `unknown` cannot become a private acceptance requirement.

## Which meanings belong in the packet

Meaning is scoped to one target project and one contract. A word never carries a
definition across projects or contracts because it matches: transfer it
explicitly or leave it out. Take the definition from the target project's own
types, schemas and docs, and freeze the exact versioned bytes in the packet
rather than a handle to a document that can change under the Worker.

- Include a term or invariant only when a different reading changes the
  observable outcome of this task. Producer and consumer receive the same one.
- Never cut the applicable set to a fixed top-N. Over context budget, narrow the
  task or consolidate duplicate terms; silently dropping an applicable term is
  the same defect as an omitted lesson.
- Do not run a per-task terminology scan of the whole project, build a global
  glossary, or require a layer, trait or refactor ritual in the target project.
  A simple internal slice can need no term row and no boundary entry at all.

## Discriminating prediction in the understanding turn

At a risky boundary, put one small scenario into the packet and ask the Worker to
predict its observable result in the **existing** understanding turn. Root
freezes the expected answer before reading the Worker's output and compares it
against the source contract, not against a second model. Agreement between two
Workers, or a copied contract ID, proves consistency and never correctness.

The prediction uses existing fields: `restated_outcome`, `constraints` or
`assumptions`, and the observation of a real boundary mapping may state the
predicted consumer-visible result. `term_prediction` and `assumed_consumer` are
not receipt fields, and `validate_understanding` rejects any extra key.

Worked example. Definition: available balance is the settled amount after
reserves. Scenario: settled 1000, reserve 300, pending deposit 200. Expected
answer 700 minor units. An answer of 900 exposes a different reading before any
code exists, which is the whole point of asking early.

## Rules for the Worker

- State the observable consequence of the boundary in your own words and map it
  to its frozen oracle. Copying the contract ID or a hash is consistency
  evidence, never semantic proof.
- Preserve `consumes` and `provides`. A `changes` relation names the
  consumer-facing oracle that decides the behavior, but naming it is not an
  instruction to run it: run only the public checks the Brief explicitly
  assigns, and leave the private acceptance oracle to Root. A protected path
  that appears in a diagnostic is not read authority; request the missing public
  fact instead.
- A missing decision-relevant meaning returns `needs_context` with the missing
  dependency recorded. A supplied contradiction returns `conflict`. Both happen
  before that slice executes, not after an implementation exists.
- An internal-only slice has no boundary. Do not fabricate one, and never derive
  a boundary from the writable surface.
- A passing local component test is insufficient. The behavior needs an
  independent consumer test that the author did not write.
- Map only real supplied boundaries. A packet with no `boundary_contracts` has
  no boundary mapping line in its receipt.

## Ambiguous-term table

Give every ambiguous term one row before parallel work. Keep the table inside
the packet that needs it; do not globalize one project's vocabulary into
unrelated packets.

| Term | Precise contextual meaning | Unit or identity | Source | Commonly wrong reading |
| --- | --- | --- | --- | --- |
| example: `balance` | Settled amount after fees | Minor units of the named asset | Ledger schema v3 | Pending amount before fee deduction |
| example: `amount` | Charged value of one line | Minor units, never a float share | Invoice schema v2 | Major units or a percentage |
| example: `account` | Identity axis of the aggregate | External account ID, not the row ID | Ledger schema v3 | Joining two accounts that share a customer |
| example: evicted cache | Entry the next job may rebuild | Cell ID plus source epoch | Storage admission contract | Deleted state the next consumer cannot reopen |

The rows cover the three questions that actually change behavior: the unit, the
identity axis, and what the next real consumer sees. A row is worth writing only
when a wrong reading would change an observable result.

Scalens' own recurring terms are frozen in the main skill's table:
`boundary_contract` against `writable_surface`, accepted understanding against
accepted code, source epoch against toolchain epoch, requested identity against
observed identity, list-price estimate against API charge, and the authority of
the component being implemented against the authority of the current actor.

## Proportional checks

Clean Architecture, DDD, SOLID, TDD and property testing are means of reducing
the context an actor needs, never quotas. Prefer an existing real boundary and a
narrow interface over an interface per struct, a new layer or a target-project
refactor.

- Write the public behavior check before the implementation when the behavior is
  material; a check written afterwards can freeze a wrong reading.
- Use a property test only for a true invariant with an explicit input domain,
  stated exceptions, units, an independent oracle and a reproducible
  counterexample. Do not infer "balance is never negative" for every account. A
  deterministic example or consumer test is enough when it catches the defect.
- Name the actual consumer and check the next lifecycle step. Cache eviction must
  preserve source and receipts **and** still permit a real cell reopen and
  rebuild: one wave passed every component-local test while the actual Luna
  reopen and the real path accounting failed, because a surviving directory shape
  is not evidence of the next worker's permissions.

## Authority is not a boundary contract

`writable_surface` is filesystem authority for this attempt and comes from
`execution_binding.writable_paths`. It is never derived from a boundary, and a
boundary is never derived from it.

A Worker implementing a controller that will later own a private scratch
directory has no authority to create that directory now. Root runs host-level
qualification. When a check cannot run inside the assigned cell, report it once
with the exact observation and continue; do not revert files, invent scratch
paths or probe for permissions. Probes belong to the Rust runtime.

That distinction is worth strengthening in briefs, and it is also true that one
real attempt made the actor mistake itself. Where the evidence does not settle
which of the two caused a given failure, record the cause as `unknown` rather
than assigning it to Root, the Brief or the Worker by default.

## Understanding receipt mapping

The receipt schema lives in
[`orch-worker`](../../../../../src/deepseek-worker-skills/orch-worker/SKILL.md#before-execution).
Two mechanical rules cause most rework:

- one indexed mapping per line, with an immediate colon after
  `acceptance_oracles[n]`, all indices zero-based;
- no semicolons, backticks, `&&`, `||` or `$(` inside a mapping observation,
  because the current parser rejects them.

Every `verification_plan` entry is a real indexed mapping. Do not add a
decorative trailing summary, a control-name mapping or an index copied from an
illustrative example.

[`reverse-brief-practice.md`](reverse-brief-practice.md) maps each reverse-brief
item onto the field that already carries it.
