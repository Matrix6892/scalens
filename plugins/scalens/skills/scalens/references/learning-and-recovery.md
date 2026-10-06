# Learning and recovery

Read this reference when promoting, expiring or selecting a lesson, or when a
Worker attempt needs repair.

## Shared execution entry points

MCP delegation, durable jobs and `scalens opus execute --state-dir DIR --request
FILE` use `opus::execution::ExecutionService`. The file contains the same
delegation argument object as MCP. The synchronous CLI returns the existing
result JSON, or a BridgeError as `{"ok":false,"error":...}` with exit 2; malformed
JSON/file errors follow the CLI's stderr convention. It has no durable request
key. Keep long work on `start_claude_job` and retrieve its original ID after a
lost response. A common execution owner preserves the guards; it does not make
delivery into acceptance or establish the full reliable cycle by itself.

One text-input Claude invocation keeps its first valid terminal result and full
JSON. A value-equal duplicate is a no-op; a different result refuses with
`claude_result_conflict`, and an unreadable typed result with
`claude_result_unreadable`. Invalid JSON keeps the existing
`claude_stream_unreadable` error. Received evidence and the first failure are
preserved. Later system messages do not end identity/fan-out validation, and
delivery still requires the existing exit, session, model, permission, timeout
and drain checks. Nothing retries automatically.

## Bound workplace

Optional `execution_binding.execution_policy: "edit_only_v1"` limits the actual
native tools to Read/Glob/Grep, plus Edit/Write only for nonempty execution or
correction grants. Understanding remains read-only. Workflow, fanout and web
combinations refuse. Omitting the policy preserves legacy behavior.

Optional `execution_binding.workplace` requires that policy and exactly these
fields: `schema_version: 1`, `working_directory` (`.` or a literal relative
directory), `required_files` (at most 64), `required_tools` (at most 5 from those
native tools), `cargo_manifests` (at most 8 Cargo.toml paths),
`protected_read_paths` (at most 64) and `check_owner: "root"`. All lists are
required and unique; null, unknown fields, unsafe paths and contradictory read,
write or skill requirements refuse. These bytes are frozen with preparation.

The common execution owner verifies the actual snapshot, readable regular files,
working directory, prospective execution tools and offline locked Cargo
dependencies before invoking the model. Each metadata probe has a 30-second and
1 MiB combined-output bound. Root runs builds and tests. Protected paths receive
native read denials. Missing facts about task meaning still require a named
Context Request; readiness does not prove understanding.

Keep the private `workplace_readiness.evidence_path` with delivery evidence.
Its normalized configuration digest excludes generated scratch and is explicitly
not a captured native invocation or a real harness qualification. The copied
epoch must match the prepared epoch even when primary source changes during
preflight; a continued session uses its retained snapshot. Changing bound policy
or workplace requires new preparation. Missing prerequisites return
`workplace_not_ready` with a concrete reason before any model call.

## Controller self-check

Optional `execution_binding.self_check` (`scalens.self-check.v1`) freezes a
Cargo recipe with exactly `schema_version: 1`, `correction` and 1–4 `steps`.
Each step has exactly `id`, `subcommand` (`fmt`, `check`, `clippy` or `test`),
`args`, `working_directory` (`.` or a literal relative directory outside
protected reads), `timeout_seconds` (1–900) and `output_limit_bytes` (at most
1 MiB). The program is always `cargo`; the bridge adds `--locked --offline`, or
only `--check` for `fmt`, and refuses arguments that repeat those flags or set
`--config`, `--target-dir`, `--manifest-path`, `-Z` or `-C`/`--codegen`. Null,
unknown fields, duplicate IDs and contradictions refuse before preflight.
`correction: "auto_once"` refuses as `self_check_auto_correction_not_implemented`
until the mechanical correction turn exists; use `none`.

After an execution or correction turn passes every post-output check and is
journaled, the controller runs the steps in order in the retained worktree,
each under `/usr/bin/sandbox-exec`: network denied; writes only to the
worktree, the controller-selected `CARGO_TARGET_DIR`, the step's scratch `TMPDIR`,
its short private `HOME` under `/tmp` (at most 24 bytes, so a provider scratch
created there fits the native temp budget) and per-user macOS temporary
directories; no reads of protected
read paths or credential directories. The model never runs the recipe and gains
no Bash from it. An understanding turn reports `not_run` with
`understanding_phase`; an out-of-scope write keeps its refusal and runs nothing.

The result's `self_check` is null without a recipe. Otherwise `status` is
`passed`, `failed` (first cause in `reason` and `failed_step`; later steps stay
`not_run`) or `not_run` (for example `sandbox_unavailable` when the profile
cannot be applied). Each step reports `argv`, `exit_code`, `duration_ms`,
`truncated`, a 16 KiB `output_tail` and `evidence_path`, its full 0600 log under
`<state>/self-check/<invocation_id>/`. Scratch, step homes and an ephemeral
target are removed afterwards. The controller may retain the ignored root
`target` of a durably attributed bridge worktree, with matching actual Git
ownership, an exact Cargo marker and sufficient storage budget. Controller and
worktree leases protect collection; a separate nonblocking build lease lives
under `<state>/leases/`, outside target. Unknown ownership, protected paths,
unsafe markers or contention use the fresh invocation target and preserve the
existing path. Normal storage admission owns later collection. Worker Bash
scratch and source permissions are unchanged; reuse does not establish a
production speedup. A recipe that changes the delivered diff reports
`recipe_changed_worktree`. A failed recipe keeps `ok: true`, the output and its
usage, and Root decides. `passed` means only that the recipe built and its tests
passed: it is never acceptance, and Root's private gate never enters it.

## Provider pause and harness pin

After an HTTP 429 from the usage preflight (`subscription_usage_rate_limited`)
or a rate-limited task call (`claude_request_failed` with
`details.rate_limited: true`), the execution owner writes
`provider-cooldown.json` in the bridge state directory. The pause lasts the
provider's numeric `Retry-After` clamped to 30–900 seconds, or backs off
120/240/480/900 seconds. Until it ends every new request returns
`provider_cooldown_active` before any provider operation; retrieve existing jobs
by ID meanwhile. The first request after the pause is the single probe: success
clears the file, another 429 lengthens the pause. An unreadable file refuses as
`provider_cooldown_unreadable`; never delete it to get past an active limit.

A prepared phase seals the Claude Code release and digest observed at
`learning prepare` as `harness_release` and `harness_commit`. The bridge first
looks for `~/.local/share/claude/versions/<release>` and runs it when its
SHA-256 equals that commit, so an auto-updated default `claude` does not
refuse a delegation whose sealed release is still installed. The same
observed binary runs the task. Bytes that differ in that directory refuse as
`phase_harness_pin_mismatch` before preflight. Otherwise the preflight
observes the default entry point, and a release or digest other than the
sealed one refuses as `harness_changed_since_prepare` before any task text is
sent: prepare the delegation again on the installed release. Never point
`OPUS_BRIDGE_CLAUDE_PATH` at another binary to get past it; an explicit path is
Root's choice of binary and disables the versions-directory lookup.

## Opus incident discovery

Before preparing another Opus packet, or after Root confirms an understanding,
execution or review error, consult the task-family rows in the
[Opus evidence register](../../../../../docs/audits/scalens-opus-interaction-memory-20260910.md).
Read the relevant original adjudication and exact model/effort/harness/project
scope; the register is a discovery index, not a selectable lesson registry.
Keep Root/Brief/source/validator/environment causes separate from Worker causes,
and retain successful corrections alongside rejected turns and actual cost.
Pending findings remain provisional. Record reviewed feedback once and settle
truthful receipts through the existing loop; preserve a validator block rather
than manufacturing observations to complete settlement.

If the same still-applicable mechanism recurs after correction or a prevention
claim, follow [recurrence review](recurrence-review.md) before another exposed
packet. This Root instruction distinguishes accounted work from verified
prevention; it does not add an executable admission guard or activate a lesson.

Prepared settlement recovers assigned skill IDs from the validated compiler's
`stable_prefix.skills`; actor role text cannot omit an assigned skill.
Implementation still requires assigned Ponytail. For a truthful prose-only
packet, use `learning settle` with the original sealed preparation and observed
receipt. The standalone legacy `brief validate-attempt` retains its two-skill
contract and is not that recovery path. An event missing a required field must
return a typed rejection before recording; after fixing the event, replay the
same reviewed observation rather than manufacture a second attempt.

Use relevant evidence to design the next packet's contract and independent
checks. Do not copy the register wholesale into Worker context or use it to
bypass lesson selection, context limits or activation evidence. A model or
harness change requires checking applicability again. This reference adds
discovery and recording discipline, not automatic policy promotion or proof of ROI.

## Current H0 contract

### Directional experience

The additive `learning experience-record --event FILE` and
`learning experience-query --query FILE` commands store/query new exploratory
observations in `experience.sqlite3` under the same LearningCycle root.
The [schema and examples](../../../../../docs/architecture-experience.md)
bind the ordered setter/editor chain, executor and reviewers with roles,
requested/observed identity, prediction, outcome and separate cost fields.
The exact query is relevant history, not automatically comparable evidence.
Unknown observed effort remains unknown even when max was requested.
Failed attempts remain; a later success links its predecessor without replacing
it. Same-ID identical replay is a no-op; a conflicting payload is an error.
These commands neither modify the old ledger/lesson registry nor settle a
prepared attempt. They provide no route qualification or policy promotion.
Curate a relevant observation into a scoped card, record the proposed intervention and
prediction before a trial, and assess the outcome outside the Worker. Do not
paste the database or raw transcripts into every Brief.

For reviewed advice, `learning experience-capsule --history FILE --request FILE
--format json|text` calls pure Rust functions with no DB mutation. The
[capsule contract](../../../../../docs/architecture-experience-capsule.md)
defines closed card inputs, actual source IDs, exact-direction versus explicit
transfer hypotheses, deterministic whole-card selection and visible omissions.
Its byte budget covers selected canonical card payloads, not the full prompt.
The caller reviews advice meaning; the compiler validates structure and source
membership only. It never inserts advice into PreparedDelegation or activates
lessons. Model output ending at max_tokens without an artifact remains failed
delivery; reserve enough shared reasoning/output budget and do not infer model
incorrectness. See [preparation](../../../../../docs/architecture-experience-preparation.md)
for how dispatch incidents, task partitioning and formulation differ.

For repeated preparation, `learning experience-prepare --request FILE --catalog
FILE --format json|text` automatically loads the reviewed catalog's source IDs
from SQLite across families within the target project. It then reuses the capsule
compiler/renderer. Preserve its request/catalog/history digests and the selected
card IDs with the next attempt. This is catalog-driven retrieval, not discovery
of unseen lessons or modification of sealed prepared envelopes; see the
[implemented contract](../../../../../docs/architecture-experience-prepare-cli.md).

### Learning after every Worker result

Root gets better at decomposition and Worker choice without carrying history in
its context. Each result becomes, in this order of preference, a deterministic
brief check, a line of a small routing card, and only as a last resort budgeted
brief text.

**Capture.** After every accepted or rejected Worker result run `scalens
learning capture (--job ID | --luna-receipt FILE | --opencode-receipt FILE |
--cycle-refusal DIR --refusal-index N | --cycle-blocked DIR |
--bridge-refusal FILE)
--verdict accepted|revised|failed|abandoned --cause
worker|brief|source|validator|environment|unknown --task-family F [--lesson
TEXT]... [--hidden-oracle passed|failed|none] [--root-minutes N] [--commit SHA]
[--prior EXPERIENCE_ID] [--work-class C] [--rule-candidate]`. Root types only
the judgment. The command reads requested and observed model and effort, harness
release, wall time, list-price estimate, self-check and delivery from the
machine record (`<bridge-state>/jobs/<id>.json` with its invocation intent, or
the runner receipt; `--bridge-state` defaults to the bridge state directory) and
records a schema-1 row through the same append-only store as
`experience-record`. What the record does not carry stays `unknown`, and an
unobserved cost stays `null`: a missing intent leaves the harness release
unknown, and two exact IDs of the requested family leave the observed model
unknown. Root's own identity is not in the record, so the setter stays unknown.
The row cites its source as `source:<kind>:<id>`. Capturing the same source
again is refused unless `--prior` names one of its same-project rows; a first
capture with any prior refuses. That correction is tagged `corrects-prior`.
Card and ledger count one current judgment per machine source by generated
numeric revision, including sibling corrections and r9/r10. Historical foreign
correction edges cannot hide another source; every stored row remains readable.
Arbitrary manually authored IDs do not inherit capture supersession semantics.
Captured facts live in tags (`capture:`, `hidden-oracle:`, `self-check:`,
`work-class:`) and evidence references, and lessons are `lesson:` lines of the
summary. There is no schema migration: older rows stay readable and simply lack
these tags.

**Lint before dispatch.** `scalens brief lint --kind
bridge-job|codex-cell|opencode-cell|docs-only|any [--kind ...] [--rules FILE]
[--format text|json] FILE` checks the exact brief against
`plugins/scalens/assets/brief-lint-rules.json`. Exit 0 is clean; exit 1 lists
each finding with its line, the rule message and the cited evidence; exit 2 is
an input error (unknown kind, unreadable brief or rule file) and is never clean.
Fix the brief, not the rule. Rules are closed JSON: `id`, `applies_to`, 1..8
`checks` (`require`; `forbid` with optional `unless_same_line`; `value` with
`must_match`; `capture` with `conflict_line`), `message`, `evidence` (experience
IDs), `origin` and `covers_cards`. The file declares `owner: root`: a Worker
never edits it, and a change is reviewed like code. `capture --lesson ...
--rule-candidate` prints a skeleton whose empty `checks` fail validation until
Root writes the predicate. `scalens brief lint-rules [--state-root DIR]`
validates the file and reports, read-only, every rule that cites no stored row
or a missing one (exit 1).

**Card when decomposing.** `scalens learning card [--task-family F]
[--work-class C] [--project P] [--max-bytes N]` (default 1500, range
512..65536) prints one section per Worker family, never per exact version. Each
section gives observations and how many fall in the current release epoch;
accepted, revised, failed and abandoned counts; the weighted accept rate; median
wall time; hidden-oracle passes; the top two failure causes; the two strongest
lessons with their counts; and the task families and tags the family was
accepted on. A row older than the first observation of its family's current
registry release weighs half and is never dropped. Output is deterministic and
never exceeds the budget; families that do not fit are counted and left to
`experience-query`. The card is evidence, not a route: one anecdote never
changes routing, and the card never recommends a switch. Read it instead of the
ledger and query single rows on demand.

**Generated ledger.** `scalens learning ledger --format md [--project P]`
renders every stored row, marks superseded rows, and gives the current
per-family counts. It is a view for people; `docs/worker-trust-ledger.md`
remains the hand-kept historical ledger.

**Preparation skips checked cards.** A rule's `covers_cards` names the catalog
cards it now enforces. `experience-prepare` (`--lint-rules` defaults to the
shipped file) leaves those cards out of the brief text. It lists them under
`lint_excluded` in JSON or on stderr in text, and treats a covered required card
as delivered by its check. When no card is covered, the result is byte-identical
to before. An exclusion holds only if Root lints that brief before dispatch.

### Codex receipt path admission

Response-only and isolated-write dispatch both inspect the result path before
CLI/input probes or cell lifecycle admission. An occupied regular file, directory
or symlink, including a dangling link, refuses unchanged; an uninspectable path
also refuses. The final create-new write prevents later races from overwriting
existing output. Initial inspection is not an exclusive reservation and does
not prove that a later persistence failure happened before execution.

### Response-only Codex failure receipts

`scalens worker luna --route ID --receipt FILE ...` retains errors inside
the response-only dispatcher as schema-1 `status: failed` receipts, including
input/admission and post-exec attestation failures. CLI argument/route errors
before a `DispatchRequest` exists are outside this boundary. An occupied or
uninspectable receipt path refuses before probes and is preserved; if safe
failure persistence is impossible, the error reports the original cause and
`failure receipt lost`. Successful-receipt persistence errors are not retried.
Always give each attempt a fresh path; the precheck does not reserve it, while
atomic noclobber prevents overwriting a concurrent claimant.

`runner_wall_ms` measures monotonic dispatcher time before receipt persistence,
including preflight. Capture accepts only an integer u64; absent/invalid time
is null. Failed receipts retain available bindings, thread and terminal usage.
The bool `worker_process_launched` and its `worker-process:launched` ref mean
**exec was attempted**, not that spawn/model execution succeeded or a charge
occurred. A failed receipt's requested identity never becomes observed identity.
Capture keeps billing unknown and uses terminal usage only when attested usage
is absent or null. Root still assigns verdict/cause; neither receipt creation
nor capture activates advice, qualifies a route or proves final acceptance.

### Blocked preparation and direct bridge refusals

`learning capture --cycle-blocked DIR` reads an existing `Blocked` cycle with
one of its three known reasons: route-selection mismatch, preparation block or
brief-lint findings. The UUID, immutable packet/route and block bind the source;
no cycle is resumed, mutated or finished. Requested axes remain distinct from
unknown observed identity and costs. Same-source corrections follow the normal
numeric-revision rules and a blocked source may support Root-required advice.

`learning capture --bridge-refusal FILE` reads the bridge's strict private
`scalens.bridge-admission-refusal.v1` receipt. The UUID filename and canonical
request digest bind one real refused attempt; identical requests retried have
distinct UUIDs. A copied receipt with the same UUID is the same source.
Producer stages establish that the task-provider call was not attempted; they
do not claim that account/local probes were absent or free. Parse/unsafe-state,
replay and post-reservation failures remain outside the producer boundary.
Durable execution already has its failed job; capture one canonical view when
a cycle also retains its wrapper event. Persistence loss preserves the original
typed BridgeError and adds `admission_refusal_persistence_error` without a
pretend durable handle. This receipt contains no task/context/credential text,
observed-model assertion or inferred charge.

The [current boundary contract](../../../../../docs/product/scalens-admission-refusal-contract-20261002.md)
records owners, site placement and the independent producer/consumer checks.
These source flags are mutually exclusive with all other capture sources;
`--refusal-index` applies only to `--cycle-refusal` and `--bridge-state` only to
`--job`. Invalid schema/identity/state/source refuses before SQLite creation.

### Cycle admission refusals

The existing cycle owner keeps `admission_refusals` in `cycle.json` for the
proven pre-reservation codes `phase_source_epoch_mismatch` and
`cache_budget_exceeded`. Older records omit it and load with an empty list.
These refusals precede a job, request-key reservation, Worker and provider call;
cache admission may have collected separately eligible terminal caches.
Other submission errors can happen after reservation and are not labelled
no-launch admission events. Unsafe or occupied cycle destinations create no
refusal artifact. A failed journal write preserves the original typed refusal
and reports `cycle_refusal_persistence_error`; persistence is not claimed.

Root reads an event with `learning capture --cycle-refusal DIR --refusal-index N
--verdict failed --cause source --task-family F` (N is a positive, 1-based
ordinal). Source identity is cycle UUID plus ordinal, bound to the immutable
packet/route and the particular event. Retrying may clear `last_error` but
retains the events and their capture identity. Rerouting creates another cycle.
Requested model, effort and harness name come from the frozen route; observed
identity, release and all unmeasured cost stay unknown/null. Invalid schema,
code, action, timestamp, index or symlink refuses before the experience store
is created. Capture is a Root judgment, never route qualification.

Tests: `cycle_admission_capture`, `scalens_cycle` and the cycle persistence-loss
unit test. These synthetic checks make no live provider call.

### OpenCode recovery refusal receipts

`worker opencode ... --failure-receipt FILE` records errors after safe receipt
path checks, including missing database, harness/configuration and recovery
refusals. Both success and optional failure paths must be fresh and inspectable
before database reads or CLI probes. Existing recovered/rejected forms remain
readable; early refusals use schema-1 `status: failed` with the original error,
available error code, monotonic `runner_wall_ms` and requested dispatch facts.
`worker_process_launched` means the run call was attempted. Failed persistence
retains the original typed cause and exit code plus `failure receipt lost`.
Successful-receipt persistence does not retry a failure write.

Use `learning capture --opencode-receipt FILE` with Root's verdict and cause.
For failed recovery, terminal model/provider/effort and charges remain unknown;
requested fields and a measured u64 time remain available. Occupied paths,
errors before RecoveryRequest construction and an absent optional failure path
do not produce a new receipt. Receipt creation alone qualifies no route.

### Existing prepared observations

Every Root-adjudicated material attempt is settled before the next Brief.
Selection is limited to the same deployment, owner, project and policy
namespaces plus the exact provider, model, harness release, reasoning, agent
mode, Brief version and understanding policy.

Current activation needs at least two distinct logical packets and final
receipts with matching scope. A lesson also carries a cause, falsifier,
holdout, version, expiry and rollback. Recording an attempt never activates a
lesson. Expired, inactive, cross-namespace or scope-mismatched lessons are not
selected.

Selection first computes every applicable active lesson, then classifies how
each one is honoured. Machine-checked coverage costs no prompt bytes; every
other applicable lesson must travel as instruction text and is counted against
both the lesson limit and a finite byte budget.

| Coverage kind | What the ledger must show | Prompt cost |
| --- | --- | --- |
| `test` | The named record has `gate_covered`, a `gate_name` equal to the declared oracle, the lesson's exact scope, and the current input snapshot and epoch | none |
| `enforced_environment` | The named record carries a `security_lesson` counter-probe equal to the declared oracle, in the same scope, input snapshot and epoch | none |
| `understood_instruction` | A record in scope and on the current input whose accepted UnderstandingReceipt digest matches the declared oracle, with `sol_verdict: accept` and `initial_status: aligned` | full text |

A `coverage` entry binds `kind`, `lesson_version`, the scope digest, the input
snapshot digest, the source epoch, the enforcing `oracle` and the evidence
digest. Copying it to another lesson, another version or another scope is
rejected at activation and on every registry read.

Coverage is always judged against the input being prepared now, never against
history alone. The selection request carries `context_digest`, the relevant
source/context digest of the packet, and `prepare` checks it against the packet
itself, so a request cannot point old evidence at a Brief it was never proven
on. Each coverage entry records the check that produced its verdict:

| `reason` | Meaning |
| --- | --- |
| `verified` | Bound to this input and epoch, and the named oracle is in the ledger record |
| `not_declared` | The lesson declares no coverage |
| `unbound_input` | The request names no current input, so nothing can be compared |
| `stale_input` | The claim was proven on another source snapshot or epoch |
| `evidence_missing` | The named record is absent, out of scope or on another input |
| `oracle_mismatch` | The record exists but does not carry the named gate, probe or accepted receipt |

Anything other than `verified` degrades to instruction coverage, which is
injected or blocks on the budget. A sentence is never proof, and a passing gate
from a previous packet or source epoch never covers a new one.

A schema-v3 `LessonSelectionReceipt` lists every applicable lesson in
`coverage`, so nothing is dropped without a recorded reason. `status: ready`
selects exactly the instruction lessons and records `context_budget` with the
real byte cost of the injected text. Otherwise the receipt is
`status: blocked` with `lesson_capacity_conflict` (more than three instruction
lessons) or `lesson_context_budget_conflict` (the text exceeds
`LESSON_CONTEXT_BUDGET_BYTES`). `prepare` then emits `PreparationBlocked`,
creates no Brief or AttemptReceipt, and exits with code 3. The block is
pre-dispatch evidence, not a rejected Worker attempt. Schema-v1 and v2 receipts
inside already-persisted `PreparedDelegation` objects stay valid.

`settle` derives the applied lesson IDs and versions from the validated
`PreparedDelegation`; a Worker or direct ledger writer cannot claim them. The
derived set is the injected instruction text, because a machine-covered lesson
is enforced by its gate or environment rather than by the prompt. Historical
events without this attribution remain readable, but do not count as evidence
for or against a particular lesson's benefit.

H0 has only `active` and `inactive`. Here `active` means a Root-approved trial,
not a mandatory rule. The stronger lifecycle below belongs to future S08/H1
and must not be inferred as implemented runtime behavior.

## Preparation controls

Preparation controls are separate from lessons. A lesson is scoped, project
specific and selected from the registry; a control is a Root-approved
engineering instruction compiled into the Brief by role, versioned and hashed as
`prep-controls-v2`. Historical bound v1 envelopes remain readable.

The selection request's `task_role` decides the set mechanically through
`brief::preparation_control_scope`:

| `task_role` | Scope recorded | Controls bound |
| --- | --- | --- |
| `implementation` | `implementation` | `boundary-contract`, `independent-oracle`, `failure-paths`, `protected-oracle` |
| any other declared role | `non_implementation` | explicit empty list |
| absent | `unclassified_task_role` | explicit empty list |

The observable consequence is in the envelope, not in the model. The compiled
Brief carries a `preparation_controls` marker with the set version, scope,
digest and bound IDs, and `brief::assert_preparation_controls` refuses a
`PreparedDelegation` whose controls do not reproduce that marker, so the phase
call fails instead of running with the wrong set. An unclassified role is
recorded under its own name rather than being silently treated as an
implementation that received controls.

What each control asks for: bind the actual writer and reader of every value you
change; add one discriminating check that fails on a plausible wrong
implementation using inputs it did not choose; enumerate the exits before and
after an external call so an unknown cost is reported as unknown rather than
zero; and treat a Root-owned gate path named in a diagnostic as a Context
Request, never as a source grant.

These are instructions Root accepted from observed failures. They are not
comparable empirical claims about any model, they do not guarantee correctness,
and they replace no oracle. No project lesson is ever promoted into this set.

## Proposed lifecycle

Use five durable states and one computed flag:

| State | Meaning | Entry evidence | Exit |
| --- | --- | --- | --- |
| `candidate` | A causal hypothesis worth testing | Repeated comparable evidence or one safety counterexample | Reject or open a bounded trial |
| `trial` | Injected into a declared experiment cohort | Root decision, scope, holdout, expiry and rollback | Promote, narrow or retire |
| `default` | Normally applied inside its scope | Independent accepted attempts plus a holdout showing added downstream value without quality regression | Revalidate, narrow or retire |
| `guard` | Mandatory safety or correctness rule | Deterministic invariant and counter-probe; style or preference cannot qualify | Replace atomically or retire only with proof the invariant ended |
| `retired` | No longer applied | Expiry, counterevidence, supersession or scope removal | New version starts again as candidate |

`stale` is a computed flag over any non-retired state. It is not a sixth durable
state, which keeps the state machine small while preserving why the lesson is
out of date.

One successful use never promotes a lesson. That success may come from the
Worker, a better packet or chance. Promotion to `default` needs independent
attempts and a holdout without the lesson so Root can attribute the difference.

## Staleness

Each lesson binds an evidence epoch, applicability predicate, dependencies,
`expires_at`, revalidation oracle and `stale_behavior`.

A harness/model/skill/Brief/toolchain release change invalidates only lessons
that name that dependency. New counterevidence, expiry or a material quality or
cost drift also sets `stale`.

For a prompt-quality `trial` or `default`, stale behavior is “stop selecting
until revalidated.” For a safety `guard`, stale behavior is “block the affected
operation or route until the guard is replaced or re-proven.” A stale safety
rule never silently disappears.

Revalidation uses the cheapest discriminating check: deterministic
counter-probe for guards, or a small shadow/holdout cohort for behavior lessons.
Root records `keep | narrow | retire`; no lesson extends its own expiry.

## Dynamic lesson selection

Dynamic `N` is only for optional experimental improvements. Mandatory machine
guards are outside `N`. A validated ordinary rule also cannot be discarded to
save context. When mandatory rules do not fit or conflict, the selector stops
the packet and proposes consolidation, scope narrowing or task splitting.

H0 already refuses the silent top-N: the lesson count is an output of coverage
and the byte budget, and an overflow blocks preparation instead of truncating
the list. The budget is currently the fixed `LESSON_CONTEXT_BUDGET_BYTES`
constant. A request-carried `lesson_context_budget_bytes`, an emergency cap and
benefit-minus-cost ranking of experimental lessons remain proposed, not
implemented.

The receipt records the budget, each inclusion/exclusion reason and the ordered
set digest. The result may contain zero, one or several lessons. Count is an
output of the budget and evidence, not a routing constant.

## Comparable evidence and honest cost

The bridge profile advises only from its own exact cohort: project, provider,
harness, harness release, observed model, effective effort and phase. Provider
and harness are their own identities, because a release string does not say who
ran the turn. Three observations in that cohort are needed before a
recommendation or an injected note appears. Untyped legacy calls, a different
project, a different release and an accepted understanding turn all stay
readable history and change nothing automatically. Trading lessons therefore
stay inside trading projects by construction.

Nothing in a cohort is borrowed from the request. The cohort model is a model
that actually answered: a turn with no observed model, or with more than one,
is excluded rather than credited with the model it asked for. The prepared model
must equal the observed one, the prepared reasoning must be present and equal to
the effective effort, and the phase must be a typed delegation phase. An
incomplete legacy binding — no provider, no harness, no reasoning, or only the
requested effort — is excluded under its own named reason instead of being
completed from the request.

Root's review records the failure cause as `worker`, `brief`, `source`,
`validator` or `environment`, so a Brief or source defect is not scored against
the Worker. A money-affecting claim needs a mutation probe that names the Root
oracle and the requested target, and separately reports the mutant it actually
built: `mutant_target`, `baseline_source_digest` and `mutant_source_digest`. The
verdict is derived, never asserted. It counts only when the executed target
equals the requested one, the mutated source differs from the baseline, the
mutant compiled, and a named behavioural assertion of that same oracle failed.
Missing, unbound, wrong-target, unapplied, unrelated and compilation-only
evidence are recorded verbatim and stay unproven; probes written before the
identity binding existed stay readable as `identity_unbound`.

A post-output contract check refuses a turn that already ran. The refusal is
durable and attributed (`cause: validator`, the failing code and the stage), and
it keeps the observed model, token and cache usage, list-price estimate,
preflight utilization reading and duration of the attempt. Such a record can be
scored as rejected, and can never be recorded as an accepted execution.

Cost stays classified: an observed API charge, an account utilization percentage
and a local list-price estimate are separate fields that are never summed. The
utilization number is a preflight reading of the whole account taken before the
turn started, reported as `preflight_account_utilization_percent`; this task's
own quota consumption is not measurable from it and stays unknown. A field
nobody recorded is reported as unknown rather than zero; the older unclassified
`provider_cost_usd` cannot stand beside the classified fields, and the legacy
`subscription_quota_percent` name means the same preflight reading and cannot be
recorded alongside the new one. `is_correction_turn` is derived from the typed
phase, so resuming a session for execution is not a correction and an untyped
legacy turn stays unknown. Correction turns, rejected output tokens and Root
review time are preserved, including for a failed attempt.

## Evaluation report

`scalens learning evaluate-lessons` is a read-only decision aid. For each
registry lesson it reports the Root-owned source-error evidence, distinct
attributed attempts, outcomes with and without the lesson, counterevidence,
expiry/dependency drift and a possible deterministic-guard replacement.

The recommendation vocabulary is `keep | narrow | retire | guard_candidate`.
The command cannot activate, deactivate or extend a lesson, and an expired or
dependency-stale lesson cannot receive `guard_candidate`. Root reviews the
evidence and performs any lifecycle change separately.

## Rework

One rebrief repairs one likely communication defect while bounding loops and
hidden cost. The rebrief gets a fresh selector call, PreparedDelegation and
session when its bound inputs change. A clarification of the same frozen inputs
may resume the unaccepted understanding session, with a distinct durable request
key and explicit rebrief count; it never changes an accepted envelope.

If it fails again, settle the second attempt and stop that packet. Root then
classifies the cause:

- ambiguous scope: split or rewrite as a new packet;
- missing evidence: add one named source and issue a new packet;
- route/tool mismatch: qualify or choose a different proven route;
- product decision: return the consequence to the owner;
- safety or unknown effect: stop the affected operation.

A new packet after diagnosis is a replanned branch with a fresh budget, not an
unbounded third retry of the same attempt.

## Incomplete output

An output-limit finish is rejected and retained byte-for-byte as evidence.
Apply none of a partial artifact. If durable evidence proves no effect, Root may
issue one fresh strict-subset packet with unchanged intent and gates. A second
output limit, an indivisible unit or exhausted budget switches to another
proven contained-write route or stops; it never starts recursive retries.

## Durable job state

A durable job moves through five states and nothing writes them besides the
frozen `scalens.durable-job-state.v1` contract in
`docs/product/scalens-fsm-20260910.md`:

| Event | From | Result |
| --- | --- | --- |
| A new request is submitted | no record | `queued`, durable before anything is launched |
| A worker claims it under the lease it holds | `queued` | `running` |
| The worker could not be launched | `queued` | `failed`, launch error kept, no cost observed |
| The delegation returned its result | `running` | `completed`, result object kept |
| The worker failed or panicked | `running` | `failed`, keeping the usage that attempt observed |
| Capturing the worker lease proved the owner is gone | `running` | `interrupted`, never dispatched again |

`completed` means the bridge delivered a result. It is not acceptance: a
delivered result stays unaccepted until Root judges it, and no runtime path
promotes delivery into a verdict. Any other event is refused without touching
the record, so a terminal job is never rewound and never re-executed.

Every read is validated. A record that is not a job object, declares another
schema, carries another job identity than the one requested, carries an unknown
state string, or is `completed` without a result object is refused by its exact
file path and left byte for byte as it is - in retrieval, in the detached
worker, in a replayed request key, in the failure backlog and in the read-only
storage accounting alike. Nothing repairs, deletes, adopts or retries such a
record, and the work it blocks stays refused. Valid schema-1 records stay
readable: a field added later is optional, actual costs and extra metadata are
preserved, and a legacy call is never asked for a newer prepared binding.
`key-<digest>.json` is the submission index, has its own schema and is never
read as a job record.

New submissions persist a schema-2 index in `reserved` state before the queued
record, then mark it `ready` before launch. Repeating the same key and arguments
can finish a reserved publication under the original job ID, creation time and
cache admission proof. It does not repeat admission or pruning. A matching
queued record is adopted unchanged; conflicting evidence is refused. A `ready`
or historical two-field index whose job is missing is refused, because that
job may already have executed. An unreadable index is not absence and never
authorizes a new admission. Existing schema-1 jobs and legacy indexes remain
readable.

Recovery claims only what is proven. Capturing the worker lease is the proof
that a running job lost its owner; a silent heartbeat is a diagnostic and moves
nothing on its own, and an interrupted job records no finish time and no
invented cost. Once publication is ready, `queued` is never retried on a timer:
the explicit `job-run` command can claim that same job under its worker lease.
Repeating a published request key returns the same job through the same
validated read, without a second admission, dispatch or provider call.

Status says `running for` only for a running job with a valid start and no end.
A terminal job without a finish, or invalid/backward timestamps, has unknown
duration; no timestamp is invented. A validated invocation handle also reports
`launch_observation`: `launched`, `launch_failed`, `not_launched`,
`not_observed`, or `unknown`. It comes from the identity-checked immutable
outcome; absent older fields stay unknown and malformed evidence refuses.
`absent_intent` remains separate. The legacy `model_invoked` field is a
conservative admission fact derived from intent, not a confirmed process launch.
This diagnostic never changes redispatch admission or proves a model reply.

```
scalens opus job-run --state-dir DIR --job-id UUID
```

That is the detached worker entry point a submission spawns; it dispatches
queued work only and returns without a provider call for anything else. Its
public regressions:

```
cd apps/session-command-center-preview
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 \
  cargo test --offline --locked --lib --test opus_jobs_fsm --test opus_failures \
  --test opus_mcp --test opus_failure_workflow --test storage_budget \
  --test cell_release_recovery --test opus_prepared_phase
```

## One command sequence: `scalens cycle`

`scalens cycle` runs one prepared (R2) Opus delegation as one durable command
sequence, so Root does not assemble file paths, session IDs or JSON-RPC calls by
hand. It calls the same functions as `route select`, `learning prepare`, `brief
lint --kind bridge-job`, `start_claude_job`, `get_claude_job`, `learning
accept-understanding` and `learning capture --job`, and repeats none of their
validation. The prepared-delegation, receipt, settlement, billing, quota,
harness identity and worktree contracts are unchanged; the cycle composes them.

```
scalens cycle start --packet FILE --selection-request FILE --skills-root DIR \
  --work-class CLASS [--skill NAME]... [--manifest FILE] [--signals FILE] \
  [--lint-rules FILE] [--cwd DIR] [--cycle-dir DIR]
scalens cycle status CYCLE [--json]
scalens cycle wait CYCLE [--timeout-seconds N] [--interval-seconds N] [--json]
scalens cycle accept CYCLE [--prior-conflicts N]
scalens cycle reject CYCLE --reason TEXT
scalens cycle resume CYCLE
scalens cycle continue CYCLE [--json]
scalens cycle finish CYCLE --verdict accepted|revised|failed|abandoned --cause C \
  --task-family F [--lesson TEXT]... [--hidden-oracle passed|failed|none] \
  [--root-minutes N] [--commit SHA]
```

`CYCLE` is the cycle ID, which resolves under `<bridge state>/cycles/`, or the
cycle directory. `--bridge-state DIR` selects another bridge state, and
`--state-root DIR` on `start` another learning state. The selection request names
the prepared route as `runtime_host_route_id`. `--work-class` must select an Opus
Worker at that route's effort. `--cwd` is the source checkout and defaults to the
current directory.

The cycle directory is mode 0700 and its files 0600. It holds `cycle.json`,
`prepared.json`, `brief.md`, `lint.json`, `understanding-receipt.json`,
`sealed.json` and `capture.json`, or `preparation-blocked.json` instead.
`cycle.json` (`scalens.cycle.v1`) binds each file by SHA-256. It also records:

- the packet digest and the route;
- the job IDs and the session;
- the state and every transition with its UTC time.

A file that no longer matches its digest is refused, never adopted.

| Event | From | To |
| --- | --- | --- |
| Route, preparation and lint pass (`start`) | none | `prepared` |
| Route mismatch, `PreparationBlocked` or lint findings (`start`) | none | `blocked`, typed reason, final |
| Understanding dispatched (`start`, `resume`) | `prepared` | `understanding_running` |
| Job completed and one receipt extracted (`status`) | `understanding_running` | `understanding_ready` |
| Job failed or interrupted, or no single receipt (`status`) | `understanding_running` | `understanding_failed`, job error code |
| Root accepts (`accept`) | `understanding_ready` | `sealed` |
| Root rejects (`reject`) | `understanding_ready` | `abandoned` |
| Execution dispatched in the same session (`accept`, `resume`) | `sealed` | `execution_running` |
| Job completed (`status`) | `execution_running` | `execution_ready` |
| Job failed or interrupted (`status`) | `execution_running` | `execution_failed`, job error code |
| Root continues once (`continue`) | `execution_failed` | `execution_running`, previous job kept in `execution_attempts` |
| Root's judgment captured (`finish`) | `execution_ready`, `execution_failed`, `understanding_failed`, `abandoned` | `captured`, final |

Any other transition is refused with exit 2 and the current state; nothing
changes. `start` exits 0 once the understanding turn is dispatched, 1 on lint
findings, and 3 on `PreparationBlocked` or a route mismatch. Neither blocked case
dispatches anything. `wait` exits 4 when its timeout expires with the job
still running. The other commands exit 0, or 2 on a refusal or an error.

- **No auto-accept.** `accept` is the only way into `sealed`. It is Root's
  judgment after comparing the receipt with the answers frozen before dispatch.
  `status` reports whether the receipt validates against the packet; that report
  is not acceptance.
- **Recovery without a provider call.** `status` reads only job records, so it is
  safe to repeat after a lost session, a crash or a laptop that slept. It writes
  only when a job moved. Every write is a temporary file plus an atomic rename
  under the per-cycle lock. After a crash the previous valid record remains, and
  `status` names the next command. If the bridge refuses a dispatch, the cycle
  stays `prepared` or `sealed` with `last_error`. `resume` repeats that dispatch
  under the same request key, `scalens-cycle:<id>:<phase>`, so the bridge returns
  the job it already has and never dispatches twice.
- **Wait instead of polling.** `wait` repeats `status` every
  `--interval-seconds` (default 15, 1–300) until the cycle leaves
  `understanding_running` or `execution_running`, or until
  `--timeout-seconds` (default 1800, 0–43200) have been spent pausing. It prints
  what `status` prints; `--json` adds `wait.timed_out` and
  `wait.waited_seconds`. A timeout exits 4 and changes nothing: the job keeps
  running, and nothing is cancelled, retried or signalled. The cycle lock is
  released between polls. In Claude Code, run it as a background command so
  Root is notified once instead of spending tokens on every poll. `scalens
  opus job-wait --job-id UUID [--state-dir DIR]` does the same for one job
  started with `start_claude_job` outside a cycle.
- **Continue an interrupted execution once, only on Root's command.**
  `continue` dispatches the same sealed delegation again in the same Claude
  session and retained worktree, with a fixed `CONTINUATION` context that names
  the stopped job and its error code, under the request key
  `scalens-cycle:<id>:execution-continuation-1`. It is allowed only from
  `execution_failed` with error code `job_interrupted`, `claude_timeout`,
  `claude_output_too_large` or `claude_output_incomplete`, a recorded
  understanding `session_id`, a retained worktree and no earlier continuation;
  every other case is refused with exit 2 and writes nothing. The stopped job
  moves unchanged into `execution_attempts` for audit, and `finish` captures
  the continuation. `status`, `wait` and `finish` never continue on their own
  (pattern from t3code `RestartContinuation`: continue once, only with a strong
  native session reference).
- **Provider retry time.** A bridge error may carry `details.retry_after`, an
  RFC3339 UTC time rounded up to the second, or no such key
  (`subscription_quota_reserve`: the latest known reset of every window at or
  over the threshold, absent when any of them is unknown;
  `provider_cooldown_active` and a recorded 429: the shared pause end; the raw
  `Retry-After` header stays in `retry_after_header`). The cycle copies it into
  the job reference or `last_error`; `status` prints `retry after <time>`,
  `next_action` starts with `wait until <time>, then`, and `resume` and
  `continue` refuse before that time. A value that is not RFC3339 fails closed.
  Nothing retries automatically.
- **Redacted failure text.** Before a failed job is persisted, the bridge
  redacts its error `message` and every string in `details`: URL credentials,
  queries and fragments, `Bearer`/`Basic` values, values of keys naming a key,
  token, secret, password, authorization, cookie or credential (a JSON value
  under such a key entirely), and bare `sk-`/`gh*_` keys; control characters
  are dropped and the text is bounded to 4096 characters. Claude Code, cargo and
  git stderr are redacted where they enter an error, as is the rejection
  message in the delegation journal. Error codes, token counts, submitted
  arguments and the raw private invocation evidence are unchanged.
- **One judgment per job.** `finish` captures the execution job, or the
  understanding job when nothing executed. If a crash hit after the capture, the
  job already has exactly one row, and `finish` adopts it only when its validated
  judgment and source binding match the requested verdict, cause, family,
  ordered lessons, oracle, Root minutes and commit. Differences or missing or
  ambiguous mandatory legacy facts refuse with `finish_judgment_conflict`,
  naming safe field names and the existing ID without exposing private payload
  or changing cycle/capture/database bytes. Optional null remains unknown, never
  zero. A second `finish` is refused. To correct a row, use
  `learning capture --job ID --prior ID`.
- **Root keeps the effects.** The cycle prints the retained worktree. It never
  merges, commits, pushes or removes it, and never changes the route, model or
  effort after `start`.

Its public regressions:

```
cd apps/session-command-center-preview
cargo test --offline --locked --test scalens_cycle
cargo test --offline --locked --lib cycle::tests
```

## Open jobs after a crash

`scalens opus open-jobs --state-dir DIR` lists every durable job that is not
terminal, plus every job record that cannot be read, so Root sees open work
without knowing its UUID. It is read-only: it takes no lock, never calls `get`,
repeats and cancels nothing, and publishes no submitted arguments. `open_kind`
names the uncertainty instead of resolving it: `launch_unproven` for `queued`
(nothing durable proves whether its worker started), `owner_unverified` for
`running` (only `get_claude_job` or `scalens cycle status` can prove the owner
gone and reconcile it to `interrupted`) and `unreadable_record` with the error
code and path. Unlike `opus failures`, one unreadable record never hides the
others.

## Durable failure backlog

Failed jobs are recorded durably and stay recorded. The backlog is the view of
the ones Root has not closed yet:

```
scalens opus failures --state-dir DIR
scalens opus review-failure --state-dir DIR --job-id UUID --review FILE
```

The review JSON carries `failure_digest`, `cause`, `state`, `correction`,
`evidence` (an array of strings) and `prevention_reference`. `state` is
`investigate` or `verified_prevention`, and only a matching
`verified_prevention` closes a backlog item. Closing removes it from the open
backlog and removes nothing from history: the failure record and its reviews are
retained afterwards, and a changed failure resurfaces against its new digest.
The public projection and the full private error digest differ deliberately.

A backlog entry is a failed job, not a proven Worker coding mistake. Root's
review records the cause as `worker`, `brief`, `source`, `validator` or
`environment`, and records nothing when the evidence does not decide: an
unknown cause stays `unknown` rather than defaulting to Root, the Brief or the
environment. A durable provider exception likewise keeps only the observed usage
and model with `unknown` attribution until Root has evidence. Do not build a
second incident registry beside this one.

## Storage admission

New durable Opus jobs apply the accepted common Rust budget after idempotent
retrieval and before job/provider creation: 8 GiB project cache budget, 12 GiB
disk reserve and 1 GiB next-job headroom. Both synchronous and durable execution
hold a stable shared lease outside the deleted caches; collection requires its
exclusive side. This is checkpoint admission, not a continuous filesystem quota.

```
scalens storage plan --state-dir DIR --source-root DIR
scalens storage enforce --state-dir DIR --source-root DIR
```

`plan` is read-only; `enforce` evicts oldest eligible terminal caches only when
needed. Optional `--cache-bytes N`, `--disk-reserve-bytes N` and
`--job-headroom-bytes N` set an explicit operation budget. Both print accounting
and exit 3 when blocked. Logical cache bytes and measured free disk stay
separate. An in-scope entry whose size cannot be read blocks admission on its
own, independently of its cache class, except a refused symlink whose target
is deliberately not followed. An unmeasured ordinary directory is never
counted as zero, while an absent one is a known zero and unreadable free space
blocks the same way. Blocking is not a statement about ownership: an already
owned cell may report an unknown size and still stay owned, preserved and
uncollected. Unknown/foreign/active caches, source, worktrees, jobs and receipts are
preserved; Root checkout targets are measured but never automatically removed.
Do not sweep targets by age alone or delete worktrees to reclaim build caches.

The Opus state and each cell store account separately for their project's
caches. Their default 8 GiB budgets are not summed into a global host cap;
several stores can retain more. Each admission still observes free space on the
actual volume with its disk reserve and next-job headroom.

Primary dev/test profiles use `debug=0`, `incremental=false`. Reuse the primary
target for Root verification; preserve the release and needed helper binaries.
DSH and Luna write dispatch now apply the same bounded lifecycle in their cell
store before launching the adapter. The former shell entry is not a second
controller; Rust owns the budget and build settings, including subprocesses.

```
scalens storage cells plan --store-root DIR --source-root DIR
scalens storage cells enforce --store-root DIR --source-root DIR
```

Optional `--cell-root DIR` protects the requesting cell. The same three byte
budget flags are supported. New cells record ownership before any Cargo command
is dispatched. Marker initialization precedes publication of that ownership:
a failed start rolls back only its own markers and preserves the previous
terminal record or its absence. A marker-only legacy directory is still
nonempty and cannot be adopted. Unreadable subtrees become named unknown plan
entries and block admission plus cleanup. Collection preserves the directory;
for nonstandard cache names it also retains the existing exact marker so later
build payload remains discoverable and accounted for.

Cargo may not mark a precreated target, so the controller initializes only empty,
proven build surfaces before dispatching Cargo or qualification builds. Existing
unmarked content is never adopted. DSH launch plans and Luna write environments
set `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0` and
`CARGO_PROFILE_TEST_DEBUG=0`.

Store-owned `.orch-cells/<cell-name>` holds a stable activity lease and lifecycle
record outside Worker writable paths. Schema 2 binds the actual filesystem cell
identity as well as its path and source project. A replaced cell, symlinked
anchor, unknown owner or unreadable subtree cannot confer deletion authority.
Hidden workspaces are accounted for. An uncontained/legacy dispatch invalidates
prior terminal eligibility while preserving usage. Historical cells and schema 1
records stay report-only until explicit verified recovery.

Collection empties only eligible generated targets, preserves the build surface
for reopen, and rechecks under the actual dispatch lease. Same-cell overlapping
checks are refused; a later check may resume after the lease is released. A
terminal-state write failure is reported alongside, never instead of, the
original result and known usage. This does not qualify beta Flash or create a
continuous running-process disk quota.
