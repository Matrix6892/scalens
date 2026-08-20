# Keep policy memory reversible and tiered

## Context and motivation

Worker Orchestration must retain enough evidence to learn from repeated Builder and Peer Critic behavior, but placing every trajectory, critique, and lesson into live context would steadily raise cost and eventually make relevant guidance harder to find. Replacing that history with one repeatedly rewritten summary creates the opposite risk: provenance and useful edge cases can disappear, turning an attractive generalization into cargo cult that can no longer be audited. Automatic deletion would make an early compaction mistake irreversible before the product has evidence that its retention policy is trustworthy.

## Decision

Policy Memory will have three reversible tiers:

1. the **Policy Working Set** contains only current policies, applicable lessons, and unresolved candidates needed for live orchestration;
2. **Evidence Digests** compact older material while preserving stable references to the Adjudication Records and artifacts from which every conclusion came;
3. the **Evidence Archive** retains the original local evidence outside normal model context.

Policy Maintenance Reviews may propose moving, merging, restoring, or retiring material across these tiers, but every change that affects live policy remains versioned and Sol-approved. The MVP performs no automatic irreversible deletion. Compaction and deterministic pruning remain separate operations: an LLM may propose a digest, while deterministic code preserves identities, provenance links, and the source archive.

## Expected result

Live Worker Briefs should receive a small, relevant body of guidance without sacrificing the ability to inspect why a lesson exists, recover detail after a bad summary, or re-evaluate old evidence after a model or Task Family changes. Storage can grow locally during the MVP, while reasoning cost and context pressure follow the useful working set rather than the full historical record.

## Consequences

The system must maintain stable artifact identities and traceable tier transitions, and archived evidence will be slower to inspect than active material. Local storage will not be minimized initially; irreversible retention policies can be considered only after measured archive use and successful restore audits show what can safely be removed.
