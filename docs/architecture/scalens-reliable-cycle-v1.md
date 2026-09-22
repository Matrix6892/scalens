# Reliable Scalens cycle — accepted implementation, 2026-09-22

The Product Owner explicitly accepted the plan in task
`01a0c867-0184-72c0-a14a-55ab390b3b2d` and requested implementation.
One bounded task must pass preparation, execution/recovery, independent checks,
Root acceptance and existing learning. This authorizes the bounded current Opus
bridge cycle below, not general H1 orchestration, new providers or a GUI.
One Worker at a time, no descendants. Existing billing, identity, finite budgets,
source isolation and Root acceptance remain authoritative.

## Observable contract

- Prepare a frozen project copy, with a short navigation map and readable allowed
  source, consumers and tests. Writes stay limited to exact assigned paths.
  Secret/Root gate access is never added. Readiness proves declared mechanical
  prerequisites; a missing semantic fact remains a named Context Request.
- CLI, MCP and durable jobs use the same Rust application owner. Transports do
  not own execution rules. Reuse current prepared envelopes, job FSM, receipts,
  profile and learning stores. Do not add a second learning ledger.
- Record effect intent before an external effect and the observed outcome after
  it. An unknown outcome never authorizes an automatic second invocation.
- Delivered, technically checked, Root accepted and learning-recorded are
  distinct facts. A Worker cannot author Root's acceptance or private gate.
- Preserve bounded full output evidence as well as the final provider result;
  preserve partial output and worktree after failure. Unknown usage stays unknown.
- Known mechanical failure mechanisms become executable checks. Advice is an
  experiment, not verified prevention. Repeated retrieval/review/learning must
  not duplicate execution, observations or cost.

## Frozen delivery order

1. Inventory inherited work; independently verify reusable candidates. Establish
   current full gate and preserve dirty source. Historical handoffs are evidence.
2. Extract `opus::execution` from MCP without changing existing wire behavior.
   MCP and jobs call it directly. Prove common execution with deterministic
   provider substitution using existing test infrastructure; preserve E3.
3. Bind actual workplace readiness and execution policy, early epoch admission,
   shared provider availability, output persistence and crash-safe job submission.
4. Compose the bounded cycle with external Root understanding/acceptance,
   Root-owned fixed checks, and idempotent settlement/experience ingestion.
5. Full gate, mutation checks, release/activation, then three sequential useful
   real tasks. Only after that retire the old ad hoc wave controllers.

## A: application extraction contract (scalens.execution.v1)

Owner: `opus::execution`. Input: the existing delegation argument object plus
the bridge ProfileStore; output: existing result object or BridgeError unchanged.
Public entry: `ExecutionService::new(ProfileStore)` and
`execute(&mut self, &serde_json::Map<String, serde_json::Value>)`.
`record_provider_failure` belongs here; preserve its old public MCP path as a
re-export. Move execution-only helpers here. Share strict argument parsing in
one small private module if necessary; do not duplicate parsing or make the
application import MCP. `jobs::run` calls ExecutionService, never McpServer.
MCP remains the JSON-RPC adapter, E3 fixture owner, feedback/finalization adapter.
It keeps public construction, initialization and profile_store compatibility.

This slice changes ownership, not readiness, state format, quotas or grants.
Keep existing checks in their observed order. All existing suites must pass.
No new dependency or generic repository framework. A fake provider in existing
test infrastructure is test evidence, never live route qualification.

Root-frozen distinguishing cases:
1. Invalid prepared envelope: same exact error from application and MCP, no
   provider call. MCP retains its protocol/error wrapping.
2. Already failed job: calling jobs::run again leaves bytes and job_id unchanged,
   makes zero provider calls. Removing MCP from the path must preserve this.
3. Provider output followed by validation failure: original failure and observed
   cost survive through the common owner; delivery never implies acceptance.

## B: provider seam and durable submission recovery (scalens.job-recovery.v1)

This bounded slice follows A. It introduces only the two provider operations
actually consumed by the application: subscription preflight and one call.
`ExecutionProvider` in `opus::execution` has `preflight(&mut self)` returning
`ClaudePreflight` and `call(&mut self, &ClaudeRequest, &ClaudePreflight)` returning
`ClaudeResponse`, both with `BridgeError`. The production adapter delegates to
the existing guarded Claude functions. `ExecutionService::new(ProfileStore)`
keeps production behavior; `with_provider(ProfileStore, provider)` permits a
controlled Rust test adapter. No environment variable, CLI flag or MCP argument
may select an unchecked provider. Existing service checks still run around it.

`jobs::run_with_executor(state, id, executor)` accepts one `FnOnce` over the
delegation argument map, returning the existing result/error. `jobs::run` uses
this same lifecycle and the production ExecutionService. The worker lease and
durable claimed record precede invoking the callback. Terminal or interrupted
replay never invokes it. This is a narrow application seam, not a second FSM.

Submission uses an additive versioned key index: schema 2, `submission_state`
equal to `reserved` or `ready`, `job_id`, `request_digest`, `created_at` and
`cache_admission`. The last two fields retain the original admission evidence
and creation time across a crash before the queued record. Reserved recovery
copies them exactly rather than pruning again or manufacturing new historical
proof. A matching existing queued record must also match these fields. This
clarification was issued in B's single understanding rebrief before execution.
Persist a reserved index with
the assigned job ID and exact request digest before writing the queued record;
mark the index ready durably before spawning. With the same key and arguments,
a reserved index may finish creating its missing queued record under the same
ID, or adopt its matching queued record. A ready or legacy index whose job is
missing must refuse, never recreate. A mismatched record/digest or malformed
index also refuses without changing evidence. A legacy valid two-field index
remains readable. All source/storage admission guards must pass before the
reservation is written. Repeated ready submission returns the same job and
does not launch again. A queued job with uncertain launch can be explicitly run
by its existing ID; the claim lease ensures at most one execution. A running
owner lost after invocation stays interrupted/unknown, never auto-retried.

| Observed state + event | Guard | Durable next state and effect |
| --- | --- | --- |
| no index + submit | exact request and admission pass | reserved index, queued job, ready index, then launch |
| reserved + repeated submit | same digest; absent or matching queued job | finish the same publication and launch; no new ID |
| ready/legacy + repeated submit | same digest and readable matching job | return existing job; no launch |
| ready/legacy + missing job | outcome cannot be established | refuse unchanged; no reconstruction |
| queued + run same ID | exclusive worker lease | persist running before invoking executor once |
| running + owner proven gone | worker lease acquired | persist interrupted; outcome unknown; no invocation |
| terminal + run/retrieve | valid record | return unchanged; no invocation |

Malformed or conflicting input refuses without rewriting either lifecycle.

Root-frozen distinguishing cases:
1. Failure after reserved index but before job record: same request reconstructs
   the same ID; changed arguments conflict; no extra ID or external invocation.
2. Failure after queued record but before ready index: matching record finishes
   publication; mismatched record stays untouched and refuses.
3. Ready index with missing job refuses. It cannot distinguish deletion after
   execution from incomplete storage, so no new effect is authorized.
4. Real application with controlled provider returns delivered output, then
   jobs replay calls the provider zero additional times. Controlled failure or
   owner loss after claim also cannot invoke it a second time.
5. Existing billing/model/phase/permission errors and historical jobs remain
   unchanged. Fake-provider evidence never qualifies a real route or acceptance.

Root owns all build/test execution. The Worker edits only the frozen source
surface and public tests, with no descendants. Readiness, cooldown, complete
stream capture and Root acceptance/learning compose in later bounded slices.

## Readiness investigation for the following slice

Observed source race: execution checks the prepared epoch, then performs live
preflight, then creates the isolated worktree. Worktree creation checks that
source stays stable during copying, but currently does not compare its own
observed epoch to the prepared epoch. A primary change during preflight can
therefore yield a stable but wrong snapshot. The repair must bind the actually
copied source to the prepared epoch, including the check at snapshot creation.
Independent case: the controlled preflight changes one source file; invocation
must remain zero and return a stale-source refusal. Resumed execution still
uses its original retained snapshot after legitimate primary changes.

Readiness must check task-declared native capabilities, files/dependencies,
working directories and check ownership on that actual snapshot. Inspection of
a proposed path list is not proof of a usable workspace or semantic understanding.
Root-only gate sources need actual read denials, not only a sentence in a brief.
The existing edit-only policy contract will be updated for the current harness
and shared ExecutionService before its bounded implementation is dispatched.

## Incident corpus and independent oracles

### C: bound workplace and edit-only execution (scalens.workplace.v1)

After B, add optional `execution_binding.execution_policy = "edit_only_v1"`
and optional `execution_binding.workplace`. Absent fields retain historical
behavior; null/unknown policies and malformed specifications refuse. The full
prepared envelope already binds these bytes across understanding, sealing,
resume and correction. A changed policy/specification needs new preparation.
The pure typed policy belongs beside existing execution policies, not in MCP.
`ClaudeRequest` carries optional `execution_policy` and default-empty
`read_denied_paths`; its existing camelCase serialization maps these to
`executionPolicy` and `readDeniedPaths`. Missing fields deserialize as legacy.

The workplace object has exactly: `schema_version: 1`, `working_directory`
(repository-relative, with `.` for root), `required_files` (up to 64 literal
relative regular-file paths), `required_tools` (up to 5 names from Read, Glob,
Grep, Edit, Write), `cargo_manifests` (up to 8 relative Cargo.toml paths),
`protected_read_paths` (up to 64 literal relative files/directories),
`check_owner: "root"`. All lists are required, may be empty, and contain unique
entries. A workplace specification requires explicit edit_only_v1. Source
reads cover the frozen project except protected paths and existing credential
denials; writes still cover only the already bound writable paths. A required
file or write grant overlapping a protected read path is contradictory and
refused. Skills remain readable but protected from writes. Paths may not escape
through symlinks, traversal or permission patterns; special files refuse.

Readiness owner `opus::workplace` verifies the actual isolated snapshot before
each model call. It checks the existing working directory against the bound
relative one, opens declared regular files for reading, compares required tools
to the prospective execution tool set, and runs each declared Cargo dependency
probe as a bounded controller command: `cargo metadata --locked --offline
--format-version 1 --manifest-path SNAPSHOT/PATH`. The process uses the snapshot
cwd, has a finite timeout/output budget, and must succeed. Missing cargo or
unavailable offline dependencies is a typed pre-model refusal. No build, test,
download or shell is granted to the Worker. Root remains owner of actual tests.
During understanding, the prospective tool check grants no present Edit/Write:
the actual phase still offers only Read/Glob/Grep. Readiness is mechanical,
never evidence of semantic understanding.

Close the observed epoch race at snapshot creation: the epoch the worktree
actually copied must equal the prepared epoch, not merely remain stable while
copying. Keep the public legacy snapshot function; add a pinned entry or
equivalent narrow parameter without changing historic serialization. A resume
checks its pinned snapshot and bound policy, not the advancing primary source.

edit_only_v1 rejects workflow/fanout/web combinations that need excluded tools.
Its actual argv and permission settings expose Read/Glob/Grep and, only for
nonempty execution/correction writes, Edit/Write. Bash, Agent, Workflow, Web
and MCP execution escapes are absent. Keep sandbox, credentials, exact model,
post-output scope/fingerprint and protected-skill guards. Read denials belong
in native permissions and sandbox settings. Make only the current call's exact
scratch readable; never grant its parent or sibling scratch. This extends the
[earlier tools proposal](scalens-opus-tools-v1.md) through ExecutionService and
the current pinned harness; the old draft's MCP ownership is superseded.

Before invocation, persist a private readiness receipt outside the worktree.
Publish it as `workplace_readiness` plus its evidence path in the result. Bind
the prepared envelope, source epoch, actual snapshot baseline/path, harness
release, current/prospective tool sets, configuration digest and the observed
prerequisite outcomes. A digest computed without the generated per-call scratch
path is explicitly a normalized configuration digest; it is never described
as a captured native invocation. Bind the exact read denials and write grants
separately and retain Root's real native qualification requirement. Cargo
metadata probes use a chosen 30-second bound and 1 MiB combined output cap per
manifest. A failed prerequisite returns
`workplace_not_ready` with a concrete reason and next action; retained worktree
evidence survives. The prompt gets a short navigation map from required paths,
protected-path names, write scope and Root check ownership; recheck its budget.

Independent cases: missing regular file, special file, unavailable required
tool, missing cargo/offline dependency and wrong cwd all yield zero model
invocations. A fake preflight that changes primary bytes is refused at snapshot
creation. A valid snapshot with a later primary change can resume. Changing
policy/spec on resume refuses. Captured native configuration has exact scoped
edits and read denials with no shell. Old packets/tests remain valid. Root's
final native canaries must also confirm real tool behavior; fake evidence alone
does not qualify the harness.

| Mechanism | Owner | Required observation |
| --- | --- | --- |
| P02/P08 incomplete source / unavailable tools | workplace preparation | real snapshot readable; declared missing prerequisite blocks before inference |
| stale initial source epoch | jobs + snapshot | no new admission for stale source; replay and resume keep original identity |
| profile journal contention | profile store | transient lock records once; expiry bounded; original error preserved |
| subscription 429 | admission | shared pause survives restart; no storm and no guard bypass |
| final addendum or timed-out stream | provider evidence | earlier output survives; incomplete delivery cannot be accepted |
| crash between job/index/outcome writes | durable jobs | same key cannot produce duplicate external effect; unknown preserved |
| delivery incorrectly counted as accepted | cycle + learning | Root verdict required; replay cannot duplicate cost |

For each changed mechanism Root runs its public-consumer control/regression and
a deliberate mutant where practical, then the full repository gate. Final gate
runs outside the Worker writable workspace. Pin real model/harness/runtime on
live checks, measure attempts/Root interventions/time and reported usage, and
keep subscription monetary cost unknown. Three canaries must finish with no
manual infrastructure repair; failures remain trial evidence and are corrected
before restarting the sequence. Existing one-rebrief/one-correction limits hold.

## Following delivery evidence slice: investigation already grounded in source

`claude::run_process` currently returns only an error on timeout or stream-guard
failure, discarding its collected stdout/stderr. In its receive loop a message
carrying an error also drops that message's bytes. A later timeout can overwrite
the first observed error. These are concrete provider-adapter failure mechanisms,
separate from job publication and from missing final model text.

The next bounded delivery slice must preserve the first cause and durably capture
the task invocation's bounded stdout/stderr outside the Worker workspace, before
parsing can reject them. Credential/preflight output is outside that capture.
Persist invocation intent before launching the task process and expose its
evidence handle on both successful delivery and failure. A retained partial
stream is evidence, not accepted output. Missing final result and process death
must preserve the same invocation identity and the retained worktree; a reader
does not launch anything. Native byte/chunk boundaries must not corrupt UTF-8.
Keep the current aggregate output bound and record truncation explicitly.

Shared 429 handling must include status preflight, task preflight and any stale
preflight refresh inside the production adapter. It must preserve HTTP status
and Retry-After evidence without credentials, persist a bounded cooldown, and
allow only one recovery probe under the shared owner. An alternative transport
or script must not evade that pause. Unknown outcome still forbids repeating the
task process; metadata publication or retrieval is never another model call.

This investigation does not claim either mechanism is implemented or verified.
Freeze its exact interfaces and bounded probe policy before dispatch.

### D1: task invocation evidence (scalens.invocation-evidence.v1)

The next implementation packet isolates stream delivery from shared 429 policy.
Its current consumers are ExecutionService, the native Claude adapter and durable
job retrieval. It adds no new provider, transport-selectable test adapter, job
state machine or experience store. Internal interfaces may be narrowed during
understanding; the following observable contract is fixed by Root.

- Give each application invocation one immutable UUID and a private evidence
  directory below `ProfileStore.state_dir/invocations/`. A durable job uses its
  existing job UUID, supplied through a Rust-only execution entry; synchronous
  CLI/MCP execution allocates a fresh UUID. Callers cannot supply an evidence
  path through delegation JSON. Existing public execution/provider entry points
  remain compatible. Keep the provider seam usable by deterministic Rust tests.
- Before the native task process is launched, durably write its invocation
  intent and create its two raw output files. The intent binds invocation/job
  identity, delegation/session/phase, prepared digest when present, retained
  worktree, requested model, harness release and creation time. Record observed
  launch failure separately from an unknown launch outcome. Record no raw prompt,
  environment, OAuth material, preflight or credential-command output here.
- A claimed job has a deterministic evidence locator before its executor is
  called. Retrieval exposes `invocation_evidence` with that locator and the
  observed capture state, including an explicit absent-intent state. Legacy
  jobs remain readable. A killed controller cannot orphan already captured task
  bytes from its job ID, and inspecting evidence never launches or retries work.
- Persist stdout/stderr bytes incrementally, before stream parsing can reject
  them. Keep an existing aggregate 8,000,000-byte retained-byte cap across both files, enforcing it
  before allocation/write, and preserve the prefix of the chunk that reaches
  the cap. Mark truncation explicitly; do not count unobserved remaining bytes.
  Preserve each stream's byte order and split UTF-8 characters. Parse complete
  lines from bytes, rather than converting arbitrary chunks separately.
- Timeout, malformed/final-message loss, stream guard rejection, nonzero exit,
  pipe error and controller death preserve available output and the worktree.
  Persist the first observed failure and retain later persistence/cleanup errors
  as secondary facts. No timeout or finalization error replaces an earlier model,
  permission or stream-guard refusal. Kill/reap the owned process group once;
  closing pipes and reader threads must not hang on inherited child handles.
- Record an observed terminal process outcome when available, distinct from
  successful parsed delivery. An intent without terminal observation stays
  unknown; it is never proof that no process ran. Publication/retrieval retries
  may finish metadata with the same identity but cannot repeat the task process.
  No synthesized token count or positive acceptance accompanies partial output.
- Successful result objects and structured failure details carry the same
  `invocation_evidence` handle. The handle binds metadata and raw-file paths;
  bounded output remains on disk, outside the Worker workspace. Directory mode
  is 0700, files 0600; refuse symlink/special-file/occupied-identity conflicts
  without rewriting them. Capture failure before launch blocks invocation;
  capture failure after launch stops it and preserves original evidence/cause.
- Cargo metadata and other non-task commands keep C's own bounds and never enter
  task evidence. Native real-route canaries remain necessary; controlled process
  fixtures do not qualify a model route.

Root distinguishing cases: a controlled native process emits a multibyte JSON
line in separate writes, then exits successfully; it must parse identically to
one write. Another writes a visible prefix and sleeps beyond its bound; its
timeout returns that exact durable prefix. A guard-rejected line keeps its bytes
and error even when termination crosses the time bound. Combined stdout/stderr
overflow retains at most 8,000,000 bytes and marks truncation. A process/controller killed
after one flushed chunk remains locatable from the original job ID after
recovery, with zero replay invocations. Missing final JSON never becomes parsed
delivery. An unreadable capture destination causes zero native task launches.

Root runs private controls against the real process and job consumers, including
a compiled mutant removing partial capture or first-cause preservation. This
packet does not claim the shared cooldown or full accepted cycle is finished.

Root's single D1 understanding clarification: “MiB” above was an inaccurate
Root label for the existing 8,000,000-byte native output cap; preserve that exact
cap. Sync each retained chunk before parsing, and sync directory publication
before launch/outcome acknowledgement. If outcome publication fails after
observed output, retain its usage/output through existing failure accounting and
report evidence-write failure; do not hide incomplete evidence behind ordinary
success. Earlier provider/guard failures remain first. This was a brief
clarification, not a Worker implementation defect.

Root already reproduced the UTF-8 failure against B's primary source with a real
bounded local process: stdout retains `€`, while the callback receives three
replacement characters after separate pipe writes. The private test compiled
and failed its exact character-preservation assertion (1 failed, 74 filtered).
Evidence: `d-delivery/utf8-red.log`; temporary test injection was removed and the
source restored byte-for-byte. No model invocation was used for reproduction.

### Composition decisions to preserve for the remaining slice

The bounded cycle should reuse prepared envelopes, `jobs::start/get`, the job
executor seam, `LearningCycle::settle` and `record_experience`. Its private record
stores references and checkpoints; it is not another experience ledger or a
replacement job FSM. Expose one application owner through CLI/MCP and report the
next legal action from persisted facts. Root supplies semantic understanding and
acceptance decisions; the controller assembles their existing receipt schemas.

- Persist a stable request key before each phase submission, so a crash before
  recording the returned job ID resolves through B's existing index. A lost
  task outcome never becomes permission to call the model again.
- Bind task invocation evidence to its durable job before the external task
  starts. Otherwise an interrupted job can retain raw output on disk without a
  way to locate it. A narrow Rust-only job identity input to ExecutionService is
  preferable to ambient environment state or a fake-provider transport flag.
- Root freezes executable check recipes and their inputs outside the Worker
  writable area. Bind technical check receipts and Root acceptance to the exact
  artifact fingerprint. A subsequent Root or Worker code change invalidates the
  earlier check and acceptance eligibility; preserve revision provenance.
- Delivered, checked, accepted and learning-recorded are distinct facts. No
  successful tool exit, model text or caller-supplied `accepted` boolean alone
  can replace the Root decision and its bound technical evidence.
- Before settlement, persist the exact closure payloads, IDs and timestamp.
  Retry `settle` and SQLite ingestion with those same bytes after a crash. Never
  generate a new timestamp, observation or cost merely because metadata
  publication was interrupted. Any non-idempotent feedback writer also needs a
  keyed append before it can join automatic closure.
- Preserve raw usage reports and counter scope. A session-total estimate is
  observed once; incompatible or unreconciled counters yield an unknown total.
  A linked metadata revision is not a new provider invocation. Gate failures,
  provider failures, Root fixture defects and brief defects remain distinct.
- Keep the existing one-rebrief/one-correction caps and one active Worker.
  Root's time waiting to review is not another model call. A cycle using this
  owner must close its accepted/rejected accounting before admitting its next
  packet; historical jobs remain readable through existing compatible tools.
- Prove the complete path with a controlled provider and real local checkpoint,
  check and learning consumers first. Then run the three real useful tasks; do
  not count A/B implementation delegations as those final canaries.

These are composition requirements, not an implemented API or a new dispatch
packet. Exact operation shapes and the cheapest bounded check workspace must be
frozen against the delivered C/D interfaces before implementation.

## Inherited inventory

- `0d6214aa-3074-4017-9a92-8fb14f18f936`: journal candidate delivered, awaiting
  current independent regression/integration at the start of this task.
- `0f5bb2cb-35b7-49a5-9253-9a93e28767c4`: source navigation delivered, not yet
  integrated; metadata-only read-only navigation is not full workplace readiness.
- `fcc6c4f8-2b4b-40b6-9b29-4d8ddbad3540`: timeout after 1800 seconds, partial
  coordinator patch retained. Workspace-readiness patch calls missing helpers;
  never treat the partial work as a complete delivery.
- `cab37a20-2631-4a57-859c-f60aed520f2f`: permission-refused prior work. Its six
  useful regressions already appear in primary source; do not order them again.

Initial Root full gate: 496 passed, 0 failed, 1 ignored; Clippy, release,
activation and 97 XML definitions GREEN. This is a baseline, not final evidence.
The inherited shared Cargo target initially reused a candidate library: the new
journal regression was green with unmodified primary source. Touching lib.rs and
rebuilding made its exact attempt_cost_recorded assertion RED (3 pass/1 fail).
Root will rebuild from current primary source before final acceptance. No
candidate-worktree build may share this target during the current cycle.
Private artifacts: `~/.codex/tmp/scalens-reliability-20260922/`.

## Accepted implementation checkpoints

Cost ingestion finding from A's real retained session: native top-level
`telemetry.usage` is per turn, whereas `model_usage` and the reported
`total_cost_usd_estimate` are cumulative across that session. Output tokens
27091 + 7858 + 118229 equal final model_usage 153178; estimates progressed
3.4604455, 3.9910015, 12.7384525 USD. Summing those three estimates would double
count. Preserve raw observations and scope; use the final cumulative value once
for this complete packet, or a verified monotonic delta for individual turns.
A reset/unknown counter lineage stays unknown. These are list-price estimates,
not subscription charges. Automatic closure must test this case and metadata
replay separately from new model invocations.

A is integrated and accepted: exact Opus 5/xhigh, Claude Code 2.1.278, no
descendants or permission errors. The unchanged delegation body now belongs to
ExecutionService; MCP/CLI/jobs consumer checks passed (67 targeted tests).
Root full gate after integration: 511 passed, 0 failed, 1 ignored, Clippy,
release, activation and 98 XML definitions GREEN. This includes the independently
verified journal contention, future understanding write-scope and early epoch
admission regressions. No full-cycle/live-canary acceptance is claimed yet.

B is integrated and accepted after Root repaired a retained source gap with
`record_exists(&index)?`: an unreadable existing index cannot be treated as
absence. Root's original test fixture raced the cache scanner by creating temp
state inside the measured target; that validator defect was fixed separately.
111 targeted checks and full gate 526 passed/1 ignored, Clippy/release/activation
and 99 XML definitions GREEN. Removing the index guard compiled and failed the
independent behavioral assertion. Three model turns, no model correction turn;
feedback, formal settlement and one SQLite experience are recorded before C.
B counter observations do not fully reconcile: summed turn output is 239615,
final session modelUsage output is 249357. Preserve both and mark lineage
reconciliation unknown. Final session list-price estimate is observed once;
metadata correction never creates another call or charge.
