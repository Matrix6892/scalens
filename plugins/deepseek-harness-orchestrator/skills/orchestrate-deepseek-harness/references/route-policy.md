# Route policy and qualification

Read this reference when selecting, qualifying, changing or recovering an Orch
Worker route. The exact source of truth remains
`../../../assets/capability-profiles.json`.

## Selection

1. Use `workerRoutePolicy.primaryRoute` when its capability boundary fits.
2. Use `secondaryRoute` only as a fresh Sol decision, not as an invisible model
   fallback.
3. Use `tertiaryRoute` only for an explicitly public packet.
4. Freeze the exact route manifest before compiling the Brief.
5. Treat a release, binary digest, provider, model or reasoning change as a new
   route that needs qualification.

The Luna route is read-only by construction. The Flash overlay disables every
descendant execution surface so Flash remains one flat Worker. The Muse route
uses an isolated OpenCode cell but does not claim DSH credential-proxy
containment; its provider policy allows prompts and completions to train future
Meta models, so implicit or private input is rejected.

The manifest preserves Ox Alpha evidence for audit, but every Ox route has
`selectionEnabled: false`. `orch route fallback` therefore cannot return an Ox
route for a new attempt.

## Qualification receipt

A proven route needs durable evidence for:

- exact provider, model, reasoning/variant and harness release;
- the requested and effective identity matching;
- sequential Ponytail then Orch Worker invocation;
- a small checkable text or machine result;
- the declared sandbox and write boundary;
- observed billing class without hidden provider fallback.

The normal repository gate validates saved identities and contracts. It does
not repeat paid or live provider calls.

Use the public, secret-free inputs in
`../../../../../scripts/fixtures/worker-route-canary/` when a release change
requires a fresh text, skill-order and no-write qualification. Preserve the
durable session identity outside Git; commit only reusable fixture inputs and
manifest-level evidence digests.

## Failure handling

A route change is admissible only after a typed zero-byte failure with
`effect_state=none_proven`, such as unavailable route, authentication/quota
failure or transport no-delivery. A fresh route needs a fresh selector call,
Brief and session.

Invalid machine output, validator rejection and missing required skills are
Brief/execution failures. They receive one bounded same-route rebrief instead
of provider failover.

Any nonempty durable output, present or unknown effect, missing ledger evidence
or exhausted budget stops automatic recovery. Sol diagnoses the attempt before
issuing any new packet.

For DSH foreground output, persist only typed entries where `type == "text"`.
Never stringify tool objects into `[object Object]` and mistake rendering loss
for model failure.
