# Worker skill amendment — shared meaning in the existing receipt

**Status:** reviewed and applied by Root on 2026-09-09, with versioned
`prep-controls-v2` instructions. The original Opus packet did not edit
`src/deepseek-worker-skills/orch-worker/SKILL.md`, the runtime, tests, the
manifest or the versioned automatic implementation control; the bound Worker
skill is read-only for the Worker that drafted this.

**Why:** the accepted owner amendment makes concise shared-meaning and
sufficient-context practice standing guidance in appropriate future Scalens
delegations. The canonical skill and
[`boundary-and-terminology.md`](../../plugins/scalens/skills/scalens/references/boundary-and-terminology.md)
plus the new
[`reverse-brief-practice.md`](../../plugins/scalens/skills/scalens/references/reverse-brief-practice.md)
already carry the Root-side practice. The Worker skill still needs the matching
sentence about where the answers go, because the receipt schema is exact and a
Worker that invents a field loses a whole turn.

## Insertion 1 — where the answers go

Place after the paragraph in `## Before execution` that ends "Root may rebrief
once; a second mismatch stops the branch." as a new subsection:

```markdown
### Shared meaning inside the existing fields

When the Brief freezes term meanings, a producer/consumer pair or a small
discriminating scenario, answer inside the fields the receipt already has:

- `restated_outcome` states the observable effect, the intended use and, when a
  scenario is supplied, the result you predict for it;
- `constraints` states the supplied meaning, unit, identity axis, missing-value
  spelling and the invariant that must survive failure, replay and the next
  lifecycle step;
- `assumptions` states your own reading where the Brief left one open;
- `conflicts` names the concrete missing fact, with `needs_context`;
- a real boundary mapping observation may state the predicted consumer-visible
  result.

Never add `term_prediction`, `assumed_consumer` or any other key: the field set
is exact. A definition holds for the project and contract that supplied it and is
never reused because the word matches, and a simple internal slice can need no
term at all. Agreement is not understanding: Root froze the expected answer
before reading your receipt and compares it against the source contract.
```

## Insertion 2 — proportional checks

Replace the last bullet of `### Outcome and correctness rules`, currently "Add a
test only when it discriminates: a real invariant, meaningful inputs, and at
least one plausible bad implementation it catches.", with:

```markdown
- Add a test only when it discriminates: a real invariant, meaningful inputs, and
  at least one plausible bad implementation it catches. Prefer an existing real
  boundary and a narrow interface over an interface per struct, a new layer or a
  refactor of the target project. Use a property test only for a true invariant
  with an explicit input domain, stated exceptions, units, an independent oracle
  and a reproducible counterexample; a deterministic example or consumer test is
  enough when it catches the defect. Check the next real consumer step too,
  because component-local tests have passed while the actual reopen and the real
  path accounting failed.
```

## What the amendment must not become

- No new `UnderstandingReceipt` or `boundary_contracts` field, and no change to
  `validate_understanding`, `require_observation` or the mapping regexes.
- No claim of a machine semantic gate. Rust checks mapping coverage and envelope
  identity; Root selects the terms and judges the predictions.
- No global glossary, no per-task terminology scan of the target project, no
  mandatory layer, trait or refactor ritual, and no fixed top-N term budget: over
  budget, narrow the task or merge duplicates.
- No change to routing, effort, storage, Ponytail staging, cost reporting or the
  pending qualifiers.

## After applying

Both insertions are present in the canonical Worker skill
`src/deepseek-worker-skills/orch-worker/SKILL.md`: insertion 1 as the subsection
"Shared meaning inside the existing fields" and insertion 2 as the extended last
bullet of "Outcome and correctness rules". This document stays the dated record
of the amendment, not a pending request.

Root applies both insertions, updates the versioned automatic implementation
control text separately once live old-envelope jobs finish, and runs the release
skill validator, `xmllint` over `references/evals.xml` and `git diff --check`
inside the normal gate.
