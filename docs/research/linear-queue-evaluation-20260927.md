# Linear as a possible shared queue: public-source note

Read on 2026-09-27 from public, first-party documentation only. No Linear
account, API token, workspace or integration was accessed. These facts prepare
Q08; they do not authorize export of a private Scalens packet.

| Source | Verified statement | Local snapshot SHA-256 |
| --- | --- | --- |
| [Linear GraphQL API](https://linear.app/developers/graphql) | Linear exposes `https://api.linear.app/graphql`, supports schema introspection, and accepts OAuth 2.0 or personal API keys. Its documentation warns that an HTTP 200 response can still contain GraphQL `errors` and partial data. | `5bf4b9e617a783962d732805803c0c88266b919fe6ebab2236d9fdc7b3575567` |
| [Linear webhooks](https://linear.app/developers/webhooks) | Linear documents change notifications for issues, comments, projects and other models. Creating or reading webhooks requires a workspace admin or an OAuth application with admin scope. A receiver must be a publicly accessible HTTPS endpoint, return HTTP 200 within five seconds, and tolerate bounded delivery retries. | `5c1f9eaaeb19c6bae60bba58f6cae1bed870507b9e8531906c3d6664dbf7f477` |

The retrieved HTML and readable extracts are under
`~/.codex/state/scalens/backlog-20260927/linear-{graphql,webhooks}.{html,txt}`.
The hash identifies the HTML bytes read; it is not a guarantee that the public
pages will remain unchanged.

## Implications for Q08

- The API and webhooks make a derived shared view technically plausible. This
  is not a proof that the exact Scalens cycle fields, frozen brief versions,
  comments or review findings map cleanly to Linear's current schema.
- A live webhook mirror would need a public HTTPS receiver, admin-level setup
  and reconciliation after delivery failures. The local cycle/job records must
  remain authoritative as required by the [current queue](../../continue.md).
- Sending issue titles, descriptions, comments or receipt excerpts would export
  project data. The present scope authorizes a public-source evaluation only;
  it does not authorize a connection or private packet export.

**Decision still for Root:** compare the expected visibility benefit with these
setup and privacy costs. If a future integration is justified, first define a
minimal public-safe projection, redaction, identity mapping and a reconciliation
test from local authoritative state. Do not infer those from the two pages.

## Root decision, 30 September 2026

Retain the local authoritative queue. The stored API/webhook snapshots were
rehashed and matched the recorded values. Both final reviewer findings were
checked: the mixed-language fragment was corrected in a derived proposal;
the unsourced claim about local access was verified against the local
`cycle::status` and `opus::jobs` readers and restricted to local record access.
It makes no claim about remote/shared visibility.

No measured need for a second shared queue currently offsets authentication,
projection, reconciliation and privacy work. Q08 is accepted with Root's two
corrections as a **no-change product decision**, not approval of an integration.
Reconsider when an actual shared/remote status lookup is failing, then freeze a
minimal allowed projection and test its identity/schema and reconciliation.
The draft's arbitrary 20-record/30-day/30-minute thresholds were not adopted.
Raw receipts stay unchanged; Root's corrected proposal and judgment are under
`~/.codex/state/scalens/adaptation-20260930/q08-root-*`.
