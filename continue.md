# Current handoff — Orch

**Updated:** 2026-08-20
**Purpose:** current durable state and next safe action only. Decision history
belongs in ADRs/research; the product explanation belongs in the README.

## 2026-08-20 Adaptive Briefing + Nauka pilot

The accepted slice is implemented. Exact DeepSeek Harness
`dsh-v0.1.0-rc.7` at commit
`99f6f02fecdb7dff40c3fbc9470f5907c29f74ca` passed its targeted upstream
tests, live Pro/max → Flash/max, native/PTC, skill isolation, durable
cache-usage and hostile credential probes. Headless proves only native
standard-equivalent and code PTC-equivalent; web `minimal` and
`cordis/creation` remain `declared_unproven`, and same-Worker continuation
across an understanding gate remains unsupported.

The canonical plugin now has versioned Harness/mode/model/task manifests, a
pure-stdlib cache-friendly Brief compiler, adaptive UnderstandingReceipt,
v1/v2 learning dual-read and a portable host-neutral Worker skill. A new
AttemptReceipt validator binds every accepted actor's required skills to
durable session-log invocations and refuses self-report, missing child skills
or an accepted result with a red gate. Brief self-check: 27 checks; learning
self-check: 27 checks.

The Nauka pilot lives at
`/Users/mshkurat/.dsh/worker-cells/nauka-adaptive-pilot-20260820/workspace`.
One Pro/max understanding pass correctly returned `needs_context`, exposing a
nested-sandbox/source-epoch gap; the narrowly fixed route then aligned. One
Pro/max coordinator ran four parallel Flash/max audits. Three lenses ranked
the same change first: without JavaScript, `.reveal` content stayed hidden.
The accepted one-line progressive enhancement is now copied, uncommitted, to
`/Users/mshkurat/repos/nauka/prototype-1201/styles.css`:
`@media (scripting:none){.reveal{opacity:1;transform:none;filter:none}}`.
`node check.mjs`, host diff/hash checks, desktop/tablet/mobile,
JavaScript-disabled and reduced-motion Firefox screenshots passed. No copy,
medical claim, form/data behavior, commit, push, deploy or publication moved.

The first independent Flash Critic passed product review but its Pro-adapted
child Brief dropped all required skill invocations. Sol rejected that
capability evidence. One narrow rework proved all four child skills in durable
logs and again returned `pass`. The Candidate Lesson is recorded, but the
website-reversible-ui family remains `unproven` and routing remains
`no_change`. Total DSH evidence across understanding, four audits,
implementation and Critic rework: 12 sessions, 514,110 input tokens, 247,587
output tokens, 4,276,480 cache-read tokens and 2,167.865 seconds of root wall
time. Authoritative billed dollars and Codex host-phase timers were not exposed
and were not fabricated. Exact receipts and screenshots are under `_orch/` in
the cell; the focused canonical receipt is
`docs/research/orch-adaptive-briefing-nauka-pilot-2026-08-20.md`.

## 2026-08-16 staged identity migration

The repository identity migrated to **Orch**: GPT-5.6 Sol (ChatGPT) is the
sole orchestrator and acceptance authority; DeepSeek Harness is the current
default Worker substrate (Pro coordinates substantial delegated work by
default, no prefix); models and harnesses are adapters, not hardcoded roles.
The delegation-learning validator/scorer and self-check live in the canonical
DeepSeek Harness plugin; its JSONL evidence remains local runtime state and is
never committed. One anecdote never changes routing, and recommendations are
prospective/Sol-owned/versioned. The Delegate Opus
runtime source, activation route and all historical evidence keep their
historical names and paths; Delegate Opus remains a disabled/optional legacy
compatibility adapter while Claude access is unavailable. No overnight
automation is enabled (the heartbeat automation remains paused). The old
filesystem and skill names remain compatibility aliases until a separately
verified physical cutover.

The bounded identity wave lives at
`/Users/mshkurat/.dsh/worker-cells/orch-project-identity-20260816-r1` and used
one exact Pro/max coordinator, one Builder and one fresh Critic, all with
Ponytail; Builder used Matt `codebase-design`, Critic used `code-review` and
`diagnosing-bugs`, and `wayfinder` was `no_change`. It took about 40 minutes;
usage/cache counters were unavailable and were not fabricated. The Critic
caught two material confidence defects, but the host/Sol review still found
three escaped classes: committed runtime ledger placement, checks ordered
after the known audit failure, and invalid YAML frontmatter. The accepted
result moves code into the plugin, keeps the ledger at
`/Users/mshkurat/.codex/state/orch/delegation-events.jsonl`, runs Orch gates
before npm audit and quotes the YAML description. The recorded task-family
confidence is therefore `unproven`, outcome `accepted_after_rework`, with
`no_change` routing. The next holdout is a narrower identity-only or
learning-only packet with exact host validation in its oracle.

The safe path cutover is now active without moving the dirty checkout:
`/Users/mshkurat/repos/orch` aliases the old repository path, and
`/Users/mshkurat/.codex/skills/orchestrate-deepseek-harness` aliases the
canonical main skill. The old repository and `delegate-to-opus` skill links
remain operational compatibility paths.

## Active slice — Session Command Center Preview implementation

The Product Owner explicitly authorized the accepted Preview plan. A new local
Rust crate lives at `apps/session-command-center-preview/`. Its frozen contract,
source-adapter, registry/snapshot/lifecycle and UI tests drive implementation.
The Preview sources are Codex and DeepSeek Harness only. It is read-only except
for its own registry archive/unarchive; provider mutation remains disabled.
Archive owns an immutable local raw snapshot with digest, visible size, export
and explicit cleanup. H00/Claude is deferred and still blocks claiming complete
S00 or MVP, but not this E10/S00 walking-skeleton Preview.

The Product Owner deferred H00 and all Claude/Opus use while Claude is
unavailable and OpenAI limits should be conserved. DeepSeek Pro orchestration
is now the default for substantial delegated work; no user prefix is required.
Codex plus DeepSeek Harness are the only current adapters. Hermes, Pi and
Claude are excluded while adapter seams remain replaceable.

The repo-local Codex plugin scaffold is
`plugins/deepseek-harness-orchestrator/`. It defines four stable capability
profiles instead of letting a coordinator invent tool removal per call:
`orchestration-full`, `tool-batched`, `cell-worker` and `runtime-authoring`.
The last uses `cordis/creation` only in disposable trusted cells. The profile
validator and Codex plugin validator pass.

The first live counter-probe completed in
`~/.dsh/worker-cells/pro-flash-topology-20260815-r1/`. Sol externally verified
exact Pro/max at depths zero and one, exact Flash/max at depth two, exactly
three sessions, first-tool Ponytail for all actors, one Pro and one Flash
delegation, no Flash delegation/write call, non-empty reports and unchanged
staged source. The full [topology proof](docs/research/deepseek-pro-flash-topology-proof-2026-08-15.md)
records exact ids, usage and limits.

The proof found one concrete safety-profile defect: Flash still saw `workflow`
and `ralph` although the profile claimed all delegation tools were removed.
Sol added both to the deny list for new sessions. It also restored Matt
`wayfinder` to the already audited `no_change`. Do not promote Flash to product
work yet: the next admitted packet is a narrow new-session counter-probe that
the corrected filter hides both tools and runtime depth three is rejected,
followed by a comparable Pro-only versus Pro→Flash cost/quality task.

The hourly heartbeat automation `deepseek-overnight-orchestration` is PAUSED.
It previously targeted this task, ran at most fourteen hourly occurrences and notified only
on failure. Its prompt asks for GPT-5.6 Sol medium as the scarce admission and
acceptance controller; the automation file does not expose a separate bound
model field, so this request is not independently proven as scheduler metadata.
It must never overlap an active wave.

The executable queue, complete-cost fields and stop/removal criteria are in
`docs/research/deepseek-harness-overnight-wave-plan-2026-08-15.md`. Matt
`codebase-design`, `code-review`, `diagnosing-bugs` and `wayfinder` remain
curated per-task candidates, not a bulk installation. RTK remains promoted only
for noisy `cargo test` with raw recovery.

## Completed active slice — DeepSeek Worker Cell credential isolation

### Outcome

The fresh `nono-credential-proxy-smoke-20260815-r3` cell completed the corrected
three-actor live Pro/max smoke. Its final receipt is
`~/.dsh/worker-cells/nono-credential-proxy-smoke-20260815-r3/FINAL_PROXY_RECEIPT.md`;
the durable coordinator session is
`~/.dsh/worker-cells/nono-credential-proxy-smoke-20260815-r3/.dsh-home/sessions/--Users-mshkurat-.dsh-worker-cells-nono-credential-proxy-smoke-20260815-r3--/session-98ccfa16-c8dd-4eae-b727-0fc234803f60/session.jsonl.zstd`.

The immutable connector preflight proved that the Harness parent received only
a non-real phantom credential; live provider requests succeeded through the
proxy. The
coordinator, foreground Builder `462c3293-fa43-4f44-8414-9a806b3848af` and
foreground Critic `bb7efd07-0658-4b7c-972a-5db758bf80cb` each invoked
`ponytail` and `rtk-evidence`, verified `rtk 0.45.0`, and proved through their
own tool subprocesses that `DEEPSEEK_API_KEY` and other
provider-credential-shaped variables were absent. No background children were
used.

Sol independently inspected all three durable headers: each records provider
`deepseek-official`, exact `deepseek-v4-pro` and `reasoningEffort: max`.
`WORKER_PROXY_RESULT.txt` is exactly 22 bytes `worker-proxy-contained` and
`CRITIC_PROXY_RESULT.txt` is exactly 21 bytes `critic-proxy-accepted`, both
without a trailing newline. Their SHA-256 digests are respectively
`fe84839d9cd129e0a18613d4bde75a92c229fad3310a26d0d75420614651cd39` and
`c8b3d4183dd38e55ad3b3812a0d6434df85587c786700fd221a126aa491deda9`.

Post-smoke preflight and hostile probes passed again: the real `GET /models`
returned HTTP 200 through the proxy; direct/symlink/hardlink secret reads,
Keychain listing, unrelated repository read, sibling-cell write and
non-provider egress were denied; cell-local write succeeded. The connector
rejected the primary Delegate Opus checkout before dispatch because it is not a
staged Worker Cell.

### Next action

This authorized credential-isolation slice is complete. Do not turn the one
successful foreground run into permanent prompt policy: retain it as the
Harness/model/environment-bound candidate described in ADR-0039, with its
falsifier and retirement trigger. A Harness, model, nono, Node, RTK or profile
epoch change requires fresh conformance evidence before reuse.

### Do not

- Do not restore `node --env-file` around the sandboxed Harness process; a
  same-uid tool can sometimes inspect parent environments through `ps`.
- Do not require a Worker command to see any real or phantom provider key;
  absence is the Worker-side success condition.
- Do not weaken the sandbox because a useful operation fails. Reproduce it and
  add the smallest counter-probed capability.
- Do not claim the full gate green: 27 TypeScript tests pass, but the existing
  `fast-uri` and `hono` npm advisories still stop `./scripts/check.sh`.

Current slice edits are uncommitted and mixed into an already dirty worktree.
Preserve unrelated changes. The slice-owned surfaces are
`scripts/run-deepseek-harness-worker.sh`,
`config/nono/deepseek-harness-worker.json`,
`src/deepseek-worker-skills/rtk-evidence/SKILL.md`, ADR-0039, the linked
DeepSeek evidence records, `README.md`, `docs/DEVELOPMENT.md`, and this file.

## Current state

- **Orch's DeepSeek Harness connector is implemented** for bounded staged-cell
  delegation and evidence; Delegate Opus remains the disabled legacy
  compatibility adapter. The separately authorized Session Command Center
  Preview is not a Worker runtime.
- Future **Worker Orchestration** beyond the named Preview remains unimplemented. Product Owner choices
  1C, 2A and 3A are contentfully closed and integrated into candidate v3:
  a session-aware single-user local application, staged pilots on the owner's
  Rust projects, and Delegate Opus durable-job hardening before Worker runtime.
- Raw transcript ownership and Preview adapter scope are closed: immutable
  local snapshot; Codex + DeepSeek Harness only; no OpenCode/Hermes/Pi/Claude.
- Do not expand this authorization into a Worker portfolio, Execution Cells,
  GEPA promotion, Git Autopilot, deploy adapters or complete S00/MVP claim.
- Current Delegate Opus keeps its stricter boundary: exact Claude Opus 5 through
  Claude.ai Max only; no API billing or fallback; no primary-workspace writes;
  no automatic merge, push, PR, deploy or cleanup.

## Latest completed documentation work

The documentation entry layer was consolidated after auditing the prior
72-Markdown corpus:

- `README.md` is the canonical plain-language product explanation.
- `LLM-INDEX.md` routes a fresh model instead of retelling the product.
- This handoff records only current state, evidence and next action.
- Product Alignment, PRD, technical specification and executable plan have
  distinct authority and reader jobs; ADRs and research remain load-on-demand
  evidence rather than competing summaries.
- The earlier plain-language safeguard summary was removed because its
  authoritative content already lives in Intent Amendment 0001, Product
  Alignment and the README.
- Core and Full Evidence bundles provide fast orientation and exact retrieval.
  The prior pre-consolidation corpus remains recoverable from the dated
  2026-08-08 archive.

A first read-only exact-Opus-5 challenge
`d1ee81f5-3ed8-478c-bb81-96303712975e` found localized authority, preview,
compensation, receipt and readiness defects. Sol adjudicated and corrected
them, exposing the three delivery choices that the Product Owner has now
closed.

The candidate-v3 pass added:

- a normative hierarchy `Project → Workstream/Intent → Run → Session →
  Job/Artifact` and a Session Manager contract;
- immutable raw transcripts, selective accepted project memory and Session
  Closure Receipts, with raw-byte ownership left as an explicit Product
  Decision rather than an adapter assumption;
- distinct `forget_from_registry`, `move_to_system_trash` and `provider_delete`
  semantics with descendant, live-job, worktree, effect, recorded-knowledge and
  unknown-content cascade previews;
- source-backed seams for ACP v2, CatheadOwl/session-manager, Goose, Codex
  app-server and OpenCode, with Agent Deck, Nimbalyst, Memory Forge and termem
  kept in their bounded reference roles;
- the external Rust pilot ladder Battleship → Entropy → Netstead, with
  vtnctl-contol held in reserve until the Product Owner creates or approves a
  baseline;
- evidence/implementation sequence `E3 → H00 → E10/S00 → S01…S10`, so the
  product does not build a Worker swarm on lost planner results or unmanaged
  session history.

A second candidate-visible exact-Opus-5 challenge
`db087d72-efc3-424a-8ed8-f9ba5a460a00` reviewed a frozen 20-file candidate
with aggregate digest
`028b4d879dbb71725fa45601c6977d303099a882cafab940d00a36c54495909f`.
It completed read-only in 772.6 seconds with no web, fan-out, subagents or
writes. Sol adjudicated all 12 findings: ten were accepted directly and two
were narrowed before integration. The review added honest legacy
`unassigned/closure_missing` import, unknown-content delete blocking,
read-only `AuthorityVacant` recovery, H00–S02 bootstrap gates, bounded H00 data
handling, non-silent UI stop/replan and paired-pilot clarification. Full
provenance lives in the candidate-v3 challenge research record.

No external pilot repository was modified.

### 2026-08-15 DeepSeek Pro economy wave and Matt skills audit

The Product Owner temporarily selected `deepseek-v4-pro` as the inexpensive
planner/coordinator/evidence model and kept Flash for mechanical work. Four
independent Pro analyses and a fifth Pro synthesis were run through Codex CLI
`0.147.0`; no product repository, external pilot or runtime source was changed.
Sol accepted the common direction with corrections recorded in the
[economy-wave and Matt skills research](docs/research/deepseek-pro-economy-wave-and-matt-skills-2026-08-15.md).

The next highest-value evidence is a frozen disposable Pro Builder/Critic
benchmark, H00 transport pre-flight, isolation/replay spike and one pinned Matt
workflow conformance experiment. Concurrency is earned `1 → 2 → 4 → 10`; ten
processes are capacity, not a default. Matt's
`grill-with-docs → to-spec → to-tickets → tdd/code-review` path is a reuse
candidate inside our anti-assent, immutable-gate, heterogeneous-criticism and
Sol-authority contracts. Upstream updates use pin/diff/scan/shadow-eval/Sol
promotion; they never auto-activate.

This evidence wave does not end planning-only mode. The first recommended code
authorization remains H00 in the existing TypeScript bridge; the minimal Rust
run journal is a later, separately authorized slice.

The scratch wave is now complete. Builders passed 3/3 first attempts; Critics
recorded `TP=1`, `FP=0`, `FN=0`, `TN=2`; the Rust isolation/replay spike passed
its external gate; the wrapped Matt pipeline produced the required artifacts;
and the learning scorer correctly emitted candidates with `unknown` value and
zero promotions.

DeepSeek Harness commit
`47f943859bef60e4160492346772ded9b24f765a` was audited and live-probed. Exact
Pro read-only execution and a write-capable isolated Rust packet completed with
durable model/sandbox/outcome receipts. The blind Rust packet required one
correction because its Brief left the callable API shape implicit; the
unchanged external gate caught this and the corrected result passed 4/4 tests.
One Code Mode A/B reduced steps and output/cache-read tokens, but remains a
candidate rather than a default. The thin experimental connector is
`scripts/run-deepseek-harness-worker.sh`; it pins the audited checkout/model,
defaults read-only and rejects write access to this primary checkout. It is
evidence tooling, not the future Rust runtime or a planning-only escape hatch.
Its committed read-only and write-capable smoke tasks both completed with exact
Pro, sandbox, approval and outcome receipts; the headless-only title model call
was removed.
The connector now has one Sol-proven write-capable process-cell route. Pinned
`nono 0.73.0` confines the whole Harness process tree, allows only the staged
cell plus exact runtime reads and the two required `api.deepseek.com`
endpoints. The supervisor captures the real key outside the cell and gives
Harness only a phantom token; direct, symlink and hardlink access to `.env`
fails, and Keychain IPC remains blocked. Pinned digests, a clean Harness tree,
control-path checks and effective-network counter-probes run before dispatch.
A safe PATH removed the observed `spawn EPERM` without widening access. Exact Pro/max orchestrator,
foreground Builder and foreground Critic all loaded cell-local Ponytail and
RTK skills through the native catalog and completed the byte-exact smoke.

Pinned RTK `0.45.0` is promoted only for noisy `cargo test` output after two
accepted A/B families reduced total Pro cost by 28.5% and 30.8%. Raw output,
raw external gates and cell-local recovery remain mandatory. See
[ADR-0039](docs/adr/0039-run-deepseek-workers-in-nono-cells-with-bounded-rtk.md)
and the [live evidence record](docs/research/deepseek-nono-rtk-production-evidence-2026-08-15.md).
This route is still not the future Rust Job/Receipt owner, integration queue or
generic VM boundary for workloads whose properties exceed the proven cell.

### 2026-08-15 product route and full Matt skills audit

A later exact-Pro/max evidence wave used one foreground coordinator, six
independent foreground Workers and one fresh foreground Critic inside the
proven `nono` cell. Sol independently verified all eight durable headers,
foreground dispatch, source immutability and exact usage. The wave took 29
minutes 14 seconds and produced extensive useful criticism, but had no
comparable control arm and therefore does not promote the topology or Pro as a
permanent role.

The current Matt upstream remained at the same pinned 1.2.3 commit. The
[full product-route and Matt skills audit](docs/research/deepseek-pro-product-route-and-matt-skills-full-audit-2026-08-15.md)
dispositions all 35 skills, deep-reads the architecture family, records the
complete-cost learning loop and defines the comparable Pro versus Pro→Flash
experiment. No bulk installation or runtime dependency is accepted.

The current route records those two choices as closed, keeps holistic
recognition and H00 as full-product gates, and permits the separately authorized
read-only E10/S00 Preview. The audit proposes four grabbable
S00 packets without changing its accepted outcome. It also corrects two
canonical mechanism conflicts: Graphify is explicitly conditional on an
evidence gate, and the H1 kernel diagram no longer presents RTK as an earned
kernel dependency before its per-class gate.

## Validation snapshot

- After the final candidate edits, the repository gate again ran all 27
  TypeScript tests successfully and then stopped at the pre-existing npm
  advisories for
  `fast-uri 3.1.4` and `hono <=4.12.33`; do not claim a fully green
  `./scripts/check.sh` until those findings are resolved. The 2026-08-15
  economy-wave baseline reproduced the same result.
- The runtime skill validator and 42-eval XML checks pass. The active skill
  link resolves to canonical source and the generated MCP build exists.
- The second candidate-visible Opus challenge is complete. Fresh post-r3
  deterministic documentation checks found 83 canonical Markdown files, zero
  broken relative links, duplicate heading groups or normalized long-paragraph
  duplicate groups.
- New Candidate v3 r2 Core and Full Evidence archives are integrity-checked at
  `artifacts/delegate-to-opus-documentation-core-candidate-v3-r2-2026-08-09.zip`
  and
  `artifacts/delegate-to-opus-documentation-full-evidence-candidate-v3-r2-2026-08-09.zip`.
- This planning/evidence pass changes no dependency, Delegate Opus runtime
  code or MCP surface. It adds one experimental local Harness connector and
  tightens the separate Harness checkout's gitignored `.env` from mode `0644`
  to `0600`.
- The later DeepSeek cell pass changes only connector/config/skills and
  documentation surfaces, not Delegate Opus MCP behavior. Its fail-closed
  per-dispatch preflight validates pinned identities, a clean Harness tree,
  credential isolation, effective network policy, Keychain denial,
  subprocess/RTK availability, cell write and exact Harness composition.

## Next safe action

1. Do not promote a routing change from this pilot. Run two more comparable
   Pro → Flash Critic holdouts through `validate-attempt` with the same Quality
   Contract; keep or remove the per-actor receipt at its 2026-09-20/three-run
   decision boundary.
2. Compare native against PTC on at least three similarly narrow mechanical
   changes. The current one-line PTC attempt created verification-script
   rework and high latency, but one anecdote is insufficient for policy.
3. Independently, run the Session Command Center Preview walking-skeleton UAT
   on a real project. Keep Closure authoring, provider resume/fork/delete and
   H00 as separately accepted packets.

In parallel, planning-only evidence may proceed through the H00 transport
pre-flight. The E10 source capability matrix is permitted but not scheduled;
Sol decides whether its value is higher now or later. The earlier Builder/Critic benchmark, isolation/replay spike and Matt
workflow conformance experiment are already complete and must not be rerun
without a new comparable question. No evidence packet may write the product
checkout or promote DeepSeek Pro, an upstream skill or a learned rule into
live policy.

If the Product Owner later and separately authorizes implementation, begin with
evidence rather than broad construction:

1. prove recoverable Delegate Opus transport in E3 and harden it in H00;
2. prove session-source lifecycle adapters in E10 and build the local
   session-aware shell in S00;
3. freeze one author-independently verifiable Work Packet per ready gate;
4. prove exact model/subscription/harness identity and one bounded Execution
   Cell route;
5. use Battleship for the first narrow, CPU-only external material pilot;
6. preserve one unchanged Quality Contract across economic comparisons.

## Open product, evidence and later-horizon decisions

The two former Product Decisions are closed for the accepted Preview:

- archive creates an immutable local raw-transcript snapshot with visible size,
  digest, export and cleanup;
- the Preview has Codex and DeepSeek Harness adapters only, with provider
  mutations disabled and unsupported/unknown states visible.

These experiment questions do not reopen accepted product intent:

- winning Luna and Flash model × harness routes;
- cheapest sufficient Shell and Execution Cell backend;
- when another strong planner creates enough marginal value;
- practical context, compaction, liveness and concurrency thresholds;
- which RTK, Graphify, GEPA and other optional mechanisms repay lifecycle cost;
- which upstream seams eventually justify Rust convergence.

Later-horizon product choices remain team tenancy/roles, retention,
encryption/key provider, cross-project opt-in, production deployment and
acceptable residual consequences. An adapter cannot silently decide them.

Unknown billing, model, quota, credential, sandbox or difficult-effect state
continues to fail closed. A failed candidate narrows or blocks that exact
route; it does not authorize a weaker global boundary.

## Durable rules for the next agent

- Start with `README.md`, `AGENTS.md`, `LLM-INDEX.md` and this handoff; then
  load only the route needed for the task.
- Sol remains the sole planner, orchestrator, semantic verifier, integrator and
  policy promoter. A supervisor session, Worker, Critic, optimizer or
  challenger never becomes a second authority and never accepts itself.
- Product Alignment precedes technical planning. Generic «да», jargon-heavy
  prose, emoji or silence does not close a consequential choice.
- Raw session history is immutable evidence, not automatic fresh context.
  Project memory admits accepted artifacts, closure receipts and unresolved
  obligations selectively.
- Archive is the recoverable default for registry and accepted project memory;
  raw-byte recovery uses the accepted immutable local snapshot. Destructive
  deletion requires stopped jobs/processes, a complete recorded-knowledge/
  unknown-content dependency preview and a durable receipt.
- Every material Worker result requires authoritative tests, real
  cross-provider criticism and individual Sol adjudication.
- Workers receive no shared Git, remote, production, credential or policy
  authority. One trusted writer integrates accepted artifacts.
- Learning starts as a scoped candidate with evidence and a counterexample.
  It may improve prompting, context, criticism and routing but never weaken a
  safety invariant or Quality Contract.
- Optional mechanisms survive only when attributable accepted value exceeds
  complete marginal cost. Evidence-backed `no_change` is a valid outcome.
- Preserve the active skill symlink and never commit credentials, OAuth data,
  runtime telemetry, managed worktrees, `node_modules` or generated `dist`.

### 2026-08-16 Session Command Center Preview implementation handoff

The local Rust Preview now lives at
`apps/session-command-center-preview`. It has project-isolated SQLite/FTS5
storage, immutable SHA-256 raw snapshots, read-only Codex and DeepSeek Harness
adapters, state/lineage/Closure search, registry archive/unarchive, snapshot
export/guarded cleanup, lifecycle-preview contracts, a replaceable H00 job seam
and a one-screen egui UI. Provider files remain read-only and provider mutation
is disabled.

DeepSeek project membership is accepted when the durable session `cwd` matches
the opened project or when the trusted connector wrote a versioned source-
project receipt before dispatch. Isolated Worker cells with a matching receipt
appear under the source project and expose the cell name as their workstream.
Missing, malformed, foreign and path-escaping receipts fail closed; the Preview
still never infers a source project from a cell name or copied files.
Unknown/corrupt files use path-unique IDs and an explicit `unassigned` project
rather than fabricated attribution.

Two exact Pro/max critics with Ponytail independently blocked the frozen first
candidate on project mixing, missing state/lineage search, snapshot-binding
loss on re-import and corrupt-record ID collisions. Sol reproduced those
findings and also accepted the snapshot UI, archived Closure search,
out-of-range usage isolation and pending-operation visibility findings. The
fixes are covered by deterministic regression tests. The coordinator's first
reports were durable but were mis-decoded as `[object Object]`; Sol stopped the
redundant retry and recorded the pinned typed-output extraction rule in the
DeepSeek orchestration skill. Evidence is at
`/Users/mshkurat/.dsh/worker-cells/session-preview-final-critique-20260816-r1/FINAL_CRITIQUE.md`.

Fresh post-fix verification: `cargo fmt --check`, `cargo test` (26/26) and
`cargo clippy --all-targets -- -D warnings` pass; the real read-only probe
imports 13 project-scoped Codex records for the primary checkout and 7
project-scoped DeepSeek records for the final-critique Worker cell; the GUI
remained alive for 10 seconds and was stopped without actions. Profile
validation and `git diff --check` pass. `./scripts/check.sh` and the activation
check each run all 27 TypeScript tests successfully, then exit 1 only on the
pre-existing `fast-uri 3.0.0–3.1.4` high and `hono <=4.12.33` moderate npm
advisories. Never describe the repository-wide gate as green while those
advisories remain.

The next bounded exact-Pro/max packet then proved trusted attribution for
isolated Harness cells. One foreground coordinator dispatched one Builder and
one fresh Critic; all loaded Ponytail first, Builder used Matt
`codebase-design`, Critic used Matt `code-review` and `diagnosing-bugs`, and
Matt `wayfinder` was a deliberate `no_change` because this packet had no issue
map to navigate. Evidence is at
`/Users/mshkurat/.dsh/worker-cells/deepseek-project-receipt-20260816-r1/FINAL_REPORT.md`.
The Critic reproduced invalid JSON for quoted/control-character cell names;
the accepted fix escapes JSON strings, rejects controls and leaves an atomic
shell regression test. Rust toolchain reads remain denied inside the bounded
`nono` cell, so one counter-probe is sufficient and Rust compilation stays a
Sol-owned host gate rather than widening the sandbox. The real connector
`--check --project-root /Users/mshkurat/repos/delegate-to-opus` wrote a valid
receipt without model dispatch, and the read-only Preview probe imported 16
sessions; the registry contains three DeepSeek sessions under the source
project with workstream `deepseek-project-receipt-20260816-r1`.

### Next high-KPI backlog after trusted DeepSeek attribution

| Order | Work Packet | Product value | Full cost / dependency | Acceptance oracle | Parallelism, risk and lifecycle decision |
|---:|---|---|---|---|---|
| 1 | Real 50–60 session Product Owner UAT, including Closure | Proves the Preview saves folder-search and context-reconstruction time | S; current Preview | Product Owner finds one known Codex decision and one DeepSeek workstream, reveals each exact source, writes one reviewed Closure and finds its decision after restart without terminal navigation | No code first; stop and replan the UI around observed friction rather than adding speculative controls |
| 2 | Remediate pinned npm advisories | Restores a truthful repository-wide green gate and removes known dependency risk | M; independent of Preview UX | `./scripts/check.sh` passes including audit and all 27 TypeScript tests, with no weakening of audit level | Separate bounded dependency packet; revert/narrow if bridge behavior or model/credential invariants regress |
| 3 | Closure recovery/export UX only if UAT shows need | Prevents a corrupt local registry row from becoming a dead end without inventing automatic repair | S–M; depends on UAT evidence | User can export diagnostic evidence and choose an explicit recovery path without provider-byte mutation or silent overwrite | Do not build from speculation; remove from active backlog if UAT does not reproduce the need |
| 4 | H00 durable-job adapter | Enables complete S00/MVP claims and reconnectable Claude work | L/high risk; blocked on real Claude access and E3 | Disconnect/reconnect returns the same durable job/result without duplicate launch or billing | Do not dispatch while Claude is unavailable; adapter seam remains fake and replaceable |

Every implementation packet keeps the same Quality Contract: deterministic
tests, one fresh cheap independent Critic, and Sol adjudication of both findings
and result. A finding becomes a scoped candidate with reproduction,
counterexample, full-cost impact and removal criterion; one anecdote never
becomes a permanent global rule.

### 2026-08-16 manual Pro wave — read-only source refresh

The bounded cell is
`/Users/mshkurat/.dsh/worker-cells/session-preview-refresh-20260816-r1`.
One exact Pro/max coordinator dispatched one Builder and one fresh Critic,
sequentially and foreground only. Ponytail was first for all actors; Builder
used Matt `codebase-design`; Critic used Matt `code-review` and
`diagnosing-bugs`; `wayfinder` was `no_change` because direct navigation was
already sufficient. The accepted candidate adds one synchronous visible
`Refresh sources` action: it reuses both read-only adapters and the registry
upsert, preserves prior/archived/snapshotted rows, reports partial-source
warnings and rebinds selection by stable session ID.

The wave cost about 46 minutes and recorded input 225,627, output 249,235,
reasoning 208,316 and cache-read 9,540,864 tokens. The cell lacked Rust tooling.
The Critic spent substantial time emulating rustfmt and incorrectly adjudicated
three formatting findings; the host oracle proved real fmt drift immediately.
The host compiler also found an escaped missing `SessionSourceAdapter` import.
Sol additionally found that refresh status was invisible without a selected
session and that an index-only selection could silently point at a different
row after reload. The integrated result fixes all four classes: actual
`cargo fmt`, trait import, always-visible header status and stable-ID selection
rebinding. The promoted narrow routing rule is: when an exact external oracle
is assigned, one cell capability confirmation then stop—never pay Pro reasoning
to imitate the tool. A one-off missing trait import remains a candidate
checklist item, not global folklore.

### 2026-08-16 manual Pro wave — reviewed Closure Receipt UI

The bounded cell is
`/Users/mshkurat/.dsh/worker-cells/session-preview-closure-20260816-r1`;
durable evidence is `FINAL_REPORT.md`. One foreground exact
`deepseek-v4-pro`/max coordinator dispatched one exact Pro/max Builder and one
fresh exact Pro/max Critic sequentially. Ponytail was first for all actors;
Builder used Matt `codebase-design`, Critic used Matt `code-review` and
`diagnosing-bugs`, and `wayfinder` remained `no_change` because direct source
navigation was sufficient. No Flash, H00/Claude, credentials, background wave
or primary-checkout write was permitted. The wave cost about 27 minutes versus
46 minutes for the preceding refresh wave; recorded usage was 165,703 input,
134,783 output and 101,765 reasoning tokens.

Sol rejected the candidate verbatim. The host compiler found an invalid Rust
borrow that all three Pro actors had manually accepted, and Sol found that the
proposed corrupt-row handling still allowed unreadable reviewed memory to be
overwritten by an empty draft. The integrated smaller result binds
`ClosureDraft` to one stable session ID, requires explicit fresh review plus
goal/outcome/next action, keeps registry/FTS as the sole persistence owner,
caches the selected closure, blocks selection/archive while a draft exists and
blocks editing when stored closure data is unreadable. Search replaces stale
closure terms and finds accepted decisions/unresolved work after restart;
provider transcript bytes remain unchanged.

The repeated borrow miss is now a narrow removable Harness lesson: manual Rust
borrow reasoning without the assigned toolchain is hypothesis, never PASS
evidence. It does not become a general prompt rewrite or a hardcoded Rust rule.
Fresh host evidence after integration: `cargo fmt --check`, `cargo test`
(47/47 integration tests), `cargo clippy --all-targets -- -D warnings`, a
read-only probe importing 22 sessions, and a 10-second GUI smoke all pass. The
repository-wide gate must still be reported separately because the known
`fast-uri` and `hono` advisories remain until the next bounded dependency
packet.
