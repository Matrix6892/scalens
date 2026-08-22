# Make the MVP a session-aware local application

## Context and motivation

The Product Owner chose the full local-application option and named a missing
product problem: one project folder may accumulate 50–60 sessions across
separate lines of thought and agent systems. The user does not reliably track
which session contains a valuable decision, unfinished work or the live child
of another session. A plain chat interface, folder filter or list of transcript
titles would preserve that fragmentation. Loading every transcript into the
next model would also defeat the fresh-context advantage.

Open-source products already prove useful parts of this experience: ACP
standardizes a portable session lifecycle; Codex and OpenCode expose native
session APIs; CatheadOwl/session-manager and Goose contain reusable Rust seams;
Agent Deck and Nimbalyst demonstrate fleet, attention, archive, search and
workstream interaction patterns. None owns Product Alignment, Sol authority,
closure knowledge, Work Packets, effects or dependent deletion as one coherent
contract.

## Decision

The Worker Orchestration MVP is a self-contained, single-user local
application, not only a skill or textual report. Its primary project view can
launch, observe, search, resume, fork, close, archive and safely delete sessions
across supported harnesses.

The Rust control plane owns the normalized hierarchy
`Project → Workstream/Intent → Run → Session → Job/Artifact`, typed lineage and
dependency edges, attention signals and a project memory view. One active
Supervisor/Command session may launch and observe children, but it operates
under the exclusive Sol authority lease; it is not a second orchestrator.

Legacy discovery does not invent missing semantics. A newly imported session
may begin with `workstream = unassigned` and `closure = missing`; a proposed
grouping is a review candidate, not an intent merge or accepted project memory.
The user may accept a grouping directly or ask Sol for a visibly costed
semantic pass. An unreviewed session may leave the active view only while
quiescent, remains `knowledge_unknown`, and is not deletion-eligible.

Execution state and preservation state are separate. A material session is one
whose continuation or deletion may affect an accepted decision, unresolved
obligation, active job, artifact, worktree or external effect. Every completed
or abandoned material session produces a Sol-reviewed Session Closure Receipt
containing decisions, unresolved work, artifacts and next action. Accepted
artifacts and closure summaries enter new contexts selectively; raw transcripts
remain immutable and are loaded only by explicit provenance-bound retrieval.
At the time of this ADR, whether archive copied their bytes into the local
Evidence Store or retained a provider reference remained an Open Product
Decision. The accepted Preview decision later selected an immutable local
raw-transcript snapshot with digest, visible size, export and cleanup; the
provider transcript is never edited.

Archive is the recoverable default for registry state and accepted project
memory. It never hides a live job: the job is stopped through a proven action
or remains visible in attention until completion. `forget_from_registry`,
`move_to_system_trash` and `provider_delete` are distinct operations.
Destructive execution is blocked until no job or process is live and a
Rust-owned plan exposes the complete native descendant, worktree, effect and
recorded sole-knowledge-owner cascade plus expected residual state. Missing
Closure Receipt or unread raw content is `knowledge_unknown`, never “nothing
will be lost”, and blocks provider deletion. A durable receipt records the
effective adapter behavior. Direct recursive provider deletion and in-place
transcript mutation are forbidden.

ACP is the preferred common lifecycle adapter when exact conformance is proven;
Codex app-server and OpenCode native APIs are first-class adapters; file/parser
fallbacks remain capability-gated. Cross-provider discovery/search does not
imply mutation parity: every resume/fork/archive/delete operation is enabled
only after exact adapter conformance and otherwise remains visibly unsupported.
The canonical registry and policy never move into an adapter. The presentation
seam remains replaceable; Rust-only is the default implementation constraint,
and any non-Rust UI requires explicit Product Owner approval.

## Expected result

A user can return to one project with dozens of sessions and quickly see what
is active, what needs attention, which thoughts belong together, what decision
survived, what remains unresolved and which session is safe to archive. Fresh
agents receive relevant project truth without inheriting the whole chat corpus.
Lost decisions, duplicated work, orphaned processes and accidental cascade
deletion should decrease while the user no longer has to manually police every
agent conversation.

## Consequences

The MVP is larger than a command-only orchestration kernel. It must include a
local application shell, cross-harness session adapters, embedded search,
lifecycle reconciliation and archive/delete safety before broad Worker
automation. Native provider semantics will not be perfectly uniform; unsupported
operations remain visible rather than emulated destructively.

The product pays for schema migration, transcript indexing, parser drift,
attention UX and storage. Semantic vector search, cloud sync, team roles and a
universal raw-transcript editor are not implied. Code reuse is pinned,
licensed, tested and kept behind Rust-owned contracts.
Raw-history ownership and required Hermes/Pi/Claude mutation depth were
subsequently closed by the accepted Preview decisions. No implementation
adapter may silently reopen or expand them.
