# Current: model adaptation and maintenance, 2026-09-30

Root retains the host-selected authority from `AGENTS.md`. This slice maintains
current Scalens and adds bounded model/effort candidates; H1 remains planning.
The user authorized the remaining backlog and a 15-day B01 retention period.
B04/B05 (icons/menu) were withdrawn on 2026-09-29 and remain withdrawn.

## Delivery and verification

The earlier implementation was delivered through
[PR #1](https://github.com/Matrix6892/scalens/pull/1), merged as `61b6498`.
This verified slice is committed locally on
`codex/maintenance-model-adaptation-20260930`; no new push, PR or merge has occurred.
Pre-existing `.scalens-context/` is retained locally and excluded through
`.git/info/exclude`; none of it enters the commit.

The final full `./scripts/check.sh` after session reconciliation is **GREEN:
888 passed, 1 ignored, 138 unique evals**, including Clippy, release, profiles,
skill, repository and activation checks. Evals were checked for XML structure
and unique IDs, not run as model calls. Evidence: `maintenance-20260930/check-final.log`
and `final-gate.json`. A final handoff-only edit also passed all three `docs_drift` tests.

Before this audit, maintenance passed **879 tests, 1 ignored, 134 unique evals**;
model adaptation passed **884 tests, 1 ignored, 137 unique evals**.
Its retained evidence is `adaptation-20260930/final-gate.json` and
`check-final-v4.log`; the three earlier failed runs remain for provenance.
The first current run exposed an outdated cheap-route assertion and the old
exact CLI envelope assertion. The reviewer tests also needed to include Sol
while preserving its disabled production selection and lack of qualification. The tests now preserve Luna's default and the
existing selection fields while checking candidate status and no dispatch
authority. The native Codex fixture now distinguishes refreshed dispatch from
bundled diagnosis and checks stale-model refusal; all 16 fixture tests pass.
The old 250 ms UI assertion was load-sensitive: a channel now proves return
before database unlock. Its focused check passed. `skill-creator` quick
validation passed in an isolated environment.

## Model and effort adaptation

[The adaptation reference](plugins/scalens/skills/scalens/references/model-adaptation.md)
turns sourced user observations or benchmarks into candidates, a frozen small
comparison, Root checks and scoped admission/rollback. Versions and laboratories
live in the manifest. Effort guidance is a hypothesis by task shape, not a
measured probability of success. Prices, subscription use and Root time stay
separate; unknown values are not zeros.

- Sol/low is an explicit response-only candidate for bounded work with named
  acceptance checks. Sol/high is a candidate reviewer of another laboratory's
  author. Neither has production write qualification; Luna remains the default.
- `route select --manifest FILE` previews the on-disk policy and reports route
  status, author/reviewer independence and `dispatch_authorized: false`.
  Cycles use the same policy embedded in the rebuilt binary.
- Native Codex dispatch refreshes its zero-token model catalog and refuses a
  downgrade below registry latest. Offline model/doctor reporting uses the
  bundled catalog, which can lag a release. One old-catalog trial was excluded
  from the new-model comparison with its cost preserved.
- A compact Opus/high response-only second opinion was independently reviewed;
  it added useful author-independence and named-oracle requirements. It was
  accepted with score 4 after Root review. It does not establish a universal
  frontend/design ranking or require a second opinion for every edit.

[The dated experiment](docs/experiments/model-adaptation-20260930.md) records
five user observations, primary sources and the W comparison. Sol/low and
Sol/high passed the private behavior test but each proposed a test with the
wrong error expectation. Root repaired only that assertion; eight relevant
tests then passed for each. Luna/max passed all 41 tests without repair.
All seven W calls are retained, including three invalid-Brief responses and
one old-model response. Higher effort did not prevent the shared test error.
The eightfold saving and replacement of Luna are not established.

The D documentation case used Sol/low and high on one frozen baseline, one
call per route and no model correction. Root accepted all four changes from
each without repair; unchanged history and policy were verified. D receipts,
Root copies, diffs and judgment are retained alongside W.

## Recent wishes and current-change audit

[Session reconciliation](docs/audits/scalens-session-reconciliation-20260930.md)
inventories 40 Codex/Claude session files under the present and former checkout
names and checks 52 recent message records from ten files. Worker briefs and
automations are not new user instructions. Most recent wishes are implemented;
S01 (cross-host subscriptions), S02 (complete economic measurement), S03 (general
receipt/selection proposals) and S04 (complete admission-refusal coverage)
remain explicit, with next bounded checks. They do not activate H1.

Four reproducible routing defects are corrected: Root/Opus preview versions,
retired offers, review-author identity and fallback now use the supplied policy
registry/defaults. Four regression tests cover them. A Codex route retains its
own model registry snapshot; unknown/same laboratories still refuse before
provider operations. Three dated architecture documents and LLM-INDEX now
separate historical plans from the current queue. All old local branches are
merged into main; registered copies/branches are retained for B01 rather than
removed early. The old Bunny automation was independently checked as PAUSED.
Focused checks passed: 63 on registry/native routing, then 41 on final policy,
review, retirement and documentation. The full gate passed with the counts above;
evidence lives under `maintenance-20260930/` outside Git. No additional model calls
were needed for this audit. Performance remains observation rather than attribution:
the eight P00 entry tests took 596.45s versus 340.10s in the preceding gate,
under background priority; these two runs do not establish a cause or production cost.

## Maintenance result and delayed cleanup

- B01: **95 old worktrees preserved, 0 archive errors**. The original index is
  `~/.codex/state/scalens/worktree-archive-20260928/index.tsv`; a fresh
  `supplement-20260930/` preserves all 95 states and nine late tracked/status
  changes. Both dated Git-ref sets remain. No worktree was removed.
- Automation `scalens-b01` is ACTIVE for **2026-10-15 12:00 Europe/Moscow**.
  It may remove only indexed old copies after rechecking all late changes,
  ignored data, jobs, ownership and leases. Archives and refs remain. Unknown
  or live copies are retained with a report. Locked/pinned/shared protections are
  never bypassed. Dirty Git removal is allowed only after full recoverability
  and ownership checks; no Git pruning.
- B02/P2: `doctor --json` inventories open jobs and registered worktrees and
  compares each process's loaded executable device/inode with the release file.
  Old/unknown identity is visible. The report grants no acceptance, cleanup or
  restart authority. Old MCP processes belong to live sessions; their owners
  reconnect Claude Code or restart `/Applications/ChatGPT.app` to load the build.
- B03/B08: entry-document drift checks and the compact handoff remain enforced.
  Earlier history is in the [dated archive](docs/archive/2026-09-waves/continue-project-state-20260928.md).
  B04/B05 are withdrawn. B10's shortage condition is not met (about 39 GB free
  with a 12 GiB reserve); unrelated project caches were not inspected/removed.
- B06: a Worker result, every attempt and Root repair are linked in
  `adaptation-20260930/w-full-cost-and-quality.json`. Active Root minutes,
  actual subscription charge and task-attributable quota remain unknown.
  Account-wide percentage changes are not this task's measured consumption.

The [maintenance backlog](docs/audits/scalens-maintenance-backlog-20260929.md)
keeps the original IDs and completion criteria. Raw telemetry, receipts and
trial snapshots stay outside Git under `~/.codex/state/scalens/`.

## Research and product queue

The queue has **8 of 9 scoped decisions accepted; Q02 remains open**.
Q01/Q04/Q05/Q09's earlier records remain unchanged. Current decisions:

| ID | Result or remaining action |
| --- | --- |
| Q02 | Open: comparable public benchmark rows with model, effort, date, metric and price provenance are still absent. Official availability/effort/pricing guidance does not supply a Sol/low–Luna/max pair. Do not replace this criterion with the local W result. |
| Q03 | Both original D/W cases have Root-reviewed quality/attempt-cost records. No promotion; full-economic ranking remains unknown. |
| Q06 | Accepted narrow [negative-control comparison](docs/experiments/reviewer-negative-control-20260930.md): Sol/high and Luna/max each returned zero false positives on the same clean historical diff. Recall and author independence were not measured. |
| Q07 | Root explicitly retains Stage 1: frozen self-check, report and Root-controlled correction. `auto_once` refuses before provider/worktree/evidence effects, covered by `opus_self_check`. The original criterion permits this narrower decision. |
| Q08 | Revised/no-change product decision: keep the local authoritative queue. Both stored reviewer findings were checked/corrected; [source note](docs/research/linear-queue-evaluation-20260927.md) explains when shared/remote friction could justify reconsideration. No Linear connection/export. |

## Next safe action

The current binary and activation checks passed; the durable queue manifest
and `checkpoint-20260930.json` retain 8/9 scoped decisions and all original
criteria/receipts. Long-lived bridge owners must reload before relying on the
new runtime or scoped cache collection.
Q02 requires comparable public evidence with provenance. Future real tasks may
extend model qualification using the adaptation reference; one small success
does not grant write authority or a permanent role. Muse/GLM historical drift
and `bridge-job-no-commit`'s absent denial evidence remain visible, without new
dispatch or automatic synchronization. No new Bunny calls are authorized.
For fresh wishes start with the reconciled S01–S04 cases instead of redispatching
finished F/B work from dated plans. B01 remains scheduled for 15 October.
