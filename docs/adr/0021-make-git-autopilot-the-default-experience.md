# Make Git Autopilot the default product experience

## Context and motivation

Worker Orchestration should be usable by a product manager, lawyer, designer,
or other non-technical white-coding user. Asking that person whether to stash,
rebase, merge, reset, delete a worktree, or resolve a textual conflict transfers
the orchestration problem back to them. Requiring the same user to approve every
commit, push, pull request, merge, or ordinary deployment would preserve the
appearance of control while turning the product in the wrong direction: the
strong model can make and verify those engineering decisions more reliably than
the primary user segment. The desired experience is therefore autonomous Git
and publication management with visible authority, durable evidence, and a
real undo path—not either unlimited hidden power or a confirmation dialog for
every command.

## Decision

**Git Autopilot** is the default Worker Orchestration experience. Deterministic
Rust handles snapshots, refs, patches, exact identities, merge simulation,
queue ordering, effect preconditions, checkpoints, compensation, and checks.
Sol handles semantic conflict, commit meaning, publication intent, and repair.
The user is not asked to choose Git commands, branch strategy, merge order,
cleanup mechanics, remote mechanics, or recovery steps.

Autopilot begins from the immutable Run Baseline, integrates accepted Change
Artifacts in the run-owned Integration Queue, automatically replays and
revalidates against an explicitly selected later source state when safe, and
produces one provenance-complete green Integration Candidate. A mechanical
conflict enters bounded repair. Only an unresolved difference in product
meaning, unavailable authority, or genuinely irreversible consequence becomes
a user-facing question, expressed in product language rather than Git
terminology.

Every project has one versioned, visible **Autopilot Authority Profile**. The
default profile authorizes the trusted Sol/Rust control plane—not a Worker—to
perform ordinary checkout, branch, commit, revert, push, pull-request
creation/update, check-governed merge, and a deployment for which the adapter
can prove an exact target, health gate, and compensation operation. This is a
declared product default rather than hidden authority, and it does not require
per-action technical confirmation. An expert may opt into a manual or
review-first profile as a secondary mode.

Every external effect is target-bound and artifact-bound, uses deterministic
preconditions and an idempotency key, emits progress and a durable receipt, and
records the compensating operation before execution. Unpublished changes may
be undone by moving only run-owned refs. Published commits are undone through
new revert history; a pull request can be closed or superseded; a merge is
compensated by a checked revert; a disposable preview is removed by exact
deployment identity; and a promoted deployment is allowed only when it can be
rolled back to its recorded prior deployment. The product reports any residual consequence, such
as notifications that cannot be unsent, rather than claiming that history was
erased. “Undo the last commit” resolves the dependent effect chain and executes
the safest valid compensation without asking the user to design it.

Autopilot never lets a Worker operate repository administration, credentials,
remotes, or deployment control. It does not directly overwrite a user-owned
dirty checkout. An effect with no proven compensation path, an account- or
billing-level change, a secret disclosure, a destructive production-data
operation, or another permanently forbidden invariant is refused or escalated
as a product decision; a model cannot label it reversible. Delegate Opus keeps
its stricter existing rule that bridge worktrees are never merged, pushed,
published, or cleaned automatically. This ADR governs the future separate
Worker Orchestration product only.

An advanced engineering view may expose branches, artifacts, receipts, and
manual controls, but it does not change the safe default or create a second
source of truth.

## Expected result

Non-technical users should receive coherent tested work without learning Git,
while engineers retain complete provenance and control when they want it.
Ordinary parallel-development mechanics cease to interrupt the user, and a
question from the system should signal a real product, destination, or
irreversible-consequence decision. Accepted work should normally reach its
configured branch, pull request, and compensable preview or deployment without another
round of technical babysitting, while a plain-language undo request remains
actionable.

## Consequences

Autopilot requires more controller logic, Sol attention for semantic repairs,
retained candidates, remote adapters, effect ledgers, compensation testing,
and reconciliation with source changes. Reversal of an external effect often
adds history instead of deleting it, and some observers may already have seen
the original effect. A deployment target without a verified deletion or rollback contract
cannot receive the default autonomous promise. The product must also protect
against a valid but stale decision by checking the remote ref, pull-request
state, deployment state, and authority profile immediately before execution.

The default optimizes the primary non-technical user experience and therefore
accepts more trusted-control-plane complexity and Sol responsibility. Advanced
engineers retain full receipts and an opt-out profile, but manual confirmation
is not allowed to become the primary workflow merely because it is simpler to
implement.
