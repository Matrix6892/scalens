# Current: finish line F1–F6, 2026-09-23

Root in this session: Claude Opus 5.5 in Claude Code, by the user's choice.
Active plan: [finish line](docs/architecture/scalens-finish-line-20260922.md).
The user accepted F1–F6, deferred cycle composition E, and chose a
controller-run check recipe for F4 (the model still gets no Bash). Local
commits are approved; nothing is pushed.

Done and committed (each with a green `./scripts/check.sh`):

- `c1038c7` D1 durable invocation evidence (Opus 5.0 job + correction).
- `f6bd363` explicit `claude-opus-5-5`; `23aceee` Opus 5.5 is the default
  and routed Opus (job `e7642ca4…` ran on `claude-opus-5-5`, verified from
  `actual_models`). `claude-opus-5` stays explicit-only, not retired.
- `bcc8f62` wave documents archived to `docs/archive/2026-09-waves/` (Luna)
  and [worker trust ledger](docs/worker-trust-ledger.md).
- `61e189a` F3 shared 429 pause (`provider-cooldown.json`,
  `provider_cooldown_active`) and F3b sealed harness pin (prepared phases
  run `~/.local/share/claude/versions/<release>` when its SHA-256 equals the
  sealed `harness_commit`; `OPUS_BRIDGE_CLAUDE_PATH` is no longer needed).
  Gate: 598 Rust tests, 101 evals.

In flight:

- F4 controller self-check: Opus 5.5/xhigh job
  `6fa338cd-3922-42de-b084-53ae524ac1e3` (brief
  `~/.codex/tmp/workers/opus55-f4-selfcheck-task.md`). Retrieve this ID; never
  resubmit. Review its worktree diff, run the gate, commit.
- W4 docs: current Opus identity in README/DEVELOPMENT/LLM-INDEX, A/B Luna
  high vs GLM max in `~/.codex/tmp/workers/w4-*`. Hidden check:
  `docs/DEVELOPMENT.md` line 24 (dated history) must stay unchanged.

Next: F5 (manifest identities of cheap reviewers), F6 (three real tasks).
Open Root decisions from the 5.5 migration: route `qualificationEvidence` is
still from 5.0; the `/usage` regex expects "Opus 5 only"; the MCP process
inside a running client keeps the old binary until reconnected.

Worker data: experience store rows `w1-*`, `w2-*`, `w3-*`,
`opus55-route-migration-20260922`; summary in the ledger.

# Previous: reliable cycle implementation, 2026-09-22

The user explicitly requested implementation of the accepted
[reliable-cycle plan](docs/architecture/scalens-reliable-cycle-v1.md).
One Worker at a time, no fan-out. Root owns verification/integration/acceptance.
Initial baseline gate: 496 passed, 0 failed, 1 ignored, Clippy/release/
activation and 97 XML definitions GREEN, but shared Cargo target contamination
was later reproduced. The final gate must rebuild primary source; check.sh now
touches src/lib.rs before checks. Dirty preexisting work is preserved.
Inherited coordinator job fcc6c4f8-2b4b-40b6-9b29-4d8ddbad3540 actually failed on
1800-second timeout; its worktree is partial, not an accepted implementation.
Journal contention candidate is integrated: rebuilt baseline RED, fixed public
tests 4/4 and unit tests 3/3 GREEN. Understanding prompt now exposes the future
write scope while denying present writes: regression RED then suite 24/24 GREEN.
Early source-epoch admission patch reused from retained partial work: regression
RED then 5/5 GREEN. No final full gate or live canaries yet.
Slice A delivered and Root accepted: job e3e81d4b-cd75-4288-90e5-f5a4230b754c,
session e6c25e12-4bb7-4a0a-999a-d843c25711f7,
worktree ~/.codex/state/delegate-to-opus/worktrees/9354f964-0a71-4f87-8823-ea480d3fd152.
Six A paths integrated; the early epoch patch in jobs.rs is preserved. Root
consumer tests and all compatibility checks passed: 67 targeted tests. Fresh
full gate 511 passed, 0 failed, 1 ignored, Clippy/release/activation and 98 XML
definitions GREEN. A execution feedback recorded once:
d86cb847-cbd4-4148-bcef-57c2f543e7c9. Formal settlement is recorded:
83e5f8495bbe8efdef58618355e52cce62e9d2dc45562d1d894e6791a9f7d14a.
Usage includes three observed turns; final cumulative modelUsage cross-checks
the sum. B preparation preceded A settlement (Root ordering deviation retained
in the receipt); future cycle closure must prevent that manual ordering gap.
B is integrated and accepted after a one-line Root fix: unreadable existing
submission indexes refuse instead of authorizing fresh admission. Reserved
publication preserves ID/time/admission proof; ready/legacy missing jobs refuse.
Controlled ExecutionProvider and run_with_executor use the real owners.
111 targeted checks passed. Full Root gate: 526 passed, 0 failed, 1 ignored,
Clippy/release/activation and 99 XML definitions GREEN. A compiled mutant that
removed the index guard failed the independent behavioral assertion.
Root repaired its own temporary fixture race separately; no additional model
correction turn occurred. B execution job 77c47915-5ce8-4223-9f66-634454da03a7
is completed. Same-session 3 turn usage and cumulative session usage disagree;
retain raw cost-observations.json and unknown reconciliation.
B formal settlement: 58b6523f717651cebc3766118e86e95e2e52837e33a3eb63e08983011ab179f3.
B feedback recorded once: 28b694af-0d01-439e-b98c-14922d9fb519.
B SQLite experience: reliable-cycle-20260922-b-packet.
C is integrated and accepted without semantic rework or rebrief (Root formatting
only). Job 4d8391f3-1977-45bf-b14a-898807ba92a0 is completed. 79 targeted tests
and full gate 536 passed, 0 failed, 1 ignored; Clippy/release/activation and 100
XML definitions GREEN. Both independent controls were RED before repair; compiled
mutants removing epoch binding or edit-only enforcement each failed the expected
behavioral assertion. Private controls are now tests/opus_workplace_epoch_root.rs
and tests/opus_workplace_policy_root.rs. Scope: optional bound workplace/edit-only,
actual snapshot prerequisites and source race closure. Legacy behavior passes.
C settlement: 79c4a82d2ff12130137f489588af8b0770da31c9744d67669dc736fb99debc7a.
Feedback: 805d0e9d-248e-485f-8289-9fa9431c6534.
SQLite experience: reliable-cycle-20260922-c-packet. Two reported turn outputs
sum to 170224, cumulative session output is 179584; reconciliation stays unknown.
Astra is stopped at the user’s explicit request due to limits. User will
resume manually after adding capacity; do not create an automatic wakeup.
D1 contract (durable partial task output) is now frozen in the plan. Root's real
process UTF-8 control reproduced corruption, evidence d-delivery/utf8-red.log;
temporary source injection was restored exactly. D1 execution is RUNNING under job
7f4551b6-5551-43b3-b380-feee617bd5f8, timeout 7200 seconds. Preserve that ID.
Session c2cc36ec-d65e-4bd8-88d6-751b2b3c2c9c; worktree
~/.codex/state/delegate-to-opus/worktrees/254c09da-a7b6-481c-a8ea-9af93ef2fc14.
Understanding 6d431a34-4310-488f-8790-ada99128fc41 and single rebrief
d1cfa0e3-46bd-4853-9bc0-183efb27cc58 are completed. Root accepted receipt
3dde7be97555dee29c9c359377ea6b9b7f93c3c657d128a6da1d1c6d38d264b7.
Rebrief clarified Root’s inaccurate MiB label: preserve exactly 8,000,000 bytes,
sync every retained chunk before parsing and treat outcome publication failure
as a preserved post-output failure. One implementation correction remains.
Execution uses nine paths recorded in d-delivery/packet.json, no descendants or
Bash/build/test authority. No D1 changes are integrated or accepted.
On resume: retrieve that job; if running, keep its ID and wait. If delivered,
review exact scoped diff, baseline-compare before integration, run independent
stream/job controls (including real controller death), relevant mutants and full
gate, then settle/feedback/experience before the next packet.
Read d-delivery/resume-note.md and execution-request.json for exact dispatch.
The primary changed only in handoff/contracts after D1 snapshot creation; resume
must continue using its retained snapshot, not reprepare against primary.
Shared 429 and full cycle/acceptance/learning composition remain unimplemented.
Persistent MCP processes predate C's release: activation checks validate paths,
not loaded process bytes. Refresh and verify the actual process before final
canaries. No final real canary sequence has started.
Source-navigation and partial coordinator candidates remain retained evidence.
Artifacts: ~/.codex/tmp/scalens-reliability-20260922/.

## Historical evidence

Older waves and their then-current statements are preserved in
[handoff history](docs/audits/scalens-handoff-history-20260922.md). They do not
authorize a new launch or override the current state above.
