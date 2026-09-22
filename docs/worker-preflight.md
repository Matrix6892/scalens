# Evaluation of batch preflight facts

2026-09-20. Small pure Rust component: `worker/preflight.rs::evaluate`.
It owns no mutable state. A caller owns credential probing, source identity,
configuration binding, clock, capacity, budget reservation and actual dispatch.
The evaluator does **not** establish live readiness or qualify a model route.

## Contract

API: `evaluate(&serde_json::Value) -> Result<serde_json::Value, String>`.
CLI: `scalens worker preflight-evaluate --request FILE`.

Closed required request:

```json
{"schema_version":1,"credential":"valid","capability":"supported","quote_usd_micros":50000,"remaining_usd_micros":50000,"active_jobs":0,"max_parallel":25,"same_config":true,"check_age_seconds":60,"max_age_seconds":60}
```

`credential`: valid / invalid / unknown. `capability`: supported / unsupported /
unknown. All numeric values are exact nonnegative u64 JSON integers; floats,
strings and negative values are invalid. `schema_version` is 1; `max_parallel`
is 1..35; `max_age_seconds` is positive. `same_config` is boolean.
Money fields use millionths of USD, not tokens or subscription utilization.
Inputs have no defaults. Unknown/absent fields or invalid enums/types return an
error without an admission decision. The Value API cannot detect duplicate keys
already collapsed by the JSON parser; it makes no raw-byte duplicate-key claim.

Output is exactly `{decision, reasons}`. Reasons are sorted unique strings:

| Condition | Reason |
|---|---|
| credential invalid / unknown | credential_invalid / credential_unknown |
| capability unsupported / unknown | capability_unsupported / capability_unknown |
| age > maximum, or config differs | stale_preflight |
| quote > remaining | budget_exceeded |
| active >= capacity | capacity_full |

Any reason except capacity_full gives `block`. Capacity alone gives `wait`.
No reasons gives `admit`. Equality is sufficient for budget/freshness, but a full
capacity waits. Comparisons perform no arithmetic that can overflow u64.

CLI emits JSON and exits 0 for admit, 3 for wait/block. Invalid input uses the
existing CLI error path, stderr and exit 2. No files, keys or stores are written.
A caller must not turn wait/error into a default admit, or treat this decision as
an atomic reservation. Actual admission must recheck owned mutable capacity and
budget to avoid concurrent oversubscription. A credential can expire after a
successful probe; outcome receipts still matter.

## Verification and next integration

Six independent Root tests cover progress, exact boundaries, all refusal reasons,
combined failures, invalid inputs and the actual CLI reader/exit behavior. The
Flash implementation initially passed all five pure-function checks unchanged.
Root added CLI wiring. A Root test initially assumed invalid-input exit 1;
source inspection of `cli::run` confirmed existing exit 2 and the consumer test
was corrected. This was an oracle assumption, not a worker defect.

The current pilot separately probes OpenRouter before dispatch. It has not been
replaced by this reducer, and production DSH qualification stays unchanged.
Next vertical slice: bind probe facts to route/config digests, evaluate them at
admission, reserve under one owner, and persist outcomes automatically. Do not
advertise that future integration as implemented by this pure function.
