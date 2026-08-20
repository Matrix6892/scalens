# Intent Amendment 0002 — Session-aware local product and delivery sequence

**Status:** candidate; the three decisions are contentfully chosen. The two
integrated consequences that remained Understanding Debt are accepted by the
2026-08-16 Preview decisions (see addendum below); external recognition
remains the unchanged external step
**Date:** 2026-08-09
**From:** accepted Product Alignment v2 plus Intent Amendment 0001
**To:** Product Alignment candidate v3
**Implementation authority:** none; planning-only remains active

## Motivation and preconditions

The previous alignment deliberately left three delivery boundaries open:
whether MVP was only a Sol conversation or a full local application, which
external project would prove portability, and whether Delegate Opus durable
jobs came before or after Worker Orchestration.

The Product Owner selected all three and added the missing product motivation.
One repository folder can contain 50–60 sessions across different agent
systems; thoughts jump between them, the user does not reliably track them and
valuable decisions or unfinished work can remain hidden. A textual result or a
flat chat list would therefore leave a central user problem unsolved.

The same reasoning strengthens sequencing. If the existing strong-planner
bridge loses observability when a client disconnects, the larger product begins
with an unreliable planning dependency. A real external Rust-project portfolio
is also required so the system does not learn only from its own architecture.

## Changed product behavior

Candidate v3 adds these promises:

1. **Full single-user local application in MVP.** It organizes
   `Project → Workstream/Intent → Run → Session → Job/Artifact`, attention,
   lineage, cross-harness discovery/search, closure, selective project memory
   and per-operation resume/fork/archive/delete only across proven adapters.
2. **Raw history is evidence, not default context.** Session Closure Receipts
   preserve accepted decisions, unresolved work and artifact links. Raw
   transcripts remain immutable and searchable/retrievable while the native
   source exists or after an accepted local snapshot; they are loaded only when
   needed.
3. **Archive and delete are different.** Archive is reversible default for
   registry and accepted project memory. Destructive actions reveal native
   descendants plus jobs, worktrees, effects, recorded knowledge and unknown
   raw-content risk before execution.
4. **External Rust pilot ladder.** Battleship is the first narrow CPU-only
   pilot; Entropy follows after dirty-source capture proof; Netstead follows
   after effect containment; vtnctl-contol is reserve after a user-owned
   baseline.
5. **Delegate Opus hardening first.** Durable ID/status/progress/heartbeat/log/
   result/cancel/reconnect and liveness policy are completed before S00/Worker
   runtime. Full Rust rewrite remains value-gated.

## Preserved behavior

- Sol remains sole planner, semantic adjudicator, integrator and policy
  promoter. A Supervisor Session is a view/launcher under the same lease, not a
  second authority.
- Product Alignment and plain-language recognition still precede technical
  planning; generic assent still cannot authorize material work.
- Workers remain fresh, bounded, isolated and credential-free. Tests,
  heterogeneous criticism and Sol adjudication remain mandatory.
- Quality floors, Marginal Value Gates, Git/effect receipts, local-first
  evidence namespaces and reversible learning remain unchanged.
- Current Delegate Opus exact Opus 5, Claude.ai Max, billing, quota, sandbox,
  worktree and no-auto-integration invariants remain unchanged.

## Invalidated or moved planning

- The old command/text-only MVP possibility is rejected.
- The old post-MVP default placement of Delegate Opus durable hardening is
  invalidated; only optional Rust convergence remains post-MVP.
- S01 is no longer the first Worker Orchestration product slice. E3/H00 and
  E10/S00 precede it.
- “Pick the external pilot later” is replaced by a staged project ladder.
- Post-MVP “full graphical activity UI” becomes richer/reliable UI; a usable
  local project/session surface is already an MVP promise.

No runtime code or target project is changed by this amendment.

## Cost and timeline consequence

The MVP gains an earlier durable-bridge slice and a substantial session/app
slice: native/ACP adapters, embedded registry and full-text search, parser
drift handling, closure/project-memory receipts and destructive-action safety.
This delays first Worker coding compared with a command-only demo.

The expected return is lower lost quota, less duplicated exploration, faster
recovery of useful decisions, fewer orphaned sessions and a product that a
nontechnical user can actually operate. Reuse of ACP, CatheadOwl/session-manager
and Goose seams should reduce build cost; no non-Rust UI or large framework is
silently accepted.

## Plain-language Decision Card

**Useful outcome:** opening one project shows all important work and thought
lines, even when they live in dozens of agent sessions; the next agent starts
fresh without forgetting accepted truth.

**What will happen:** the MVP includes a local application that groups,
searches, resumes, closes and archives sessions, preserves decisions and warns
before a destructive cascade. Delegate Opus becomes reconnectable first, and
the first external proof is a small Battleship task.

**What will not happen:** sessions are not merged into one huge chat; all raw
history is not pushed into every prompt; a generic manager cannot accept work;
delete does not pass straight to Codex/OpenCode; Entropy/Netstead are not
touched before their entry gates; no full Rust rewrite is promised.

**Price if wrong:** the larger MVP can spend time on application/session
plumbing before the Worker loop proves value. The counter-risk of the rejected
option is a cheaper demo that still loses thoughts, sessions and long planner
results and forces the user to supervise tools manually.

**Cheapest sufficient next evidence:** Product Owner separately reacts to
three plain-language lenses: first import/project memory, archive/delete plus
raw-history ownership (closed by the accepted Preview decision), and the
price/scope of `H00 → S00 → Worker runtime`.
Recognition of one lens does not bind the others; one final digest receipt is
created only after all applicable lenses receive a contentful correction,
scenario/consequence choice or deliberate accepted unknown. A generic “yes”
does not bind the new alignment digest.

## Understanding Debt exposed by the integrated challenge

Two consequences were not fixed by choices 1C/2A/3A and therefore were
external Product Owner decisions. They are closed by the accepted Preview
decisions below:

1. whether archive copies immutable raw transcript bytes into the local
   Evidence Store or preserves only a provider reference with an explicit
   loss risk;
2. whether MVP lifecycle parity is required for Hermes/Pi/Claude or whether the first
   release may discover/search them while proving native resume/fork/archive/
   delete only for Codex/OpenCode and exposing every unsupported operation.

Before the accepted Preview decisions, candidate v3 could not promise full
raw-history preservation or universal cross-harness mutation. This did not
reopen the session-aware local application itself.

## Accepted Preview decisions (2026-08-16)

The two consequences listed in the previous section are now accepted: archive
creates an immutable local raw-transcript snapshot, and the Preview has no
OpenCode/Hermes/Pi/Claude adapter with a read-only surface.

- Current Preview sources are Codex and DeepSeek Harness only.
- No OpenCode/Hermes/Pi/Claude adapter in this Preview; future models and
  harnesses remain replaceable adapters.
- Archive creates an immutable local raw-transcript snapshot with digest,
  visible size, export and cleanup; the provider transcript is never edited.
- H00/Claude is deferred while unavailable: it blocks claiming complete S00 or
  MVP, but not the read-only E10/S00 Preview walking skeleton.
- Preview supports discover/read/search/lineage/state/open-source. Resume,
  fork, provider archive/delete and all provider mutations stay disabled unless
  independently proven later.
- Only registry archive/unarchive is executable in Preview; archive never
  starts/stops/resumes a process.
- Overnight DeepSeek automation is paused; manual bounded Harness work may be
  accepted separately.

## External decision provenance

In the current Codex task, the Product Owner answered:

- `1. C` and explained the 50–60-session pain, cross-session thoughts,
  supervisor/indexing and archive/delete need;
- `2. A` with an instruction to select several candidates from their projects;
- `3. A`, selecting early Delegate Opus hardening.

These are contentful choices, not assent: they select observable product and
delivery consequences and add a failure mode. They authorize this candidate
amendment and close the three individual Open Product Decisions. Because the
product's own handshake requires a holistic disconfirmation, the document does
not self-issue final candidate-v3 acceptance. That receipt remains external.

## Expected result

After implementation, users should be able to locate and continue the right
workstream among dozens of sessions, preserve project truth without context
bloat, and remove noise without losing live work or unique decisions. The
planning/challenge path should survive disconnect before Worker automation
depends on it, and external evidence should progress from a safe clean Rust
project to dirty and privileged cases.

## Linked evidence and decisions

- [Product Alignment candidate v3](worker-orchestration-product-alignment.md)
- [ADR-0036: session-aware local application](../adr/0036-make-the-mvp-a-session-aware-local-application.md)
- [ADR-0037: staged Rust-project pilots](../adr/0037-prove-portability-through-staged-rust-project-pilots.md)
- [ADR-0038: early Delegate Opus hardening](../adr/0038-harden-delegate-opus-before-worker-runtime.md)
- [Session management and pilot research](../research/session-management-and-pilot-selection-2026-08-09.md)
- [Candidate-v3 Opus challenge and Sol adjudication](../research/session-aware-candidate-v3-opus-challenge-2026-08-09.md)
- [Technical specification](../architecture/worker-orchestration-technical-spec.md)
- [Executable plan](../architecture/worker-orchestration-executable-plan.md)
