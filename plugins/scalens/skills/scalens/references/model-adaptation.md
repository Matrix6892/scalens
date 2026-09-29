# Adapt roles and reasoning when models change

Use this mode when the user reports a new model strength, price change or effort
comparison, or asks to retune Scalens. A route means the exact model family,
reasoning effort, native launcher and permissions used for a bounded task.
The goal is the cheapest **accepted result**, including Root work and repairs.

## Fast update from a few statements

1. Record each statement with its source, date, task shape, proposed family/effort
   and uncertainty. A user observation, published benchmark, native identity
   observation, local quality trial and production qualification are distinct.
   Preserve an ambiguous comparison literally; do not invent its baseline.
2. Change only affected candidate choices. `modelFamilies` owns versions and
   laboratories; `effortTiers` owns allowed efforts. Existing proven routes
   remain available. A new competitor does not expire another route's evidence.
3. Preview the change with `scalens route select --request FILE --manifest FILE`
   and validate the manifest. The selector reports route status and whether a
   named reviewer differs from the author. It never dispatches or qualifies.
   `workerRoutePolicy.cheapPrimaryRoute` and optional `reviewDefaultRoute` are
   configurable defaults. The native CLI reads on-disk policy; cycles use the
   embedded policy, so rebuild before activating a changed default.
   The supplied manifest owns all preview model versions and retirements,
   including Root/Opus suggestions. A Codex route retains that same registry
   for its review-author laboratory checks; it never borrows author identity
   from an older embedded registry.
   Rejected explicit offers fall back to the configured default; they do not
   revive a disabled cheap branch or authorize a provider retry.
4. Freeze the smallest comparison that can change the choice: same source,
   brief, tools/permissions and Root oracle; change one model or effort axis.
   Before calling models, freeze acceptance, spend/retry budget, promotion
   scope and rollback trigger. A single trivial success is not general evidence.
5. Root checks results outside the cell and records **all** attempts under the
   same packet ID, including preparation, rejected routes, repairs, review and
   integration. Keep quality, elapsed time, Root minutes, tokens/cache, observed
   subscription use and actual charge separate. Unknown remains unknown.
6. Promote only the scope the evidence supports, using the existing route
   qualification contract. Keep the prior policy for rollback. A quality
   regression or identity/billing/access change withdraws affected admission;
   refresh that evidence before another dispatch. Update current skill/reference,
   MCP descriptions, evals and deterministic tests together; run the full gate.

No new service, database, scheduled model polling or automatic promotion is
needed. Use `models status/sync`, `learning capture/card/ledger`, `cost` and
existing receipts. API prices are estimates, not subscription charges.

## Choose effort before execution

| Shape | First candidate | Why / uncertainty |
| --- | --- | --- |
| One bounded task, complete named objective checks, clear inputs | Sol/low | User-authorized candidate; measure repairs and acceptance work. |
| Ambiguity, several interacting boundaries, planning or review | Sol/high or Opus/high | Scope and failure modes matter more than prompt length. |
| Financial effects, recovery, complex implementation | Existing Opus/xhigh | Consequential quality floor remains enforced. |
| Deep audit of another laboratory's work | Sol/high, xhigh in a supervised trial | Depth can help; measure incremental confirmed findings. |
| Frontend/design | Opus/high candidate | Freeze a user-scenario/rubric and inspect rendered behavior. A strength claim is not a permanent role. |
| Deterministic work | Rust / Root | No model call needed. |

These are scoped hypotheses, not a probability of success. `low` is allowed
only for Sol's bounded candidate route; other tiers and the Opus bridge retain
their restrictions. Sol's allowed xhigh does not authorize it to replace Opus's
consequential author role. `max` for strong/adaptive families requires an explicit
user request. Never raise effort silently after a failure; a changed effort is a
new linked attempt whose cost belongs to the same task.

A Sol/low packet must name `packet_id` and nonempty `acceptance_oracles`.
Root must verify those checks cover deliverables, errors and relevant effects;
Rust can enforce presence, not semantic completeness. The candidate is
response-only; it has no qualified production write cell.

## Compact second opinions

A reviewer must differ from the **author** in family and laboratory. A billing
gateway such as OpenCode Go is not a laboratory. Sol and Luna are both OpenAI;
changing effort does not establish independence. The reviewer packet includes
`author_family`; Root refuses unknown author/laboratory before a reviewer
dispatch, and the native Codex reviewer runner enforces it in Rust. In
`route select`, an omitted author is visibly unknown and confers no authority.

For Opus-authored work use Sol/high as a supervised response-only reviewer.
For Sol-authored work a compact Opus/high bridge call may review a named risk:
R0, `filesystem_access: none` for supplied excerpts or read-only for explicit
paths, no fanout, one pass, bounded response. Freeze Root's own findings first.
If Opus also authored the work, its opinion is not an independent review.
Root's model does not change the author's identity and Root retains acceptance.

Spend a second opinion on a concrete unresolved risk, architecture/design choice
or costly omission. Do not pay a review toll for every small edit. Record
confirmed, rejected and missed findings and review/integration time. A different
vendor is useful only if it adds verified signal.

## Current candidate requests

Explicit bounded Sol/low proposal (the selector never authorizes the call):

```json
{"work_class":"simple_checked","candidate":{"route_id":"codex-sol-low","model":"sol","reasoning":"low"}}
```

Review of an Opus author:

```json
{"work_class":"independent_review","author_family":"opus","reviewer":{"route_id":"codex-sol-review-high","model":"sol","reasoning":"high"}}
```

The compatibility command remains `scalens worker luna --route ID`; it is a
native Codex runner that already reads its model family from the manifest.
Its persisted runner IDs are unchanged. Sol routes remain declared candidates
until the qualification contract is met. The selector's Sol suggestion is not
production admission. For bounded ledger trials use direct supervised dispatch,
never relabel one as a prepared qualified route.

Dispatch refreshes the native Codex catalog with a zero-token metadata query.
Offline `doctor`/`models status` uses the CLI's bundled catalog, which may lag a
release. A catalog older than the registered family refuses before a model call;
no older-generation substitute may count as the requested comparison. Durable
rollout model/effort evidence records what was requested and observed locally;
it is not server-side attestation beyond what the native harness provides.

Official guidance and this wave's hypotheses/results:
[2026-09-30 evidence](../../../../../docs/experiments/model-adaptation-20260930.md).
