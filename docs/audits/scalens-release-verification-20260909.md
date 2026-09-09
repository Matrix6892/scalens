# Scalens release verification — 2026-09-09

Scope: the current single-user local Rust runtime and its operator documentation.
Root owns the acceptance below. This does not qualify a fresh desktop session,
the disabled beta Flash route or the broader H00/H1 roadmap.

| Finding | Accepted repair or clarification | Evidence |
| --- | --- | --- |
| Failed marker initialization published running ownership and lost prior usage | Initialize only proven-empty surfaces before publishing the record; roll back only markers created by this call, preserving prior record bytes or absence | Root reproduced both absent and terminal cases, including partial initialization and the next start; public `cell_release_recovery` regressions |
| An unreadable subtree aborted the store's diagnostic plan | Return a named unknown entry; block admission and cleanup while preserving all payload | Root tested an unreadable scratch path beside an independently prunable target |
| Eviction erased discovery of a managed cache with a nonstandard name | Preserve its existing exact marker during cleanup; marker-only legacy content still does not confer ownership | Root tested cleanup, new payload accounting and rejected legacy adoption together |
| Corrupt durable-job errors did not identify the failing file | Shared reader reports the exact local path and still refuses work without rewriting the record | Root malformed UUID-record check; public tests exercise storage, get and start consumers |
| Activity sometimes remained locked immediately after guard drop in the parallel suite | Explicitly unlock the lease when its guard drops, preserving the stable lock inode | A controlled fork reproduced a child-held descriptor extending the lease; the persistent `cell_activity_release` regression now passes |
| A fallible identity read followed marker creation outside rollback | Root moved the identity read before initialization | Source review of every fallible step before record publication; unchanged recovery checks remain green |
| Tool descriptions still implied automatic max and correction on session reuse | MCP schema descriptions now match explicit effort and phase behavior | Existing prepared-phase tests and fresh MCP tools/list verification at release |
| Independent store budgets read like one global host quota | Operator docs now describe separate per-project state/store accounting and observed volume reserve | Rust storage consumer review; no budget or route was changed |
| Understanding source fingerprint read like complete filesystem immutability | Skill and status identify tracked/nonignored source coverage and excluded ignored build/scratch files | `opus/worktree.rs` and prepared-phase consumer review |

Root's frozen storage oracle first produced five failures on the old code. After
integration all five pass. The separate activity oracle also went red then green.
Those checks live outside Worker writable surfaces; the repository adds seven
Opus-authored public recovery tests and one Root-authored activity test. Worker
self-review and manually written fixture markers are not sole acceptance evidence.

The first full release gate exposed the activity timing failure. An isolated
repeat alone passed, but Root did not close it on that basis: the controlled
fork reproduction distinguished the mechanism before the guard was repaired.
Final complete gate evidence is recorded in [the handoff](../../continue.md).

Three bounded Opus packets were used: documentation/high, readiness/xhigh and
storage repair/xhigh. Understanding and execution stayed separate; one rebrief
each was needed for documentation and readiness, none for the storage repair.
No effort was raised to max. The documentation draft required Root corrections,
including a fabricated three-lesson cap and an unauthorized Python probe. The
probe is not part of the repository or Root verification. Feedback preserves
that failure; a prompt prohibition is not an interpreter sandbox restriction.

Git reconciliation and retained worktrees are described in
[the Git audit](scalens-git-reconciliation-20260909.md). Historical handoff bytes
were compared against snapshot `1cb31869b5c5e75a8985be4c6454f225be04a2bd`.
Root's Rust link scan checks local inline Markdown targets; it does not verify
external URL availability or the semantics of every historical statement.

Local durable evidence and logs are retained at
`/Users/mshkurat/.codex/state/orch/scalens-release-20260909` and the prior wave's
state directory. Usage, cache tokens, duration and local list-price estimates
remain separate from API charges and unmeasured subscription consumption.
