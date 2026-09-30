# Archived handoff: project state through 2026-09-28

Historical evidence. Validation counts, route observations, open decisions and
publication status below apply to their recorded dates. Current guidance is in
[continue.md](../../../continue.md). Only relative links were adjusted.

# Current: documentation reconciliation and GitHub delivery, 2026-09-28

The user authorized committing, pushing and merging the accumulated work into
`Matrix6892/scalens` on GitHub, and requested Luna/max subagents to remove
documentation drift. Root owns verification and integration. The delivery branch
is `codex/publish-docs-sync-20260928`; publication status is recorded in
[GitHub PR #1](https://github.com/Matrix6892/scalens/pull/1). The pre-existing `.scalens-context/` remains local runtime context
and is excluded from the delivery.

Two explicitly requested Luna/max subagents supplied read-only documentation
findings. Root checked the cited code and reconciled CLI help, selector versus
route admission, model-status scope, embedded registry rebuilds, effort auto
heuristics and unproven reviewer status. Historical evidence was retained;
archived relative links were repaired. That documentation pass changed no runtime policy.

Four additional Luna/max subagents found bounded compatibility/recovery defects.
Root reproduced the failures and implemented:

- `doctor` omits DSH-only prerequisites while no DSH route is selectable;
- failed optional harness probes are not cached or reused;
- exact sealed Claude prerelease binaries use the same path-safe version grammar;
- a successful empty OpenCode catalog read is retried once within its timeout;
- the known Codex arg0-cleanup warning tolerates OS wording changes while
  requiring the exact positive ChatGPT login status;
- a harness-change refusal with `model_invoked=false` points to fresh preparation
  of the same authorized packet; the old seal and cycle stay intact.

Targeted verification passed **280 tests** across unit, doctor, harness,
Luna, prepared-phase, cycle and documentation suites. The regression cases
failed before their fixes. Final `./scripts/check.sh` is **GREEN: 879 passed,
1 ignored, 133 unique evals**, with all-target Clippy, release build, profile,
skill, repository and activation checks. The first pre-fix full run was stopped
when the user expanded this task; an obsolete catalog-call-count assertion was
then updated and the complete gate rerun green. No live model call or
production-route qualification was performed by these tests.

The initial prerequisite check passed all 26 checks before retired DSH checks
were removed from the current admission path. Claude Code `2.1.284` and Codex
CLI `0.158.0` are first observations without recorded transcripts; OpenCode
`2.0.18` remains observed. New CLI releases with the required capabilities are
allowed, not a reason to stop and ask the user. Existing billing, credentials,
filesystem and prepared-byte guarantees remain required.

The earlier checkpoints below preserve their original validation and publication
status; statements such as “nothing was pushed” apply to their dates. The open
queue remains unchanged.

## Previous checkpoint: temporary Space Bunny pilot, 2026-09-26

Root for this session: GPT-6 Sol at `xhigh` in Codex, by the user's explicit
2026-09-26 appointment. This is a session exception to the standing Astra/Opus
host policy, not a change to that policy. Root alone accepts and integrates.
The second wave started from `b1960c8`; the first pilot used source baseline
`69331ea`. Use `git log -1` for the latest local commit. Nothing was pushed. The pre-existing
untracked `.scalens-context/` is untouched.

- User requested verified Space Bunny references and temporary useful workers,
  with Luna/max or DeepSeek Flash/max criticism before Root acceptance. See
  [CLI reference](../../../space-bunny.md) and [pilot results and next work](../../experiments/space-bunny-pilot-20260926.md).
- OpenCode 2.0.18: all 18 provider/effort/default smoke calls returned OK;
  another OpenRouter/max call passed with effective model-level data collection
  denied, zero maximum prices and no fallback. Config backups are named in the
  reference. Credentials were not printed or changed.
- Existing `scalens worker opencode`, exact model, max, response-only plan agent,
  all tools denied, 14,400-second timeout. Two managed worktrees:
  `~/.codex/worktrees/bunny-docs/scalens` and
  `~/.codex/worktrees/bunny-opencode/scalens`. No production route added.
- Bunny Go repaired four current reviewer-default statements; Bunny Zen added
  two tests for real OpenCode V2 rows. Flash/max reviewed both first; Root
  confirmed its one ordering-test improvement and integrated the bounded changes.
  All 9 OpenCode module tests and 4 transcript tests passed; dropped ORDER BY
  mutant failed as expected; all-target Clippy and skill validation passed;
  XML still has 130 evals. Final `./scripts/check.sh` is **GREEN: 869 passed,
  1 ignored, 130 evals**, including release build and activation check.
- Earlier full gates were blocked by disk reserve in `deepseek_host` (about 1.5 GiB short
  of 12 GiB reserve + 1 GiB headroom); a diagnostic run past it hit the same
  reserve in `luna_codex_pin`. An earlier background-priority UI timing test
  failed, then passed at normal priority and in the later gate. No guard changed.
  Root cleaned only this package's dev artifacts with Cargo (1.8 GiB), keeping
  release and all worktrees; rebuild needs much of that space again.
- Local state and immutable receipts:
  `~/.codex/state/scalens/space-bunny-20260926/`. Four `learning capture` rows
  are stored, plus review records `space-bunny-docs-20260926` and
  `space-bunny-opencode-20260926`. Scope-level judgments and the final green repository gate are recorded
  separately. No costs or Root-time savings were inferred.
- User approved verified-unused shared cache cleanup: `uv cache prune` removed
  5.2 GiB of logical cached entries; 27 unused Homebrew download archives
  (1.93 GiB, no open handles) were removed. Physical free space reached
  14.31 GiB immediately and about 21 GiB later; installed programs and working
  copies were preserved. Both previously blocked host checks passed afterward.
- User explicitly set Bunny default to **max**; exceptions require a recorded
  reason. Always pass the variant; provider `default` is not asserted to be max.
- **Second wave:** two bounded response-only packets from the dated pilot
  plan returned; Flash/max criticized both, Root checked the findings and
  integrated the cases document and truthful rule origin. The full repository
  gate is **GREEN: 869 passed, 1 ignored, 130 evals**, including Clippy,
  release and activation check. Five machine receipts and Root adjudication
  are under `~/.codex/state/scalens/space-bunny-20260926/`. Do not
  automatically continue after
  2026-09-29 00:00 Moscow;
  this is Root's cutoff, not an implemented OpenCode expiry. Keep historical
  observed identities when the model is revealed. No future automation enabled.
- **Effort replay case W is ready for a bounded trial:** Root fixed a private
  500 ms interval oracle outside the repository and recorded its SHA-256 in
  [the case inventory](../../experiments/effort-replay-cases-20260926.md).
  The exact accepted commit passed 1/1; the exact baseline compiled and failed
  1/1 because it waited instead of rejecting the interval before cycle access.
  The oracle also checks the missing cycle, unchanged record, no pauses and a
  zero-timeout read. The full gate on `5d7656a` passed before this documentation
  update. No effort trial or route change has been made.
- **Luna read-only requalified on Codex CLI `0.157.1`:** `codex-luna-max`
  dispatched `gpt-6-luna/max` through the Scalens runner with `--disable`
  capabilities in use, read-only sandbox and no workspace changes. The first
  attested receipt failed the public mapping syntax check; one same-route
  correction passed that check and Root's frozen 2/2 outcome check. Root
  rehashed the native CLI and durable rollout. The [dated evidence](../../experiments/luna-requalification-20260927.md)
  and manifest now name the accepted receipt and exact harness. This does not
  requalify the isolated-write route or change selection. Related stale Luna
  statements in `README.md`, `docs/DEVELOPMENT.md` and route policy were
  corrected; a broader entry-doc audit remains in the queue.
- **Q01 closed with an explicitly incomplete evidence rule (2026-09-27):**
  the two cited KeyIntent jobs did not attempt `git commit`. The rule's
  `evidence: []` remains; a live `brief lint-rules` against the real store
  returned 1 and named `bridge-job-no-commit` as lacking an experience row.
  The deterministic `lint_rules_reports_rules_without_stored_evidence` test
  passed 1/1. These checks prove the absence is visible and fail closed; they
  do **not** prove a commit attempt would be denied. The prompt instructs the
  Worker not to commit, while a commit-specific runtime denial remains
  unobserved. [Pilot source review](../../experiments/space-bunny-pilot-20260926.md)
  and the live command are the evidence for this narrow closure.
- **Q04 reviewed (2026-09-27):** Codex CLI `0.157.1` has a green read-only
  observation and the separately accepted Luna/max receipt; isolated-write
  still needs its own release-bound qualification. Claude Code `2.1.283` is a
  first observation with required options present and no recorded transcript;
  this is a harness review, not a new Opus route qualification. Muse stays
  unresolved: the registry names 1.2 while the prior catalog named 1.3, and
  the current `opencode models` response is empty. Root did not sync, promote
  or call Muse. Bunny/max proposed these decisions, Flash/max found two
  incorrect citation paths in the corrected draft, and Root checked the live
  status and canonical manifest independently.
- **Q09 reviewed and deferred (2026-09-27):** no reproduced Scalens failure
  currently justifies the seven t3code-derived architecture candidates or
  the remaining numbered durable-refusal idea. The source already records
  the adopted wait, continuation, redaction, retry-time and transcript-replay
  slices. Provider-session reopen (#13113) and live-provider recovery remain
  research until a concrete consumer and regression check are named. Root
  rejected the Bunny draft's misattributed citations flagged by Flash and
  based this scope decision on [the source inventory](../../architecture-evidence.md#что-взять-у-t3code).
- **Q05 accepted (2026-09-27):** five current entry-document statements now
  name the explicitly requested MiMo/high reviewer, and `docs/DEVELOPMENT.md`
  distinguishes the proven default Luna route from declared-unproven requested
  review routes. Root verified the replacements against the manifest. The full
  gate on `74839b5` passed **869 tests, 1 ignored, 130 evals**; the corrected
  Bunny/max receipt and Flash/max criticism are preserved in the local queue
  state, with learning row `capture-opencode-59658b69bc39e4cc`. Q06 has a
  frozen accepted diff and private Root findings under
  `~/.codex/state/scalens/backlog-20260927/` for a negative-control reviewer comparison;
  that case can measure false positives, not recall.

## One working queue (2026-09-27)

The rows below are the current authorized backlog: **4 of 9 closed, 5 open**.
IDs remain stable after closure; record a closed row's result above before
removing it from this table. The denominator remains nine, including rows
waiting on evidence or a product decision.
Owners name file surfaces, not model authority; Root owns acceptance and
`continue.md` throughout.

| ID | Priority | Result and closure check | Dependency and file owner | Evidence and status |
| --- | --- | --- | --- | --- |
| Q02 | P2 | Collect cited public benchmark rows with model/effort, date, metric and price provenance; reject incomparable rows. | Root owns research evidence; matched local case scores remain separate from published benchmark scores. | [Case inventory](../../experiments/effort-replay-cases-20260926.md) exists; public-source evidence pending. No route change. |
| Q03 | P2 | Compare requested and observed effort on matched tasks and accepted quality per full cost; propose a manifest change only if the evidence supports it. | Needs Q01/Q02 observations; Root owns `plugins/scalens/assets/capability-profiles.json` and route tests. | [Case inventory](../../experiments/effort-replay-cases-20260926.md) and private W oracle are ready; trials and full-cost evidence pending. Temporary `effortTiers` remain active. |
| Q06 | P3 | Compare cheap reviewers on the same accepted diff against Root's independent findings and false positives; report honest counts. | Needs explicit reviewer routes and a frozen Root oracle; Root owns review records. | Accepted Q05 entry-doc diff and zero-finding Root oracle frozen outside the Worker workspace. Independent reviewer dispatch pending; this negative control cannot measure recall. |
| Q07 | P3 | Finish the original F4 automatic correction criterion or explicitly retain and document its narrower accepted scope. | R2 bridge behavior, strong route/quota and a new deterministic failure/recovery test; Root owns `apps/session-command-center-preview/src/opus/` and skill contract. | A failed controller self-check reports to Root and `auto_once` refuses; the original criterion remains open. |
| Q08 | P3 | Evaluate whether Linear adds useful shared queue visibility and make an explicit product/privacy decision without exporting private packets. | Local cycle/job records remain authoritative; Root owns the proposal and decision. | [Official GraphQL and webhook sources](../../research/linear-queue-evaluation-20260927.md) frozen; a response-only Bunny/max → Flash/max proposal is running. No Linear account connection or packet export. |

Product decisions outside this queue's automatic authority: wider H1 activation,
publishing or push/PR/deploy, private-data export to Linear, and a change to
the standing Root identity. External blocks: the unverified GLM Flash `#max`
provider/config combination and any unknown Bunny price, identity or expiry.
The supervised Bunny cutoff is exclusive at 2026-09-29 00:00 Moscow; check the
effective zero price before each new call. Do not infer a benchmark result or
qualification from the first two pilot packets.

## Previous checkpoint: finish line F1–F6, 2026-09-25

Root in this session: Claude Opus 5.5 in Claude Code, by the user's choice.
Active plan: [finish line](../../architecture/scalens-finish-line-20260922.md).
Commits up to `59f00b9` are on the private remote `origin`
(`github.com/Matrix6892/scalens`); `d6f362e` and later are local and wait for
the user's push.

Done and committed (each with a green `./scripts/check.sh`):

- `c1038c7` D1 durable invocation evidence.
- `23aceee` Opus 5.5 is the default and routed Opus; `353ec66` exact
  `claude-opus-5` is retired (refused as `model_not_allowed`, history
  readable).
- `bcc8f62`, `2698323` wave documents archived, Opus identity in docs,
  [worker trust ledger](../../worker-trust-ledger.md).
- `61e189a` F3 shared 429 pause and F3b sealed harness pin.
- `1c80448` F4 controller self-check (prepared executions only;
  `auto_once` correction is refused as not implemented) and `HeldLock`: every
  flock is released explicitly, which removed the recurring `job_busy` flake.
- `7d80290` F5 `independent_review` class: read-only reviewers
  (`gpt-6-luna`/high default; opencode-go `deepseek-v4.1-flash`/max or
  `glm-5.3-flash`/max on request), write grants refused on read-only routes;
  Opus routes bind Claude Code 2.1.280. Gate: 628 tests, 104 evals.
- `b6165cb` C1 documentation contradictions and drift: AGENTS.md shortened
  with Root-only steps marked and the future Worker Orchestration rules moved
  to [change discipline](../../architecture/change-discipline.md); R0/R1/R2
  table and ledger experiments in SKILL.md; Root is Astra or Opus 5.5; Opus
  5.5 `qualificationEvidence`; the duplicate-eval gate check now works.
- `ea4afa5` C3 rename in code: the `orch` binary is gone, MCP server
  `scalens` with tool `run_claude_task` (was `delegate_to_opus`), manifest
  connectors `scalens …`, default state `~/.codex/state/scalens` and
  `~/.codex/state/scalens-bridge`; old state paths are symlinks. Client
  configs (`~/.codex/config.toml`, backup `config.toml.bak-20260923-scalens-rename`,
  and Claude Code `claude mcp`) now name the server `scalens`. Restart
  ChatGPT.app so its MCP process uses the new binary.
- `56f6c4c` C2 the expired exact beta Flash route is retired;
  `simple_checked` is Luna only; `worker deepseek` has no default route and
  no `--code`.
- `3e375eb` documentation rename (Luna, chosen over GLM in an A/B) and
  top-level `scalens --help`.
- F6, three real tasks end to end:
  - `160bd7e` T3 (Opus 5.5/high): Codex auto-updated to 0.156.1 and the old
    pin hashed the version-invariant JS launcher. Harness `codex-cli-0.156.1`
    now pins the native vendor executable digest, the runner checks it before
    any spawn, `scalens doctor` has `codex_luna_pin`, and Luna routes carry
    their model (`codex-luna-6-max`, gpt-6-luna/max, is declared_unproven).
  - `ca5cc81` T1 (Opus 5.5/xhigh, full prepared R2 loop): every weekly model
    window from `/usage` and the endpoint reaches the reserve guard (the Fable
    window used to be dropped); a malformed weekly line fails closed. Checked
    live against the real `/usage`.
  - `bf13e31` T2 (DeepSeek Flash/max, ledger experiment): Luna cells refuse
    the bridge state, the validator refuses `cheapSecondaryRoute`, and the dead
    `worker deepseek --beta-config` option is gone.
  - Gate after F6: 657 tests, 109 evals.
- `3912a2b` T4 latest by default (user request 2026-09-23; Opus 5.5/xhigh):
  model versions live only in `modelFamilies` in the manifest. Code, tests
  and current prose name a family; the bridge launches the Claude Code alias
  (`opus` by default) and records the observed exact ID with `model_drift`;
  Luna resolves from the pinned Codex bundled catalog, OpenCode from
  `opencode models`; exact-ID and prepared calls stay strict.
  `scalens models status|sync [--apply]`, doctor `models`. Live: `opus`
  resolved to `claude-opus-5-5`, no drift. Gate: 681 tests, 111 evals.

- `2d31c7c` credits (user decision 2026-09-23): the ChatGPT invite credits
  may be spent; the Luna rollout records the balance at start and end and
  still fails closed on an unknown or unlimited state. `codex-luna-max` is
  proven on gpt-6-luna; `codex-luna-6-max` is superseded.
- `63fd998` B learning without Root context: `scalens learning capture`
  writes an experience row from a bridge job record, `brief lint` turns
  lessons into zero-context checks, `learning card` is a routing card of at
  most 1500 bytes, `learning ledger --format md` renders the ledger.
- `73925ce` D bridge fixes: native Write into the per-call scratch is
  granted, the self-check `HOME` is short (under `/tmp`), `opus_status`
  shows the weekly model windows.
- `5515b52` the Claude stream bound is 32 MB (was 8 MB; job A was killed by it).
- `f2c9ad2` A observed harnesses: routes bind `claude-code`, `codex-cli`,
  `opencode-cli` families, never a release. Each dispatch reads the release
  and digest, checks the required options in `--help`, records
  `harness_observed`; `scalens harness status`, doctor `harnesses`. A prepared
  delegation refuses `harness_changed_since_prepare`.
- E `scalens cycle start|status|accept|reject|resume|finish`: one prepared
  Opus delegation as a persisted state machine under
  `<bridge state>/cycles/<id>/`, composing route select, `learning prepare`,
  `brief lint`, the durable jobs, `accept-understanding` and `learning
  capture`. `cycle accept` is Root's judgment; there is no auto-accept.
- C documentation sweep (Luna ledger experiment): current prose names model
  families; dated history and qualification evidence keep exact IDs.
- t3code orchestration v2 re-check (2026-09-24, user request): `scalens cycle
  wait` / `scalens opus job-wait` (Opus worker, R1) and read-only `scalens opus
  open-jobs` (ledger experiment: GPT-6 Sol/xhigh via codex exec). Hidden Root
  oracles 4/4, mutants caught. Gate: 757 tests, 120 evals (+1 eval after).
  Remaining t3code candidates are listed in
  [architecture evidence](../../architecture-evidence.md#повторная-проверка-2026-09-24).
  Local builds run under `taskpolicy -b nice -n 19` (user asked for less heat).
- t3code transfer, second wave (2026-09-24, user request "дожмём"):
  `scalens cycle continue` continues an interrupted or timed-out execution
  once, only on Root's command, in the same session and worktree (Opus/xhigh,
  first real `scalens cycle` run: understanding 7 min, execution 21 min);
  provider failure text is redacted before it is persisted (Sol/xhigh plus
  one correction turn); `details.retry_after` is an RFC3339 UTC time rounded
  up (quota reserve, provider pause, 429) and gates `resume`/`continue`
  (Sol/xhigh, Root fixed truncation); recorded Claude Code 2.1.281 and Codex
  0.156.1 transcripts replay through the real parsers and `harness status`
  names releases without one (Sol/xhigh). Hidden Root oracles 9/9, 5
  mutants caught. Gate: 794 tests, 124 evals.
- 2026-09-24/25 (Sol/xhigh or high via `codex exec` for most code, Root
  hidden oracles and mutants for each):
  - `d6f362e` `cycle redispatch|reroute` after a preflight refusal (no model
    call, the one continuation is not spent), manifest `effortTiers`, six
    Workers (≤3 writers, ≤2 Opus), reviewer from another family and vendor.
  - `d7bca87` `scalens quota status` (all subscription windows; `doctor`
    reads only Codex files), `scalens cost root|codex`, reliability pack.
  - `aea783b` storage: per-worktree leases and the open-job worktree set, so
    a finished packet's cache is collected while unrelated work runs.
  - `a716f35` `opus/process.rs` runner, AGENTS.md 261 → 81 lines.
  - MiMo reviewer route (user request): `opencode-go-mimo-review-high`
    (`declared_unproven`, only on explicit request), OpenRouter fallback
    `openrouter-mimo-review-high` declared and disabled (0 of 4 live runs
    finished). The runner reads `opencode debug config` before spawn and
    refuses an undefined variant or an OpenRouter model without a model-level
    `data_collection: "deny"`; Scalens never writes OpenCode config (the
    variants live in the user's global config, backup
    `opencode.json.bak-20260925-mimo-variants-deny`). Runner fixes found by
    the live run: streaming hash of the 1.7 GB OpenCode DB and the OpenCode
    2.0 `session_message` store. Live `scalens worker opencode` on MiMo
    `#high`: `recovered`.
- 2026-09-25 (`40cd1a3`, local, not pushed; Sol via `codex exec` in
  disposable clones, DS Flash/max pre-acceptance review, Root hidden oracles
  and mutants):
  - `cycle::wait` refuses a nonzero timeout with an interval below one second
    (`cycle_wait_interval_invalid`). A lost execution owner yields
    `execution_failed`/`job_interrupted` and one `cycle continue`; a lost
    understanding owner yields `understanding_failed` and `cycle finish`.
    Sol/xhigh, 10 min, accepted without correction; hidden oracle 1/1 and
    both new tests caught the reconciliation mutant. DS Flash found one minor
    pre-existing test idiom (`calls` cannot observe a model call), 7.5 min.
  - `scalens learning review-record --file F` stores Root-verified
    `scalens-review-v1` records under `<learning state>/reviews/`;
    `scalens learning review-panel [--format json|md]` shows a read-only per
    family/effort scorecard.
    Conflicts and malformed stored files exit 1. Sol/high, 17 min plus one
    6 min correction: Root's hidden oracle and DS Flash (9.6 min) found exit
    2 instead of 1; DS Flash also found five minor gaps (lenient date, four
    mutant-surviving tests). All six were fixed; Root mutants (median→mean,
    effort dropped from the key) were caught.
  - An empty `opencode models` listing now fails closed as
    `opencode_catalog_empty`. After the tools restarted, OpenCode 2.0.16
    returned an empty listing with exit 0 once (`listed candidates: []` for
    every family); a later call listed 619 lines. Sol/high, 7 min plus one
    5 min correction. DS Flash found unused `models.standalone`: the manifest
    never declared it, so Scalens never passed `--standalone`; OpenCode
    2.0.16's `opencode models --standalone` lists nothing. The unused
    capability was removed.
  - Root recorded replay fixtures for Claude Code 2.1.282 and Codex 0.157.0
    after the user's updates. `harness status`: claude-code green, codex-cli
    amber only as a first observation, opencode-cli green.
  - Root captured bridge jobs `2b04c8b0`, `3fe8f861` as KeyIntent experience
    rows. Correcting rows (`-r3`, `-r2`) replace the first lesson's wrong
    attribution to git commits: five denials were Edit and Bash calls in a
    `TMPDIR` copy. `bridge-job-no-commit` still has no evidence row, so
    `scalens brief lint-rules` exits 1. Gate: 867 passed, 1 ignored,
    130 evals. Claude weekly window started at 74%; Codex weekly at 33%.

Frozen on purpose, with the reason in SKILL.md: hash domains,
`orch-brief-v2`, `orch-adaptive-briefing`, the `orch-worker` skill ID, runner
versions and `.orch-cell*` markers (hashed or persisted), plus dated history,
ADR file names and research documents.

Open Root decisions:
- A adds `codex exec --disable` for host features, so the Codex argv differs
  from the qualified Luna runs; one live Luna re-qualification is advisable.
- `bridge-job-no-commit` still has no evidence row, so `scalens brief
  lint-rules` exits 1; the routing card's `covers_cards` is empty.
- Bridge admission is blocked by about 29 MB over the cache budget: the
  primary `target` holds 5.5 GB (a `cargo clean` needs a Root/user
  decision) and worktree `254c09da` keeps a 2 GB `unknown_marker` target.
- Muse registry latest is 1.2 while OpenCode lists
  `muse-spark-1.3-contributor-free`; `scalens models sync` is pending.
- GLM Flash `#max` needs a user config decision: the provider rejects
  `reasoning_effort`, and the runner refuses an undefined variant before spawn.
- Codex 0.157.0 is a first observation.
- Bridge processes started before `aea783b` still use the old lease model;
  restart them before relying on scoped cache collection.

Backlog (user decision 2026-09-24): the effort tiers in the manifest
(`effortTiers`: strong medium/high/xhigh, max only on request; cheap
high/xhigh/max, default max) are a temporary hand-set policy. Replace them with
benchmark-driven selection: download published benchmark results, match a task
to similar benchmark examples and choose the reasoning level by the ratio of
task-quality percentage to price, fed by `learning` rows that record the
requested and observed effort per accepted result.

Backlog idea (user, 2026-09-24): use Linear as the shared work queue for Root
and Workers: issues as frozen packets, status as the cycle state, comments as
understanding receipts and review findings, so a Root session, a Worker and
the user see one queue across projects. Evaluate against the local cycle and
job records first: Linear would mirror them, never replace the durable local
state, and no packet with private data leaves the machine without a decision.

- A manifest with `effortTier`/`effortTiers` is refused by binaries built
  before P3 (`unknown field effortTier`): rebuild the release binary together
  with the manifest change, and keep new manifest fields optional for old
  readers where possible.

Review panel (user request 2026-09-24): Sol xhigh as the main independent
reviewer plus cheap reviewers (Luna max, DS Flash max, GLM Flash max). The
order is set by data, not by hand: during exploration every reviewer sees the
same result in parallel; Root's verification plus hidden oracles and mutants
is ground truth; per reviewer record confirmed, false and missed findings,
minutes and cost. After enough comparable reviews, the cascade that keeps
recall at the lowest cost and Root time becomes the default; a new model or
version (seen by `models status`) re-enters exploration automatically.

`review-record` and `review-panel` now store Root-verified reviews and show
the scorecard. Three DS Flash reviews from this wave are stored: 10 confirmed,
0 false, recall 1.0 at deepseek-flash/max. That recall is inflated because
ground truth used DS Flash's own findings plus Root's oracle; a second
reviewer on the same diffs is needed for a fair comparison.

User decision 2026-09-25: OpenAI models (Sol, Luna) run only through Codex;
Claude runs only through the bridge. Neither runs through OpenRouter or
OpenCode because per-token billing is expensive. OpenCode Go serves only
DeepSeek/GLM/MiMo reviewers. To save Claude limits, code goes to GPT-6 Sol
via `codex exec` in disposable clones, DS Flash/max (`opencode-go`,
`--agent plan`, read-only) reviews before acceptance, and Root uses hidden
oracles and mutants and integrates the result.

Known bridge behavior: any single permission denial fails the whole job even
when the diff is complete (kept fail-closed; the worktree retains the work).
Briefs say "do not probe paths outside the worktree and `$TMPDIR`".

Worker data: experience store rows `w1-*` … `w4-*`,
`opus55-route-migration-20260922`, `f4-*`, `f5-*`, `c2-*`, `c3-*`,
`docs-rename-*`, `f6-t1-*`, `f6-t2-*`, `f6-t3-*`, `t4-*` and
`capture-bridge-job-*` (B, D, A, E); summary in the
[ledger](../../worker-trust-ledger.md).

Earlier handoffs: [reliable cycle, 2026-09-22](../../archive/2026-09-waves/continue-reliable-cycle-20260922.md)
and the [wave handoff history](../../audits/scalens-wave-handoff-history-20260909.md).
