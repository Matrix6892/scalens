# Version material goal changes as Intent Amendments

## Context and motivation

Product goals legitimately change during discovery and implementation. If an
agent silently edits the current plan, prior decisions, tests and work can
remain attached to an intent that no longer exists. If every change restarts
the whole project, useful evidence and completed work are discarded. The user
accepted an explicit change mechanism that preserves both evolution and
traceability.

## Decision

An accepted Product Alignment is immutable. A material goal change creates a
versioned **Intent Amendment** containing:

- the prior alignment identity and motivation for change;
- changed useful outcome, proposed/non-proposed behavior, plausibility chain,
  `OURS / NOT OURS` scenarios, scope or product promises;
- affected plans, slices, contracts, evidence and external effects;
- work that remains valid, becomes waste or requires compensation;
- cost/timeline consequences and unresolved Understanding/Terminology Debt;
- a new plain-language Decision Card when the changed boundary is
  consequential, deliberate Product Owner recognition handshake, external
  receipt and next alignment identity.

Minor wording that does not change scenarios, acceptance, authority, risk or
effects may remain a non-semantic correction with provenance. Rust checks
identity and invalidation mechanically; Sol owns impact analysis; only the
Product Owner accepts a material amendment.

## Expected result

The product can evolve without pretending that the original goal was always
different. Valid work and evidence remain reusable, invalid assumptions are
made explicit, and Workers never continue under a mixture of old and new
instructions.

## Consequences

In-flight Work Packets affected by an amendment stop, rebaseline or replan;
unaffected slices may continue when their digests and contracts remain valid.
Published effects may require compensating operations rather than history
erasure. Amendment overhead is reserved for semantic change, not cosmetic edit
churn.
