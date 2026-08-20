# Opus challenge — Worker Orchestration economics and executable plan

**Date:** 2026-08-08
**Status:** Sol-adjudicated; all ten findings accepted in substance and applied
**Route:** candidate-visible Delegate Opus `CHALLENGE`, exact
`claude-opus-5`, Claude.ai Max subscription, read-only repository, no web, no
fan-out, no subagents, Sol final authority
**Delegation:** `53c3ef99-2db4-4d6b-9893-4debfadef71b`

## Frozen candidate and rubric

Opus received the then-current versions of ADR-0027, ADR-0028, the technical
specification, the executable plan, and the product specification. The brief
treated Sol authority, the baseline material-work quality loop, local-first
Evidence Archive, GEPA, RTK, Ponytail, conditional Graphify, and value-gated
Rust convergence as fixed accepted intent.

The challenge was bounded to implementation-changing defects in:

- Quality Contract gaming;
- lifecycle-cost and marginal-value attribution;
- executable slice dependencies;
- MVP versus full-product consistency;
- local-first future-tenancy seams;
- release expiry, maintenance, and Sol review capacity.

## Sol adjudication

| # | Opus finding | Sol verdict | Integrated correction |
| --- | --- | --- | --- |
| 1 | A frozen Quality Contract could still be made weaker before freezing, letting a cheap arm win | **Accepted** | Contract now derives from Plan + Task Family floor; all comparison arms share one digest; relaxation is typed, yields `UNKNOWN`, and cannot support promotion |
| 2 | S01 depended on a combined E7 whose routing half required later real Worker paths, creating a cycle | **Accepted** | E7 split into E7a manual Sol handoff before S01 and E7b real all-arm slice routing after S03; E0 removed from S01's scripted-route dependencies |
| 3 | Undefined `material` allowed quality-floor bypass, while S02 used a scripted Critic on real code | **Accepted** | Material Work is now exact; S02 is a disposable `fixture_only/critique_substituted` path that cannot integrate, publish, cause effects, or support promotion; S03 is the first material product path |
| 4 | Escaped defects lacked an observation window and Sol labeled its own subjective treatment | **Accepted** | Outcome Records now have provisional/closed windows and late-defect links; adjudication records blinded/randomized/unblinded mode; provisional or unblinded subjective evidence cannot alone promote |
| 5 | `total lifecycle cost` was a vector but prose used it as a scalar ratio | **Accepted** | Objective is lowest non-dominated lifecycle cost under floors; Rust emits `dominates`, `dominated`, `unknown`, or `sol_trade`; unknown axes cannot be treated as zero and trade-offs name a decisive dimension |
| 6 | Technical, executable, and product MVP exits disagreed on concurrency, E8/E9, and Cell tiers | **Accepted** | One-Worker dominance is a valid S10 result; H1 requires E0–E6, E7a/E7b, E8/E9; product copy states that MVP proves one Cell tier and real tier selection starts after a second promotion |
| 7 | Evidence namespace did not carry an authorization subject or stable encryption-era digest semantics | **Accepted with refinement** | Every store operation takes an AccessContext; logical digest is over canonical cleartext, while encrypted/keyed storage identity is a physical transform that must preserve the logical digest |
| 8 | A promoted policy dependency could make project deletion impossible forever | **Accepted with refinement** | Refusal receipt names a resolution: close run, retire/rollback/re-derive policy, or retain a provenance tombstone while claims become stale; delete-after-resolution is an executable E8 fixture |
| 9 | Release-expired value evidence had no live stale behavior or bounded terminal choices | **Accepted** | Each value record declares stale behavior; expiry ends in revalidate, pin still-proven prior release, or retire; identity/billing/safety/capability staleness always fails closed; repeated revalidation cost can retire a mechanism |
| 10 | Sol adjudication was a cost metric but not a route/scheduler capacity constraint | **Accepted** | Route feasibility and scheduler now model adjudication demand/backlog/backpressure and Epoch pressure; immutable batching may save setup but preserves one Sol verdict per material artifact/finding |

## Resulting judgment

The initial candidate was not implementation-ready because S01 was not
grabbable and the economic gate could reward cheaper work under a weaker or
prematurely observed outcome. After integration, the architecture retains all
accepted product mechanisms but makes their contracts falsifiable:

- quality cannot be relaxed to manufacture savings;
- the first real Worker proof cannot leak into product acceptance before a real
  heterogeneous Critic exists;
- an economic result can be honestly incomparable rather than forced into one
  score;
- local-first storage now contains the minimum authorization, identity, and
  deletion seams needed for future team growth;
- Sol's scarce acceptance capacity is scheduled instead of assumed infinite.

Opus did not propose any evidence-backed reason to defer GEPA, RTK, Ponytail,
or conditional Graphify. They remain scoped MVP evidence mechanisms, each with
its own Marginal Value Gate.

## Verification boundary

This challenge is model evidence, not deterministic verification. Sol must
still check cross-document consistency, local links, Markdown structure, and
the repository gate after the final edits. Runtime claims remain hypotheses
until E0–E9 and S01–S10 produce executable evidence.
