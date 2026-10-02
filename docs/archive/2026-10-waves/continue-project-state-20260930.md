# Current: capabilities, documentation and delivery, 2026-09-30

Root retains the host-selected authority from `AGENTS.md`. The current slice
adds response-only Codex refusal receipts and their existing learning consumer;
H1 remains planning. Model candidates retain their previous admission.
The user authorized the remaining backlog and a 15-day B01 retention period.
B04/B05 (icons/menu) were withdrawn on 2026-09-29 and remain withdrawn.
The user subsequently requested current capabilities/defaults/options, isolation
and optimization advice, documentation reconciliation and Git push/merge.
The internal Worker autocomplete issue is an explicit new request.

## Current reconciliation

[Current usage](../../product/scalens-current-usage.md) explains today's product;
[the scoped audit](../../audits/scalens-current-usage-audit-20260930.md) records
corrected catalog, reviewer admission, effort and historical-identity claims.
[DSPy/GEPA research](../../research/scalens-optimization-evaluation-20260930.md)
recommends executable independent holdout checks before prompt optimization.
Prepared Opus's per-call build cache is a source-confirmed optimization candidate,
not an implemented persistent cache or measured speedup.

Local Codex `skills/config/write` disabled the separately registered internal
Worker. A fresh `skills/list` reports `scalens-worker` disabled and
`scalens:scalens` enabled; packet skill source/bindings are preserved. Private
config backup and observation: `skill-discovery-20260930/`. CUA cannot inspect
the Codex app, so visual Tab behavior remains unverified; reload/restart if its
picker still uses old state. Public `activate` does not register the Worker.

## Delivery and verification

The fresh full gate for documentation reconciliation and the unpublished
implementation is **GREEN: 896 passed, 1 ignored, 140 unique XML scenarios**.
Clippy, release, profile/skill/repository validation and activation passed.
Six release CLI route previews matched the documented defaults and candidates,
with `dispatch_authorized: false` throughout; no providers were invoked.
Evidence: `current-usage-20260930/check-full.log`, `final-gate.json` and preview
results in local Scalens state. The first smoke assertion incorrectly expected
an Opus `route_id`; the corrected Root fixture accepts its executor/model/effort
selection with null route fields. Runtime source was unchanged.

The earlier implementation was delivered through
[PR #1](https://github.com/Matrix6892/scalens/pull/1), merged as `61b6498`.
The preceding maintenance/adaptation slice is baseline `6360e3f`, and refusal
receipts are baseline `3d88e19`. The combined Git delivery record is
[PR #2](https://github.com/Matrix6892/scalens/pull/2), from
`codex/opus-sol-refusal-receipts-20260930` to `main`; GitHub owns its live merge
status. It includes the current-usage, isolation and optimization reconciliation.
Pre-existing `.scalens-context/` is retained locally and
excluded through `.git/info/exclude`; none of it enters the commit.

The full `./scripts/check.sh` for this integrated slice is **GREEN:
896 passed, 1 ignored, 140 unique evals**, including Clippy, release, profiles,
skill, repository and activation. Evals were checked for XML structure and
unique IDs, not run as model calls. Evidence:
`opus-sol-wave-20260930/check-full.log` and `final-gate.json` under local state.
The release CLI also passed early refusal → receipt 0600 → capture → card →
required next-task advice with the failed source ID and `policy_effect: none`,
without any provider call (`cli-smoke/result.json`).

The preceding session-reconciliation gate passed **888 tests, 1 ignored,
138 unique evals**; its evidence remains in `maintenance-20260930/`.

Earlier maintenance checkpoints passed **879 tests, 1 ignored, 134 unique evals**;
model adaptation passed **884 tests, 1 ignored, 137 unique evals**.
Its retained evidence is `adaptation-20260930/final-gate.json` and
`check-final-v4.log`; the three earlier failed runs remain for provenance.
The first adaptation run exposed an outdated cheap-route assertion and the old
exact CLI envelope assertion. The reviewer tests also needed to include Sol
while preserving its disabled production selection and lack of qualification. The tests now preserve Luna's default and the
existing selection fields while checking candidate status and no dispatch
authority. The native Codex fixture now distinguishes refreshed dispatch from
bundled diagnosis and checks stale-model refusal; all 16 fixture tests passed
at that checkpoint.
The old 250 ms UI assertion was load-sensitive: a channel now proves return
before database unlock. Its focused check passed. `skill-creator` quick
validation passed in an isolated environment.

## Opus → Sol implementation

The [accepted specification](../../product/scalens-readonly-failure-receipts-20260930.md)
starts from reconciled S04. Opus/high planned; Sol/high returned response-only
patches for two sequential packets; Root checked/applied them in an isolated
acceptance copy. P1 and the completed P2 required no semantic code repair.
P2's first attempt returned `needs_context` because Root omitted the consumer's
counting logic and the complete producer fixture. Its cost and source
attribution remain separate. [The experiment](../../experiments/opus-sol-failure-receipts-20260930.md)
records each attempt, verified identity and uncertainty.

The read-only dispatcher preserves its error and a fresh failure receipt,
including measured `runner_wall_ms`, available bindings/thread/usage and an
exec-attempt flag. Occupied/uninspectable paths refuse before probes; failure
to persist is visible. Capture keeps requested versus observed identity and
billing separate. All 36 public focused checks passed, then all three private
Root cases passed after repairing Root's advice fixture. The latter regressions
are now retained in `tests/readonly_failure_root.rs`. Skill, MCP description,
DEVELOPMENT and eval cases follow the same boundary. Sol write qualification,
route defaults and schemas are unchanged; learning advice has `policy_effect: none`.

The full gate and release CLI scenario passed as recorded above. Evidence
lives outside Git in `~/.codex/state/scalens/opus-sol-wave-20260930/`. The learning
card retains two accepted Sol deliveries and one source-attributed context stop.

## Model and effort adaptation

[The adaptation reference](../../../plugins/scalens/skills/scalens/references/model-adaptation.md)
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

[The dated experiment](../../experiments/model-adaptation-20260930.md) records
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

[Session reconciliation](../../audits/scalens-session-reconciliation-20260930.md)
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
  Earlier history is in the [dated archive](../2026-09-waves/continue-project-state-20260928.md).
  B04/B05 are withdrawn. B10's shortage condition is not met (about 39 GB free
  with a 12 GiB reserve); unrelated project caches were not inspected/removed.
- B06: a Worker result, every attempt and Root repair are linked in
  `adaptation-20260930/w-full-cost-and-quality.json`. Active Root minutes,
  actual subscription charge and task-attributable quota remain unknown.
  Account-wide percentage changes are not this task's measured consumption.

The [maintenance backlog](../../audits/scalens-maintenance-backlog-20260929.md)
keeps the original IDs and completion criteria. Raw telemetry, receipts and
trial snapshots stay outside Git under `~/.codex/state/scalens/`.

## Research and product queue

The queue has **8 of 9 scoped decisions accepted; Q02 remains open**.
Q01/Q04/Q05/Q09's earlier records remain unchanged. Current decisions:

| ID | Result or remaining action |
| --- | --- |
| Q02 | Open: comparable public benchmark rows with model, effort, date, metric and price provenance are still absent. Official availability/effort/pricing guidance does not supply a Sol/low–Luna/max pair. Do not replace this criterion with the local W result. |
| Q03 | Both original D/W cases have Root-reviewed quality/attempt-cost records. No promotion; full-economic ranking remains unknown. |
| Q06 | Accepted narrow [negative-control comparison](../../experiments/reviewer-negative-control-20260930.md): Sol/high and Luna/max each returned zero false positives on the same clean historical diff. Recall and author independence were not measured. |
| Q07 | Root explicitly retains Stage 1: frozen self-check, report and Root-controlled correction. `auto_once` refuses before provider/worktree/evidence effects, covered by `opus_self_check`. The original criterion permits this narrower decision. |
| Q08 | Revised/no-change product decision: keep the local authoritative queue. Both stored reviewer findings were checked/corrected; [source note](../../research/linear-queue-evaluation-20260927.md) explains when shared/remote friction could justify reconsideration. No Linear connection/export. |

## Next safe action

Recommended next quality slice: map four important scenarios to executable
good/bad cases and independent holdout variants, then compare one instruction
on the resulting checks. Persistent prepared-Opus build caching is the next
source-confirmed performance candidate; measure it while preserving ownership
and source permissions. These recommendations do not close the obligations
below or activate an optimizer.

The current binary and activation checks passed; the durable queue manifest
and `checkpoint-20260930.json` retain 8/9 scoped decisions and all original
criteria/receipts. Long-lived bridge owners must reload before relying on the
new runtime or scoped cache collection.
Q02 requires comparable public evidence with provenance. Future real tasks may
extend model qualification using the adaptation reference; one small success
does not grant write authority or a permanent role. Muse/GLM historical drift
and `bridge-job-no-commit`'s absent denial evidence remain visible, without new
dispatch or automatic synchronization. No new Bunny calls are authorized.
For fresh wishes use the remaining S01–S04 boundaries; response-only refusal
receipts are now implemented. Before investigating Opus’s separate `capture --prior`
finding, reproduce it against the current store; it is an unverified candidate.
Do not redispatch finished F/B work. B01 remains scheduled for 15 October.
