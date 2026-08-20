# Keep the Evidence Archive local-first without making it a growth ceiling

## Context and motivation

The Evidence Archive will contain repository facts, Worker outcomes, critiques,
Sol adjudications, policy experiments, cost traces, and links to recoverable raw
artifacts. That material is valuable precisely because it can explain why the
system learned something, but it can also expose private code, product intent,
failure history, and model-performance profiles. Cloud synchronization,
cross-user learning, or implicit cross-project aggregation would add privacy,
authorization, deletion, and contamination risks before the MVP has proved
that its local learning loop creates value.

The user accepted a local, single-user, project-scoped MVP boundary, while
explicitly rejecting an implementation that would turn this safe starting mode
into an architectural ceiling. The first version must therefore be simple to
operate locally and already express the boundaries a later team deployment
will need.

## Decision

The MVP runs in a **local single-user deployment mode**. Evidence remains on
the user's machine, is scoped to one project namespace, is not synchronized to
a cloud service, and is not used to train or route work for another project or
user by default.

Local-first is a deployment policy, not a storage assumption. Every Evidence
Archive record and derived policy artifact is bound to an explicit
`EvidenceNamespace` containing a deployment identity, tenant/owner namespace,
project namespace, and policy namespace. The local MVP uses one local tenant
and one selected project, but it never relies on an unscoped global store or a
filesystem path as the semantic identity.

Every archive operation also receives an `AccessContext` containing principal,
deployment identity, granted namespaces, and purpose. The local MVP implements
one constant local principal and a simple namespace check; it does not build an
account system. Keeping the parameter in the contract prevents a later team
adapter from retrofitting authorization through every call site.

Rust owns a storage-neutral archive contract with these required operations:

- append immutable evidence with provenance and namespace identity;
- retrieve exact source artifacts and query only an authorized namespace;
- create a portable, manifest-bound export;
- request namespace deletion, prove that no active run or promoted policy still
  depends on the material, then emit a deletion or retained-dependency receipt;
- apply a versioned retention policy and provenance-preserving compaction;
- bind an optional encryption/key-provider reference without embedding key
  material in the record schema.

Logical content identity is computed over canonical cleartext artifact bytes
and remains stable across storage backends. Encryption is a storage-layer
transform; an encrypted backend may use a different physical object key but
must return and verify the same logical digest after authorized decryption.

The MVP implements that contract with an embedded local metadata store and a
local content-addressed artifact directory. Exact database and filesystem
crates remain evidence-gated, but the public domain types and receipts are
backend-independent. Credentials and bearer material are never archive
content; sensitive command or model evidence is redacted before persistence
while its identity and redaction receipt remain recoverable.

Cross-project and cross-user learning are disabled capabilities, not accidental
absence. A future team or hosted adapter must add authenticated authorization,
tenant-isolated keys, retention/deletion policy, audit export, and an explicit
opt-in rule for any cross-project cohort before it can satisfy the same
contract. A storage adapter, optimizer, or model may not silently widen a
namespace or reuse evidence outside its policy scope.

A deletion refusal is temporary and actionable, not an indefinite veto. Its
receipt must list the exact dependency and at least one valid resolution:
close/cancel an active run, retire or roll back a dependent policy, re-derive
that policy from retained evidence inside the same authorized namespace, or sever the content while retaining a
minimal provenance tombstone. Severing marks affected value claims stale and
applies their predeclared stale behavior; it never leaves a promoted policy
silently relying on evidence that no longer exists. After dependencies resolve,
the backend must be able to complete deletion and verify it.

Because cross-project learning is disabled in H1, deleting a local project also
retires or deletes its project-scoped derived policies; it cannot preserve them
by silently moving a generalized lesson into another namespace.

## Expected result

The MVP should be private and operable without a cloud control plane while
still producing evidence that can be exported, deleted safely, migrated, or
served by a future encrypted multi-tenant backend. Moving from one user to a
team should require a new deployment and authorization adapter, not a rewrite
of every run, policy, and evidence identity. Local projects should never
contaminate one another merely because they share the same machine.

## Consequences

Namespaced identities, export/delete receipts, retention policies, and storage
adapter conformance add work to a local MVP that could otherwise write
unstructured files. This is accepted because retrofitting tenancy and deletion
after evidence and policy dependencies exist is substantially riskier.

The decision does not promise cloud sync, organization accounts, cross-project
learning, automatic retention deletion, or encryption-at-rest in the first
release. Those remain later capabilities with explicit product and threat-model
decisions. Local export or deletion may be refused while an active run or
promoted policy still has an unresolved dependency; the refusal must name the
dependency and a resolution path rather than silently keeping or destroying
evidence. The MVP therefore needs deletion-after-retirement and tombstone
fixtures even though automatic retention deletion remains out of scope.
