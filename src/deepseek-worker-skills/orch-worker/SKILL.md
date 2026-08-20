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
  "restated_outcome": "observable result in your own words",
  "deliverables": ["..."],
  "non_goals": ["..."],
  "constraints": ["..."],
  "assumptions": ["..."],
  "conflicts": ["..."],
  "verification_plan": ["..."],
  "first_action": "first planned execution action"
}
```

Do not add a confidence score. Use `aligned` only when the result, boundaries
and oracle agree with the Brief. Use `needs_context` when a fact is missing and
`conflict` when two requirements cannot both hold. Do not start implementation
in the understanding attempt.

## During execution

- Invoke Ponytail before substantive work.
- Change only the writable surface named by the Brief.
- Stop for a new product decision, a medical/business meaning change, missing
  authority, failed safety boundary or an oracle that cannot be run.
- Run the assigned deterministic oracle. A self-review is not acceptance.
- Do not read credentials or broaden permissions. Do not commit, push, deploy,
  merge or publish unless the immutable Brief explicitly authorizes that exact
  effect.

## Handoff

Return the result, exact files changed, commands and exit codes, unresolved
work, observed usage/cache evidence when available, and any mismatch that
caused rework. A Critic and Sol decide whether the result is accepted.
