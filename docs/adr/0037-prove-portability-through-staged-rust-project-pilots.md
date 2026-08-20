# Prove portability through staged Rust-project pilots

## Context and motivation

Dogfooding Worker Orchestration on its own control plane can reward assumptions
that only hold in this repository. The Product Owner selected an external pilot
drawn from their real Rust projects and asked Sol to choose several candidates.
The projects differ in cleanliness, executable contracts and effect risk, so a
single “best-looking” demo would not prove the same things as a staged ladder.

Read-only inspection found one clean contract-rich repository, one valuable
dirty-worktree case, one privileged network/effect case and one repository
without a committed baseline. This supports progressive evidence without
requiring a dangerous project to be first.

## Decision

Use this ordered external-pilot ladder:

1. **Battleship:** first external pilot, one narrow CPU-only Work Packet under
   existing deterministic/property contracts. GPU and expensive solver gates
   are excluded until resource evidence exists.
2. **Entropy:** second, after immutable dirty-source capture is proven. It tests
   preservation of substantial untracked user work and agent-native contracts.
3. **Netstead:** third, only after Execution Cell, secret and external-effect
   controls pass. Begin with read-only or a contract/property slice that cannot
   touch live VPN/network state.
4. **vtnctl-contol:** reserve until the Product Owner creates or explicitly
   approves a trustworthy initial source baseline; the orchestrator does not
   invent the first commit.

Each pilot keeps one frozen Product Baseline and Quality Contract and has an
explicit stop condition. A later project may move earlier only when its entry
condition is satisfied and the change is recorded; the ladder is evidence
sequencing, not a permanent ranking of projects.

“One narrow Work Packet” names the user-approved task boundary, not necessarily
one opaque model attempt. A paired mechanism or architecture comparison may use
two predeclared arms inside that same task, unchanged Quality Contract, source
epoch and blast radius. If the Product Owner authorizes only one arm or a safe
pair cannot be constructed, target-project generality ends the MVP review as
`defer` with no promotion claim; it is not manufactured from dogfood or an
unpaired success.

## Expected result

The first pilot should demonstrate transferable value with low effect risk and
strong author-independent acceptance. The following pilots then expose dirty
state, context boundaries, safety friction and privileged-effect behavior in a
controlled order. Product claims become less vulnerable to self-test bias while
failures identify the exact capability that must mature next.

## Consequences

The first external result is intentionally narrow and may not showcase every
feature. Project state can invalidate a candidate: Entropy and Netstead are not
silently cleaned, and vtnctl-contol remains blocked without a user-owned
baseline. No pilot authorizes broad repository refactoring, production effects
or relaxation of the unchanged quality floor. Multiple comparison arms never
expand the accepted task or target-repository authority.
