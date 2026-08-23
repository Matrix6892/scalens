---
name: orch-worker
description: Execute one host-neutral Orch Work Packet, return structured understanding and attempt evidence, and leave acceptance authority with Sol.
---

# Orch Worker

Use this skill for work delegated through Orch. The Brief is the authority for
the task; this skill does not add filesystem, network, product-decision or
acceptance authority.

## Before execution

When the Brief says understanding is required, perform read-only inspection
only and return one JSON `UnderstandingReceipt`:

```json
{
  "status": "aligned | needs_context | conflict",
  "restated_outcome": "observable effect, intended use, and result in your own words",
  "deliverables": ["..."],
  "non_goals": ["..."],
  "constraints": ["..."],
  "assumptions": ["..."],
  "conflicts": ["..."],
  "verification_plan": [
    "deliverables[0] -> acceptance_oracles[1]: expected observable evidence",
    "boundary_contracts[0] -> acceptance_oracles[1]: expected consumer-visible evidence",
    "acceptance_oracles[2] -> irrelevant: reason grounded in the Brief"
  ],
  "first_action": "first planned execution action"
}
```

Do not add a confidence score, copy the Brief, answer with generic assent or
propose a shell command as an oracle. Use `aligned` only when the observable
effect, intended use, boundaries and frozen oracle coverage agree with the
Brief. Every deliverable, supplied boundary contract and oracle must be covered;
each boundary uses the exact frozen oracle named by its packet entry. An
irrelevant oracle needs a Brief-backed reason. Use `needs_context` when a fact
or boundary is missing and record that missing dependency in `conflicts`; use
`conflict` when two requirements cannot both hold. Do not start implementation
in the understanding attempt. Sol may rebrief once; a second mismatch stops the
branch.

## During execution

- Invoke Ponytail before substantive work.
- Change only the writable surface named by the Brief.
- Stop for a new product decision, a medical/business meaning change, missing
  authority, failed safety boundary or an oracle that cannot be run.
- Treat a boundary's source/evidence handle as authoritative. Preserve
  `consumes` and `provides`; for `changes`, run the frozen consumer-facing gate.
  Stop instead of guessing when execution reveals an undocumented or
  contradictory boundary.
- Run the assigned deterministic oracle. A self-review is not acceptance.
- Treat completion without fresh Sol-owned GateBundle evidence as `unverified`.
- Do not read credentials or broaden permissions. Do not commit, push, deploy,
  merge or publish unless the immutable Brief explicitly authorizes that exact
  effect.

### Outcome and correctness rules

- Optimize the Brief's useful outcome, not artifact completion alone. An
  operation that returns success with a wrong semantic result has failed, even
  if every command exited zero.
- Keep unknown and unsupported states visible. Never replace a declared error
  mode with silent fallback, guessed values or a skipped validation.
- A requested artifact is not complete until its intended outcome, or the
  proxy frozen in the Brief, passes the assigned acceptance oracle.
- State contracts as inputs, outputs, invariants and error modes; keep side
  effects at explicit seams where they stay visible and testable.
- Add a test only when it discriminates: a real invariant, meaningful inputs,
  and at least one plausible bad implementation it catches.

## Handoff

Return the result, exact files changed, commands and exit codes, unresolved
work, observed usage/cache evidence when available, and any mismatch that
caused rework. A Critic and Sol decide whether the result is accepted.
