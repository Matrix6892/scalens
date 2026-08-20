# Next Orch evidence Wave: Pro → Flash + Luna with Understanding

**Date:** 2026-08-20
**Status:** executed with frozen fixtures; terminal `no_change` decision and
deviations are recorded in
[`orch-understanding-luna-wave-receipt-2026-08-21.md`](orch-understanding-luna-wave-receipt-2026-08-21.md).
This document does not authorize S01–S10, H00, deploy, a new adapter framework
or automatic routing changes.

## Outcome

Run the two remaining comparable DeepSeek Pro → DeepSeek Flash holdouts while
adding exact GPT-5.6 Luna as a Sol-dispatched shadow Critic. Strengthen the
existing Understanding Gate so misunderstandings are caught before execution
and become conservative evidence for better future Briefs.

The Wave deliberately does less than the apparent topology suggests:

```text
                         runtime host: DeepSeek Harness
Sol-owned Work Packet ────────────────> Pro coordinator ──> Flash workers
          │                                  │
          │                                  └── logical Luna Critic packet
          │                                      (frozen digest)
          │
          └── runtime host: native Codex ───> exact GPT-5.6 Luna shadow Critic
                         Sol dispatches and attests every run
```

DeepSeek Pro may prepare the Luna packet, but it does not receive Codex
credentials or runtime authority. `logical_parent_packet_id` records the
semantic lineage; `runtime_host_route_id` records who actually launched the
model. The system must never claim a physical DSH Pro → Luna child route unless
that exact route later earns its own evidence.

Product Owner UAT of the current Preview remains the first product priority.
Real comparable tasks discovered during UAT are preferred. If UAT does not
produce two comparable tasks, use seeded fixtures; fixture results cannot
promote live routing.

## Frozen contract before model spend

For both holdouts Sol freezes:

- two Work Packets and their digests;
- the same Quality Contract and its digest;
- Sol-owned acceptance oracles and GateBundle digest;
- the Critic role, Critic Policy and critic-packet shape;
- actor/model/harness identities and finite budgets;
- source epoch, writable surface and stop conditions;
- complete-cost fields: model usage, cache reads, wall time, waiting, rework,
  Critic time, Sol review time and integration time when observable.

No lesson learned during the Wave changes the second frozen packet. Promotion
or Brief changes happen only after both holdouts and Sol's terminal review.

## Packet 0 — refine the existing Understanding Gate

Do not add a second receipt, gate service, store or score. Keep the implemented
`UnderstandingReceipt` schema and one-rebrief cap. Bump the existing
`brief_version` because the semantics change, while retaining
`understanding_policy` as the required/skip cohort key.

Clarify the current fields and Sol rubric:

1. `restated_outcome` states the observable user effect and how the result will
   be used, not merely the requested artifact.
2. The Worker returns the task in its own words after read-only inspection. A
   copied Brief or generic “understood” is not alignment.
3. Every `deliverables[i]` maps in `verification_plan` to an already frozen
   `acceptance_oracles[n]` and describes the expected observation.
4. A Worker never proposes a shell command as a final oracle and cannot author,
   replace or weaken the GateBundle.
5. Every oracle is covered or marked irrelevant with a Brief-backed reason.
   Silent omission is `needs_context` or a Sol `rebrief`, never `aligned`.
6. Sol returns exactly `accept | rebrief | stop`. One rebrief is allowed; a
   second mismatch stops the branch.
7. Execution is a separate attempt bound to the accepted receipt digest.
8. After execution, a completion claim without fresh Sol-owned gate evidence
   remains `unverified`; Worker self-review is never acceptance.

This is the useful intersection of the Bureau reverse-brief practice and
unlazy's “checked without evidence is incomplete” principle:

```text
Brief + frozen oracles
        ↓
Worker reverse brief: effect/use + boundaries + oracle mapping
        ↓
Sol accept | one rebrief | stop
        ↓
separate execution
        ↓
Sol GateBundle + Critic + final adjudication
```

The gate stays light for mechanical proven repeats. Existing adaptive skip
signals remain; the Wave does not impose a long document on every micro-task.

## Packet 1 — Luna route admission

### 1A. Direct DeepSeek Harness Codex provider: reject before spend

The pinned Harness source contains `@deepseek-ai/dsh-subagent-codex`, but the
current Orch headless profile does not install or mount it and its preset tool
row is disabled. Source inspection also shows that the one-shot provider:

- starts `codex app-server --stdio` using host-native configuration and auth;
- does not select or attest the effective model;
- returns only final text, without usage or durable Codex thread/turn ids;
- has no route-level timeout or effect rollback;
- was compatibility-tested against Codex 0.147.0 while the local CLI is 0.148.0.

The current `nono` connector gives the whole DSH process tree only the
DeepSeek network route and no Codex auth. Expanding that shared boundary would
also give the Pro-controlled process tree the ability to invoke Codex. The
provider exposes no durable carrier from which Sol can prove exact Luna,
ChatGPT subscription routing, no API fallback, sandbox and per-dispatch
identity.

Therefore the direct route fails E0 source admission before installation or
model spend. Record a reversible `no_change` with this revisit trigger only:
the pinned DSH provider gains a Sol-verifiable effective-model/auth/sandbox
receipt and a child-only credential/network boundary. Do not build a broker,
wrapper framework or custom HostAdapter to compensate in this Wave.

### 1B. Native Codex Luna runner: admitted candidate

Implement one thin machine-qualified Sol-owned runner around the installed
native CLI; no generic adapter interface. It must:

- require the pinned local Codex version and `codex login status` reporting
  ChatGPT login;
- scrub API-key/provider override environment variables;
- request exact `gpt-5.6-luna` and the frozen reasoning effort explicitly;
- run in a disposable read-only workspace with no approval path and no primary
  checkout writes;
- use structured final output and retain the local rollout needed for
  attestation;
- bind the result to packet, context, skill, GateBundle and parent digests;
- fail unless the new rollout proves effective model, sandbox, route/credit
  state and a terminal result for the same dispatch;
- re-attest on every dispatch rather than relying on an earlier smoke test.

E0 is one identity-only, no-write task. Unknown model, login/billing route,
credits, quota, sandbox, output identity or process completion stops Luna
admission. Pro → Flash holdouts may continue as the existing baseline, but the
heterogeneous Wave cannot claim Luna activation.

The official OpenAI model guidance describes Luna as the fast, lowest-cost
GPT-5.6 option for clear, repeatable work. The first role is therefore a frozen
shadow Critic packet, not open-ended planning, acceptance or integration.

## Packet 2 — two comparable Pro → Flash holdouts

For each holdout:

1. Sol compiles the frozen recipient Briefs with the refined Understanding
   semantics.
2. Pro and every admitted Worker return their own `UnderstandingReceipt` before
   substantive work when the policy is required.
3. Sol accepts, rebriefs once or stops. No execution budget opens before an
   accepted receipt.
4. Pro coordinates only the bounded Flash branches allowed by the current
   connector. Flash cannot widen topology, credentials or write scope.
5. The existing deterministic gate and independent Flash criticism run; Sol
   freezes the resulting artifact and main verdict.
6. Only then does Sol dispatch Luna the same frozen Critic packet. Luna is a
   shadow arm: its findings cannot alter the Pro → Flash holdout verdict or its
   primary cost comparison.
7. Sol labels every Flash/Luna finding `accepted | rejected` and records
   downstream rework and complete cost.

If Luna reports `needs_context` or `conflict`, or Sol would rebrief/stop it, the
shadow observation is `void`. Do not rebrief Luna: changing the frozen Critic
packet would destroy comparability. A `void` observation is neither a failure
of the artifact nor evidence for model routing.

## Packet 3 — learn how to set tasks, not how to rationalize runs

Extend the existing local JSONL learning record with one compact
`understanding` block; do not create a new database:

- `initial_status`;
- `sol_verdict: accept | rebrief | stop`;
- `rebrief_count` (0 or 1);
- `mismatch_categories` from a small fixed vocabulary;
- `repair_kind`;
- initial and final receipt digests;
- `logical_parent_packet_id` and `runtime_host_route_id`.

Start the mismatch vocabulary with only observed decision-bearing categories:

`goal`, `outcome_vs_artifact`, `intended_use`, `scope`, `context`,
`constraints`, `acceptance`, `evidence`, `authority`.

Required reports:

- the cross-table `initial_status × Sol verdict`;
- `false_alignment = initial_status == aligned` and
  `sol_verdict in {rebrief, stop}`;
- missing/wrong oracle mappings caught before execution;
- intent-related downstream rework or escaped defects;
- understanding latency and token cost;
- per-model/harness/task-role mismatch distribution.

Candidate Lessons remain versioned, prospective and Sol-owned:

- one event changes nothing;
- a model-specific Brief lesson needs three comparable attempts plus a frozen
  holdout before promotion;
- a host-neutral lesson additionally requires the same task role and packet
  digest to reproduce across more than one model/harness route;
- security counter-probes may tighten an invariant immediately, but never
  promote routing;
- every promoted lesson has a falsifier, expiry and rollback.

No Worker evaluates its own understanding quality. Its status is one axis;
Sol's independently recorded verdict is the other.

## Packet 4 — unlazy decision

Adopt ideas only in the main Wave. Do not install `unlazy` as an active skill,
do not create `GATES.md`, do not run its hook installer and do not execute a
Worker-authored `CHECK` through `shell: true`.

Its useful behavioral delta is already expressible in the refined gate:

- outcomes over activities;
- complete deliverable-to-oracle coverage before work;
- no completion without external evidence;
- parent re-verification rather than leaf self-certification;
- abandoned work remains blocked/unverified rather than silently disappearing.

An isolated pinned candidate installation is authorized only by a new,
reproduced trigger: the current GateBundle has the necessary evidence but a
long attempt repeatedly loses visibility of an incomplete deliverable. Then
pre-register exactly one question—whether the human-readable ledger prevents
that omission—and run one paired disposable fixture.

Candidate outcomes are mapped into existing authority:

- unsafe, false PASS, confused authority or higher mismatch → `harmful`, remove
  and reject;
- no unique signal while its enforcement point is active → `no_change`, remove;
- host-specific hook not active → `inconclusive`, remove, never `no_change`;
- unique externally verified signal → `promising`, remove after the spike and
  authorize two more diagnostic holdouts; never promote by default.

`ABANDON` is never a resolved Orch gate. unlazy output is diagnostic only;
AttemptReceipt, the frozen GateBundle and Sol adjudication own every metric.

## Keep, narrow, reject, park

| Decision | Component | Why |
|---|---|---|
| **Keep** | Existing Work Packet, UnderstandingReceipt, one rebrief, AttemptReceipt, independent Critic and Sol GateBundle | They already form the correct trust chain; only semantic clarity and evidence links are missing |
| **Keep through cohort boundary** | Mandatory `ponytail` and `orch-worker` receipts | Finish the promised three-comparable-attempt cohort or decide by 2026-09-20; then explicitly keep or remove the ritual |
| **Narrow** | Luna | Shadow Critic only, same frozen packet, native Sol dispatch, no acceptance or integration authority |
| **Narrow** | DeepSeek connector | Add only evidence needed by this Wave; do not turn the machine-qualified appliance into a config framework |
| **Reject now** | Direct DSH Codex provider in Orch | Source-present is not active or attestable; the shared credential boundary violates the current Worker isolation promise |
| **Reject now** | Active/global unlazy, Worker-owned GATES, shell CHECK, Claude Stop hook and Depth Tree | Duplicate authority, unsafe executable content and wrong host lifecycle |
| **Park** | `job_seam.rs` and lifecycle Preview fakes | Frozen walking skeleton until a real H00 consumer; do not expand or connect to production UI |
| **Park** | H00, S01–S10, GEPA, extra adapters, Git Autopilot and deploy | Blocked or conditional roadmap, not this Wave's backlog |

## Exit criteria

The Wave is complete only when:

1. UAT-derived comparable packets were used, or the result explicitly says
   fixture-only and forbids routing promotion.
2. The refined Understanding semantics and deterministic tests are green
   without a second schema/store or numeric score.
3. Native Luna E0 proves exact model, ChatGPT route/no API fallback, sandbox,
   no-write behavior, usage/credit state and dispatch identity; otherwise Luna
   remains blocked and no activation is claimed.
4. Two comparable Pro → Flash holdouts complete under the same frozen Quality
   Contract, with complete-cost evidence and no primary-checkout Worker writes.
5. Each valid Luna shadow observation uses the exact frozen Critic packet and
   is separately attested; clarification cases are `void`.
6. Learning reports the status/verdict cross-table and false alignment without
   changing live policy during the Wave.
7. Direct DSH Codex and unlazy have explicit terminal `no_change/reject` records
   and leave no installed provider, active skill, hook or idle candidate state.
8. `./scripts/check.sh`, activation checks and `git diff --check` pass.

## Ordered execution backlog

1. Complete Product Owner UAT and select/freeze two comparable packets.
2. Implement the semantic-only Understanding refinement, learning block and
   tests; bump `brief_version`.
3. Implement and E0-qualify the thin native Luna runner.
4. Run comparable holdout 2 with Flash baseline plus Luna shadow.
5. Run comparable holdout 3 with no mid-Wave policy changes.
6. Produce one Sol terminal decision: routing `keep/no_change`, task-setting
   lessons `promote/reject`, skill ritual `keep/remove`, unlazy `no_change`, and
   exact remaining blockers.

## Evidence used

- Bureau primary-source synthesis:
  [`bureau-gorbunov-task-understanding-2026-08-20.md`](bureau-gorbunov-task-understanding-2026-08-20.md)
- Pinned unlazy source assessment:
  [`unlazy-understanding-gate-fit-2026-08-20.md`](unlazy-understanding-gate-fit-2026-08-20.md)
- Official OpenAI Codex model guidance:
  <https://learn.chatgpt.com/docs/models>
- Existing pilot receipt:
  [`orch-adaptive-briefing-nauka-pilot-2026-08-20.md`](orch-adaptive-briefing-nauka-pilot-2026-08-20.md)

The candidate was challenged through exact `claude-opus-5` on Claude.ai Max.
Accepted corrections were: require a named attestation carrier before route
spend, reject the current direct DSH Codex path pre-spend, pre-register any
third-party behavioral delta, keep AttemptReceipt/GateBundle authoritative,
map `ABANDON` conservatively and treat an inactive host-specific hook as
`inconclusive` rather than `no_change`.
