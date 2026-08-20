# Session management and external Rust pilot selection

**Status:** source-backed recommendation; product authority lives in Product
Alignment and ADRs
**Verified:** 2026-08-09 against the pinned upstream revisions named below
**Reader:** Sol or an implementation planner choosing the session-control seam
or the first external validation project
**Action after reading:** use the selected seams and pilot order as inputs to
the technical specification; rerun capability and license checks before code
reuse
**Retirement condition:** replace this snapshot only when an upstream protocol,
license, storage model or target-project state materially changes the decision

## Conclusion

There is no single open-source product that should become Worker
Orchestration's authority. There are, however, mature pieces that make a
from-scratch session manager unnecessary:

- use **ACP v2** as the preferred portable session lifecycle protocol where a
  harness implements it;
- use **Codex app-server** and **OpenCode's native session API** as first-class
  adapters rather than scraping their stores when native lifecycle operations
  are available;
- evaluate reuse of the MIT Rust parsing, provider and fork-tree modules from
  **CatheadOwl/session-manager** and the Apache-2.0 Rust/SQLite storage seams
  from **Goose**;
- borrow fleet, attention, archive and worktree interaction patterns from
  **Agent Deck**, and project/session/file/Kanban presentation patterns from
  **Nimbalyst**;
- do not adopt in-place transcript editing from **Memory Forge** as canonical
  memory, and do not reuse unlicensed **termem** code.

The resulting product is a thin Rust-owned project/session control plane over
replaceable protocols and parsers. It preserves Sol authority, product intent,
closure receipts, dependencies and external-effect state that generic chat
managers do not know.

For the external pilot, use a ladder rather than a single flattering demo:

1. **Battleship** first, with one narrow CPU-only Work Packet;
2. **Entropy** second, to prove safe capture of a materially dirty project;
3. **Netstead** third, only after effect containment is proven;
4. **vtnctl-contol** as a reserve after the user creates a trustworthy initial
   baseline.

No target repository was changed during this audit.

## Product problem exposed by 50–60 sessions

A folder is not one conversation. A user may explore product intent, research,
implementation, review and recovery in dozens of Codex, Claude, Hermes, Pi or
OpenCode sessions. Titles and raw transcripts alone do not answer:

- which sessions pursue the same intent;
- which result superseded another;
- which session is waiting, stale, blocked or complete;
- where a decision or unfinished obligation moved;
- whether a new session duplicates active work;
- whether archive or deletion would discard a child, worktree, running job,
  effect receipt or the only copy of useful reasoning.

Loading all transcripts into a new model context is not a solution. It destroys
the fresh-context advantage, raises cost and makes old speculation compete with
accepted truth. The control plane therefore needs two distinct things:

1. a **session registry and lifecycle manager** for discovery, execution and
   preservation;
2. a **project memory view** made of accepted intent, decisions, closure
   receipts, unresolved work and artifact references, with raw transcript
   retrieval only on demand.

## Required semantic model

The normalized hierarchy is:

```text
Project → Workstream / Intent → Run → Session → Job / Artifact
```

- A **Project** is the product and repository namespace, not merely a path.
- A **Workstream / Intent** is a stable thread of purpose. A session has one
  primary workstream and may have typed links to others.
- A **Run** applies one accepted plan or bounded investigation to a source
  epoch.
- A **Session** is one conversation/runtime context in one harness.
- A **Job** is durable work that may outlive the client connection.

Typed edges include `parent_of`, `fork_of`, `depends_on`, `supersedes` and
`related_to`. Titles and group names remain user-facing labels, never machine
identity.

Execution state and preservation state are separate. A completed session can
remain open because its decisions were not handed off; an interrupted session
can be archived after its useful state is extracted.

```text
execution: queued | running | waiting | blocked | completed | failed | interrupted
preservation: open | resolved | archived | deletion_eligible | deleted
```

`stale`, `duplicate_intent`, `needs_attention` and `orphaned` are derived
signals, not terminal states that hide the underlying facts.

## Open-source comparison

### ACP v2 — preferred portable lifecycle seam

The Apache-2.0 Agent Client Protocol now supplies a Rust schema/SDK and stable
session operations. At pinned revision
[`1fc9d6c`](https://github.com/agentclientprotocol/agent-client-protocol/tree/1fc9d6ce50263b08e8d52847138ec249209b06f2),
`session/list` discovers sessions with `cwd` filtering and cursor pagination;
`session/resume` can replay history on request; `session/close` cancels active
work and frees resources; `session/delete` is capability-negotiated; usage
updates can report context and cumulative cost. Forking remains capability
dependent.

**Adopt:** the official Rust types, initialization/capability negotiation and
common lifecycle surface where the exact harness proves conformance.

**Do not treat as canonical storage:** ACP deliberately leaves soft versus hard
delete, deletion of active sessions and post-delete resume behavior partly to
the Agent. It has no Workstream, accepted-intent, worktree, effect, closure or
dependency semantics. The Rust registry must wrap, not surrender to, it.

Sources: [session list](https://github.com/agentclientprotocol/agent-client-protocol/blob/1fc9d6ce50263b08e8d52847138ec249209b06f2/docs/protocol/v2/session-list.mdx),
[session setup/resume/close](https://github.com/agentclientprotocol/agent-client-protocol/blob/1fc9d6ce50263b08e8d52847138ec249209b06f2/docs/protocol/v2/session-setup.mdx),
[session delete](https://github.com/agentclientprotocol/agent-client-protocol/blob/1fc9d6ce50263b08e8d52847138ec249209b06f2/docs/protocol/v2/session-delete.mdx),
[Rust schema](https://github.com/agentclientprotocol/agent-client-protocol/tree/1fc9d6ce50263b08e8d52847138ec249209b06f2/agent-client-protocol-schema).

### CatheadOwl/session-manager — best cross-provider Rust code candidate

The MIT project at pinned revision
[`ca74557`](https://github.com/CatheadOwl/session-manager/tree/ca74557de317638143846ce5fc43b9fd43f2a5c9)
already has a Rust provider registry and parsers for Claude, Codex, OpenCode,
Hermes and Pi, normalized session/message/token types, active/archived scans,
validated archive/restore/delete operations, provider-root checks, system-trash
deletion and synthetic Codex/Claude fixtures. Its fork tree combines explicit
provider ancestry with user-input hash-chain comparison when a provider lacks
parent IDs.

**Adopt after a compatibility spike:** provider parsing fixtures, normalized
read-only metadata/message shapes, fork-lineage test corpus, path-validation
and trash primitives. Preserve MIT attribution and pin exact source.

**Do not import unchanged as product core:** the complete app uses a
React/TypeScript Tauri frontend; its scan model treats provider files as truth;
and its delete check does not know our Workstreams, running jobs, worktrees,
effects, promoted decisions or cascade dependencies. Those checks belong to
the Rust control plane before any adapter mutation.

Sources: [Rust session manager](https://github.com/CatheadOwl/session-manager/tree/ca74557de317638143846ce5fc43b9fd43f2a5c9/src-tauri/src/session_manager),
[fork-tree implementation](https://github.com/CatheadOwl/session-manager/tree/ca74557de317638143846ce5fc43b9fd43f2a5c9/src-tauri/src/fork_tree),
[synthetic provider fixtures](https://github.com/CatheadOwl/session-manager/tree/ca74557de317638143846ce5fc43b9fd43f2a5c9/src-tauri/tests/fixtures).

### Goose — strongest embedded Rust registry reference

The Apache-2.0 Goose repository at pinned revision
[`064244e`](https://github.com/aaif-goose/goose/tree/064244e6bddf641876676f054a006b7da1da5182)
contains a Rust `SessionManager` backed by SQLite with pagination, chat-history
search, token/cost accounting, `project_id`, `parent_session_id`, `archived_at`,
schema migration and parent indexing.

**Adopt after extraction review:** schema migration, paging/search and usage
accounting patterns; reuse exact code only where Goose-specific conversation,
provider and recipe types can be cleanly separated.

**Do not adopt:** Goose's session object as our domain model. It does not own
Product Alignment, Workstreams, effect safety, closure receipts or the split
execution/preservation lifecycle.

Source: [session manager](https://github.com/aaif-goose/goose/blob/064244e6bddf641876676f054a006b7da1da5182/crates/goose/src/session/session_manager.rs).

### Codex app-server — authoritative Codex adapter

The official app-server surface supports `thread/list` with pagination,
`cwd`, `searchTerm`, archived, parent and ancestor filtering; `thread/read`,
resume, fork, status, archive and unarchive. `thread/delete` permanently deletes
the selected thread **and spawned descendants**. That native cascade is why the
control plane must show and validate a deletion plan before invoking the
adapter.

**Adopt:** version-generated protocol schemas, stdio transport and native
lifecycle/status operations. Use WebSocket only after its experimental status
changes or a bounded need proves value.

**Do not scrape when native calls suffice; do not pass delete through
directly.** The adapter returns capabilities and proposed effects to the Rust
session policy, which owns cascade preview and authorization.

Source: [official Codex app-server documentation](https://developers.openai.com/codex/app-server/).

### OpenCode — authoritative OpenCode adapter

The MIT OpenCode session implementation at pinned revision
[`38e10eb`](https://github.com/anomalyco/opencode/tree/38e10eb1408feb700021b8e8766fb0ab41bf84e2)
exposes project/workspace identity, `parentID`, global/project lists, children,
fork, archive, recursive removal and token/cost fields.

**Adopt:** a pinned native adapter behind our capability manifest. Keep native
fields in provenance while normalizing only the common product surface.

**Do not allow:** recursive native removal before Rust proves the complete
dependency/cascade plan.

Source: [OpenCode session implementation](https://github.com/anomalyco/opencode/blob/38e10eb1408feb700021b8e8766fb0ab41bf84e2/packages/opencode/src/session/session.ts).

### Agent Deck and Nimbalyst — interaction references, not authority

The MIT [Agent Deck](https://github.com/asheshgoplani/agent-deck/tree/4630080726ddf99885e1d3d190ffcd2e25d18683)
is the strongest fleet/lifecycle reference: running/waiting/done attention,
groups, global search, parent/conductor routing, archive/unarchive, fork,
worktrees, skills/MCP and cost views. Its useful distinction is that group
policy and parent linkage answer different questions. Its Go/tmux conductor
must not become a second orchestration authority or inherit our credential and
effect rules.

The MIT [Nimbalyst](https://github.com/nimbalyst/nimbalyst/tree/2e6237c8e8114eda32129f75df1b2a6b8aaf754c)
is the closest full-application reference: parallel sessions, search/resume,
Kanban, session↔file links, workstreams, worktrees and attention UX. It is a
large TypeScript/Electron product with cloud/mobile/team surface beyond MVP;
use interaction fixtures and screenshots as reference, not its runtime as the
control plane.

### Memory Forge and termem — valuable warnings and narrow ideas

The MIT Rust/Tauri [Memory Forge](https://github.com/voidcraft-dev/memory-forge-rs/tree/ccce79af2651b486affd6c3b9576adeebadb55f1)
shows that a local cross-provider desktop browser, archive, alias and resume
experience is practical. Its headline capability edits provider transcript
history in place. Worker Orchestration must not use that as canonical evidence:
raw history remains immutable. A future explicit fork/copy experiment may
derive corrected context while preserving original bytes and provenance.

[termem](https://github.com/leox255/termem) demonstrates fast local incremental
SQLite indexing by source file modification and message-content search across
Claude, Codex, OpenCode and Gemini, plus MCP recall that defaults to the current
directory. The repository declared no license when checked, so its code is not
reusable. The behavioral idea remains independently implementable or may be
revisited if a license appears.

## Recommended Rust seams

The MVP should own these small contracts rather than fork an entire manager:

```text
SessionSourceAdapter
  discover(project_locator, cursor) -> NativeSessionPage
  read(native_id, view) -> NativeSessionSnapshot
  capabilities() -> SessionCapabilityManifest
  create/resume/fork/close/archive/unarchive/delete(plan) -> NativeReceipt

SessionRegistry
  normalize identities and typed relationships
  persist execution/preservation states and liveness
  index titles, goals, decisions, closure summaries, artifacts and raw handles
  reconcile native state without granting adapters product authority

ProjectMemoryView
  return accepted decisions, unresolved work and selected summaries
  retrieve raw transcript snippets only on an explicit, provenance-bound query
```

Prefer ACP for a proven common operation, native protocol for stronger exact
semantics, and parser/file access only as a bounded compatibility fallback.
Every adapter declares which operation is `proven | unsupported | unknown`;
there is no silent fallback from a native mutation to file deletion.

Legacy discovery starts without invented semantics: `workstream = unassigned`,
`closure = missing`. A model may propose grouping, but the registry does not
promote it without Product Owner/Sol-owned semantic acceptance. Until reviewed,
the session carries `knowledge_unknown` and cannot be provider-deleted.

## Session closure, archive and deletion

Every session that claims completion produces a **Session Closure Receipt**:
goal, outcome, accepted decisions, rejected alternatives, unresolved work,
artifacts/effects, children/dependencies, next safe action and raw-transcript
handle. Sol verifies decision meaning; Rust verifies identity and references.

Archive is the safe default for registry state and accepted project memory. A
live job is stopped through a proven operation or remains visible in attention;
archive never hides it. A quiescent legacy session may leave the active view as
`closure_missing/knowledge_unknown`. Unarchive does not silently restart
processes.

The source comparison does not decide who owns raw bytes after archive. The
product must choose between an immutable local snapshot with disk/privacy cost
and a provider reference with availability risk. A handle alone cannot support
a provider-independent “raw history is preserved” promise.

Deletion is a separate difficult effect. Before an adapter call, Rust must:

1. stop or prove absence of running processes and jobs;
2. show descendants, forks, Workstreams, worktrees, artifacts, effects and
   session dependencies affected by the exact native cascade;
3. prove **recorded** accepted decisions and unresolved obligations have
   independent owners or are explicitly included in deletion, while treating
   missing closure/unread content as unknown rather than empty;
4. preview what is preserved, forgotten from the registry, moved to system
   trash or permanently erased;
5. require the appropriate authority and write a content-free durable deletion
   receipt after verification.

Provider-native `remove`, direct file trash and “forget from registry” are
different operations and must not share one ambiguous Delete button.

## Search, duplicate detection and context use

The embedded store should provide local full-text search over structured goals,
decisions, closure summaries, artifacts and transcript text. Semantic retrieval
is an optional later Mechanism Candidate, not required to make 60 sessions
usable. Search results always identify provider, project, workstream, lineage,
state and source.

Before launching a materially similar session, the app checks active and recent
Workstreams and offers `continue`, `fork` or `start distinct`. It warns; it does
not merge intents or block a clearly distinct run by title similarity.

New Sol/Worker contexts receive accepted artifact identities and the smallest
relevant closure summaries. Raw transcripts stay searchable/recoverable while
their native source exists or after an accepted local snapshot, but are never
inserted wholesale merely because they share a project folder.

## External Rust pilot ladder

### 1. Battleship — recommended first

Read-only inspection found a clean `main`, 137 Rust source files, a documented
architecture contract and dense deterministic/property/profile contract suites.
That makes outcome checks author-independent and avoids testing the control
plane only on itself.

**First packet:** one narrow CPU-only contract-preserving change. Exclude GPU,
large solver and expensive full-profile gates until resource evidence exists.

**What it proves:** fresh-context slicing, contract/test delivery and real
heterogeneous review on a clean external repository.

### 2. Entropy — dirty-worktree recovery

Entropy exposes Clean Architecture, PRD/TDD/property/integration material and a
substantial untracked working state. It is a stronger second pilot after the
first path is stable.

**Entry condition:** immutable dirty-source capture, provenance and non-writing
primary-workspace behavior already pass on a synthetic fixture.

**What it proves:** useful work can begin from user state without asking the
user to clean, commit or surrender unrelated changes.

### 3. Netstead — safety and external-effect boundary

Netstead has mature contracts and quality evidence but also a dirty feature
branch, local Hermes/output state, secrets and privileged network/VPN effects.

**Entry condition:** Execution Cell, secret redaction, effect typing and
compensation are already proven. Start read-only or with one property/contract
slice that cannot touch live VPN/network state.

**What it proves:** the system refuses or safely contains genuinely dangerous
work without turning ordinary engineering into permanent friction.

### 4. vtnctl-contol — reserve

The repository has Rust architecture and 26 Rust source files but no commit;
the entire tree is untracked.

**Entry condition:** the Product Owner creates or explicitly approves a
baseline/initial commit. The orchestrator must not invent that history.

**What it may later prove:** macOS/privileged-effect handling on a small but
operationally difficult project.

## Decision impact

This research supports three accepted choices:

- the MVP surface is a session-aware local application, not a chat command plus
  scattered provider histories;
- external usefulness is tested on a staged portfolio of the user's Rust
  projects, beginning with Battleship;
- Delegate Opus durable-job hardening precedes this runtime so the strong
  planning/challenge path is itself observable and recoverable.

It does not authorize implementation. Exact UI toolkit, storage crate and
adapter code-reuse boundaries remain bounded technical evidence decisions;
non-Rust application code requires explicit Product Owner approval.
