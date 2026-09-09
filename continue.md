# Current handoff — Scalens

**Checkpoint: 2026-09-09, release preparation.** The prior bounded wave is
integrated. Git lineage and documentation are reconciled; an Opus/xhigh packet
is repairing Root-reproduced storage release defects before the final gate.
The accumulated in-flight handoff that
used to live here is preserved verbatim in
[wave handoff history](docs/audits/scalens-wave-handoff-history-20260909.md);
every operational instruction in that archive is obsolete.

Read this file for the current state, then
[the release status](docs/product/scalens-release-status-20260909.md) for what
"production-ready local release" does and does not mean today.

## Repository and preservation state

- Canonical repository and skill are Scalens. The `delegate-to-opus`
  compatibility symlink, stable state paths and MCP identifiers stay unchanged.
- All 41 main-repository worktrees remain readable and all originally retained
  additional worktrees are preserved. No Git history or index reset, no worktree
  deletion, no remote effect. There is no configured remote.
- Local commit and integration are Root's, and the user has authorized Root to
  perform them. The earlier "no primary commit" wording was a prior-wave scope,
  not a permanent prohibition. Workers still never commit, merge or push.
- Runtime learning state, jobs and receipts live outside Git and are not
  committed.

## What runs today

One Rust release binary,
`apps/session-command-center-preview/target/release/scalens`, with `orch` as a
compatibility alias of the same implementation. Executable surfaces:
`learning`, `brief`, `route`, `critic`, `checkpoint`, `source`, `storage`,
`storage cells`, `worker luna|opencode|deepseek`, `credential`, `profiles`,
`validate`, `receipt`, `activate`, `doctor`, `p00`, `opus mcp|failures|review-failure`.

- Route and effort: exact `claude-opus-5` at `high` for substantive work and
  `xhigh` for financial, recovery and complex code. `max` is never automatic and
  needs an explicit user request. Cheap objectively checkable work runs on
  qualified Luna/max, read-only or exact-cell isolated write.
- Phases: `route select` → `learning prepare` → understanding turn →
  `learning accept-understanding` → execution in the same sealed envelope →
  Root checks plus independent review when warranted → `learning settle`.
- Beta Flash production dispatch stays disabled. The manifest entry
  `dsh-flash-beta-native` keeps `selectionEnabled: false` pending a clean pinned
  Harness artifact and exact beta overlay digest, so cheap work lands on Luna.
  Administrative admission ends 2026-09-09T21:00Z and is not extended silently.
  The user-authorized price parity with V4 is a provisional operating
  assumption, never a V4 substitution.
- Retired identities: Ox Alpha and the whole `deepseek-v4-` generation are out of
  the active catalog. Their receipts and ledger records stay readable through the
  manifest's `retiredRouteEvidence` and `Route::parse_historical`, and
  `routing::retired_model_identity` refuses any new dispatch that names them.

## Storage lifecycle (integrated)

Opus job cache admission and DSH/Luna cell admission are both integrated and
covered by the repository gate.

- Budgets are admission checkpoints: 8 GiB per project within each relevant
  Opus state or cell store, 12 GiB shared-volume reserve and 1 GiB next-job
  headroom. They are neither a global host cache cap nor a continuous quota.
- Store-owned `.orch-cells/<cell-name>` holds the activity lease and lifecycle
  record outside Worker-writable paths. Schema 2 binds the actual filesystem
  incarnation, so a replaced same-path cell, symlinked anchor, unknown owner or
  unreadable subtree confers no deletion authority.
- Dispatch leases are exclusive per cell: a same-cell concurrent run is refused,
  and collection re-checks state under the actual lease.
- A proven-empty build surface is marked only after ownership is recorded, the
  target directory itself is preserved for reopen and rebuild, and an unmanaged
  dispatch invalidates prior terminal eligibility while preserving usage.
- An unreadable size blocks admission on its own, independently of the cache
  class: unmeasured is never read as zero. `plan` and `enforce` print the
  accounting and exit 3 when blocked.

## Validation

- Root's final wave gate `/tmp/scalens-wave-final-gate4.log` passed: 390 Rust
  tests, Clippy, release build, activation and 77 XML eval definitions. The XML
  check validates definitions, not model behavior.
- A separate release preflight is recorded by Root in
  `/tmp/scalens-release-preflight.log`. Gate logs are Root-owned evidence; a path
  quoted here is not a reading grant for a Worker.
- Always quote fresh gate output. Do not copy these numbers into a later
  completion claim after changing code.
- Model evidence stays separate from gate evidence. The shared-meaning practice
  is integrated in the main and Worker skills and uses only existing receipt
  fields plus `prep-controls-v2`. On its last prediction packet Luna/max was
  accepted and Opus/high was stopped after one rebrief that gave correct numbers
  but narrowed the semantic oracle. The instructional refinement written from
  that observation has no later live success to cite. Details:
  [shared meaning](docs/product/scalens-shared-meaning-20260909.md) and
  [improvement status](docs/product/scalens-improvement-status-20260909.md).
- Documentation packet `scalens-release-docs-20260909` (Opus/high, isolated
  worktree) produced the current documentation reconciliation and
  [the drift inventory](docs/audits/scalens-documentation-drift-20260909.md).
  Root runs the full Cargo suite, host checks and integration for it.

## Remaining limitations, with the action each needs

| Limitation | Real state | Next action, Root-owned |
| --- | --- | --- |
| Fresh GUI session and tool refresh | Unverified: CUA app access was denied. Do not bypass the denial or claim a restart happened | Ask the user to restart `/Applications/ChatGPT.app`, then re-check tools and skills |
| Beta Flash production route | Disabled, `selectionEnabled: false`, dirty Harness observation is not qualification | Produce a clean pinned Harness artifact and overlay digest, or let the admission window lapse |
| D and G unknown-cause investigations | Open history, not closed defects; `scalens opus failures` lists the durable backlog | Close only with a matching `verified_prevention` review |
| Full release gate for the current documentation change | Not run inside this prose packet by design | Run `./scripts/check.sh` plus `scalens activate --check` from the primary checkout |
| Session Manager, H00/H1, Git automation, GEPA promotion | Roadmap. Local bounded jobs and prepared calls grant no broader authority | Separate explicit user authorization per scope |

Overnight automation is off. Proving delegation ROI is not a completion
requirement: observed attempts, tokens, time and costs keep being recorded so the
user can decide, and unknown stays `unknown` rather than zero.

## Next safe action

1. Review the documentation reconciliation and the drift inventory.
2. Run the full gate and activation check from the primary checkout.
3. Integrate locally as Root, keeping every worktree and provenance intact.
4. Handle the desktop refresh with the user, since app access is denied here.
