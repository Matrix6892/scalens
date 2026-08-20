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
    "acceptance_oracles[2] -> irrelevant: reason grounded in the Brief"
  ],
  "first_action": "first planned execution action"
}
```

Do not add a confidence score, copy the Brief, answer with generic assent or
propose a shell command as an oracle. Use `aligned` only when the observable
effect, intended use, boundaries and frozen oracle coverage agree with the
Brief. Every deliverable and oracle must be covered; an irrelevant oracle needs
a Brief-backed reason. Use `needs_context` when a fact is missing and `conflict`
when two requirements cannot both hold. Do not start implementation in the
understanding attempt. Sol may rebrief once; a second mismatch stops the branch.

## During execution

- Invoke Ponytail before substantive work.
- Change only the writable surface named by the Brief.
- Stop for a new product decision, a medical/business meaning change, missing
  authority, failed safety boundary or an oracle that cannot be run.
- Run the assigned deterministic oracle. A self-review is not acceptance.
- Treat completion without fresh Sol-owned GateBundle evidence as `unverified`.
- Do not read credentials or broaden permissions. Do not commit, push, deploy,
  merge or publish unless the immutable Brief explicitly authorizes that exact
  effect.

## Handoff

Return the result, exact files changed, commands and exit codes, unresolved
work, observed usage/cache evidence when available, and any mismatch that
caused rework. A Critic and Sol decide whether the result is accepted.
