# C/D — cancellation and dependency admission, observable contract v1

Status: Root specification for later packets; no claim of implemented behavior. Depends on A1 decision reader and B qualified execution policy. Exact Rust public signatures and private gates freeze with the relevant source snapshot before each Opus implementation. This document freezes meanings and outcomes; it grants no Worker filesystem or process authority.

## C: job cancellation

Public Root operations: request cancellation by exact durable job_id and stable idempotency key; retrieve same job. Acknowledgement means intent persisted,not process stopped. Confirmed cancellation requires current owner observation. User reason and known partial output/usage/worktree survive;user cancellation is never scored as rejected Worker quality.

Job and cancellation state are separate. Existing schema1 states remain readable. Versioned cancellation lifecycle requested→confirmed or too_late;owner loss remains unknown termination,not fabricated confirmed cancellation. Unknown record versions/states refuse without mutation. Successful delivered result remains available forever through existing retrieval,even if cancellation arrives afterward.

All record writers use one per-record serialization contract;worker lease remains independent and held across execution. A cancellation request must not be lost when the running worker later publishes an old in-memory record. Exact request replay is idempotent;changed same-key payload refuses. No use of transient heartbeat as proof of completion.

Provider-launch authorization and cancel request have an explicit linearization point. If cancellation wins before provider launch permission,no provider subprocess is started. If launch permission wins,cancellation is handled by the current owner and reported as an in-flight stop. Distinguish job claimed/preflight from actual provider launch in evidence.

Only the controller that owns the current Child/process group may terminate it. No external requester signals a PID from an old durable record. Process handling must bound stdin/stdout/stderr and descendant-held pipes under one monotonic deadline. Retain partial output and all observed usage on stop;unknown remainder is unknown. Lease loss never triggers automatic retry or broad process killing.

Independent cases: queued-before-launch no provider effect;running request acknowledged while still stopping;exact replay;normal completion wins publication race;cancel wins launch race;reopen after request-write and after result-write interruption;owner loss during request;partial output;unrelated PID reuse;descendant-held stdout;noncancelled timeout remains timeout. Root local Rust fixtures exercise races deterministically before any live limited qualification.

MCP and CLI expose matching operations and terminal vocabulary. Update all readers (get/status/cache/failure backlog/profile accounting) for the versioned meaning. A cancelled job may require Root cancellation disposition with quality not_applicable and observed cost,not fake accepted/rejected attempt. Freeze that accounting extension explicitly before dispatch;legacy readers fail visible,not reinterpret.

## D: reconciliation before admission

One view reconciles existing durable jobs,phase feedback and aggregate learning settlement. No duplicate global ledger. Phases join by verified stable envelope,packet,route/source and delegation/session ownership;prepared_delegation_digest changes at seal and is insufficient alone. Add explicit stable request identity to NEW jobs;legacy missing identity is unknown,never reconstructed from names.

Report separately: provider delivered,Root reviewed,phase feedback recorded,aggregate attempt settled,prevention qualified. A completed response with missing Root disposition is unresolved. Closing accounting does not qualify prevention. Root repair and environment failure remain separate from Worker defects.

A1 exposed an accounting case: a600s understanding timeout returned no complete
token usage,while AttemptReceipt v1 requires numeric input/output/cache counts.
The new accounting contract must represent unknown/partial coverage explicitly
and version it;never use zero or sum only known phases as if that were total
cost. The timeout itself stays a durable failed job with unassigned cause until
evidence resolves it. A later successful receipt cannot erase that attempt.

Opt-in versioned dependency binding for new packets names exact prerequisite envelope/obligation,not just model or task family. Host controller owns state-root resolution and verified evidence reading. A later actual dispatch must re-read the declared dependencies and A1 decision readiness;preparing early cannot bypass new debt. Hold the relevant admission decision through launch authorization using the same lock order as cancellation;do not hold a global store lock for the whole provider call.

Unknown/missing/stale/conflicting prerequisites refuse dependent work with named reason and preserved evidence. Independent same-family work remains eligible;changing model/family does not erase declared dependency. Legacy paths remain explicitly unguarded/unknown and never count as proof of this contract. Any trusted Root ability to omit a dependency is a declared scope limit,not automatic semantic detection.

A bounded repair exemption names the exact blocker,unchanged finite authority,and allowed corrective operation. No global ignore/waive or ordinary work renamed repair. Fresh source/skills/policy requires fresh preparation;old evidence remains immutable.

Independent cases: understanding/rebrief/sealed execution/correction join correctly;completed-but-unreviewed visible;feedback-only and settlement-only not complete;wrong owner/source hash cannot satisfy;prepared-before-debt blocked at launch;independent peer admitted;same dependency renamed family/model remains blocked;unknown legacy cannot satisfy;read/corruption/lock error fails closed;no mutation on refusal;reopen/replay exact. Only after these checks can D enable bounded production admission on declared new paths.

## Final full-cycle trial

Freeze a finite scenario matrix and budget BEFORE running E. Include one useful accepted delivery,one useful question with real owner response,one conflict stop,cancel/race,failed check,correction,feedback/settlement and reopening by a fresh reader. Every real-required adapter replaces the skeleton fake. Hold source/model/harness/effort/quality/authority comparable in any economic comparison;both arms may ask questions. Never replay a forbidden live operation as control.

Every case must meet the quality floor. Keep only a scoped trial with demonstrated useful effect/prevented error and a transparent cost observation;narrow to the observed useful class;remove an extra stage without demonstrated marginal benefit. No automatic lesson/policy promotion. Count rejected attempts and Root planning/review/integration;unknown costs remain unknown. One trial is not proof of persistent superiority.
