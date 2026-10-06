# Per-invocation workspace history pilot

Load this reference when Root needs to compare an execution or correction after
later edits have overwritten its files. An invocation is one explicit provider
call; its before/after observations are separate from the existing cumulative
baseline-to-current worktree fingerprint.

## Admission and ownership

The pilot is off unless Root freezes `workspace_history` inside the original
`resolved_packet.execution_binding`, before preparation and understanding:

```json
{
  "contract": "scalens.workspace-history-pilot.v1",
  "max_raw_bytes_per_side": 33554432,
  "max_session_storage_bytes": 268435456,
  "max_invocations": 4,
  "expires_at": "2026-10-13T12:00:00Z"
}
```

Choose the actual expiry after `prepared_at` and at most seven days later.
These sample byte budgets are explicit pilot inputs, not automatic defaults.
Hard ceilings are 256 MiB raw per side, 2 GiB per session and four captures.
The existing one-correction production limit remains unchanged. No mutable
top-level request flag or legacy call can enable this feature after sealing.

ExecutionService owns capture under its controller, worktree and session leases.
Understanding performs no capture. Each execution/correction records before the
provider and after its return, including provider failure, before self-check.
The binding names the retained worktree owner, session, invocation, phase,
prepared digest and baseline commit. A correction retains the original worktree
owner rather than substituting the current delegation ID.

## Saved evidence and limits

Private evidence lives in the existing invocation directory under
`workspace-history/`: `pending.json`, raw before/after manifests and numbered
blobs, then one immutable `terminal.json` with `ready` or `unavailable`.
Controller death before terminal publication stays pending; restart never fills
it from a later live tree. Files are published without overwriting earlier data.

Capture includes tracked and nonignored untracked paths, original raw regular
file bytes, POSIX permission bits (`mode & 0777`), deletions and symlink target bytes. Symlinks
are stored as data and never followed for their content. Existing path limits
and managed-worktree checks remain; unsupported files or unsafe paths cannot
be labelled a complete snapshot. Repeated raw traversal checks detect changes
during capture. Observations prove captured contents, not authorship or an atomic
snapshot against arbitrary outside editors.

A short admission lease serializes byte reservations, not provider execution.
Pending calls reserve both raw sides plus bounded metadata; completed calls
charge the greater of logical size and allocated file blocks, with bounded
allocation overhead for tiny files. Each side allows at most 8 MiB of metadata
and allocation overhead beyond its raw limit. Existing
disk reserve/headroom remains mandatory. Expiry, quota, unsafe paths and capture
or publication errors produce explicit unavailability while preserving the
provider outcome, evidence and cost. No eviction or automatic TTL removal occurs.
Expiry blocks new capture; it does not invalidate an existing historical read.

## Root's historical read

Copy the exact saved `binding` into a private request file, for example:

```json
{
  "owner_delegation_id": "11111111-1111-4111-8111-111111111111",
  "session_id": "22222222-2222-4222-8222-222222222222",
  "invocation_id": "33333333-3333-4333-8333-333333333333",
  "phase": "correction",
  "prepared_delegation_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "baseline_commit": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
}
```

```bash
scalens opus workspace-history --state-dir DIR --request FILE
```

The reader compares the full expected binding and verifies all saved manifest
and blob hashes. Ready output contains `changes` with before/after entries or
null for addition/deletion, raw `content_hex`, mode, kind, size and SHA-256.
Hex preserves binary and symlink bytes without executing them. `stored_bytes`
reports logical length; `quota_storage_bytes` reports charged storage. Capture
timing covers traversal, raw reads, verification and blob sync before manifest
publication, not complete end-to-end latency. These and raw bytes are diagnostic
measurements, not demonstrated savings.
Missing, pending, unavailable, corrupted or mismatched history returns a typed
error without a partial changes list or live-files/HEAD fallback. Reading makes
no writes, provider calls or Git mutations.

Root still reviews the cumulative worktree diff and runs its existing acceptance
gate. This pilot adds no restore, automatic Git operation, retry, provider switch,
route qualification or H1 authority. Retain its private evidence until explicit
Root review and the existing storage/retention decision.
