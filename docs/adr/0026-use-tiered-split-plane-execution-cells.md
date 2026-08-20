# Use tiered split-plane Execution Cells instead of one universal sandbox

## Context and motivation

Private Git state prevents Workers from racing each other, but it does not
contain filesystem reads, credentials, subprocesses, network access, resource
exhaustion, or hostile build scripts. A full virtual machine per Worker gives a
stronger boundary but can waste startup, storage, memory, and context setup on
small read-only tasks. More importantly, Luna and Flash subscription
authentication may live in the host harness or Keychain; copying it into every
VM would enlarge the secret boundary and undermine the reason for isolation.

The user's desired advantage is a clean prepared workplace: a fresh agent sees
only the accepted slice, exact context, tools, and skills it needs, while a
mistake cannot reach unrelated host state.

## Decision

Each Worker Attempt has two separately enforced parts:

1. the **Agent Shell** runs the exact model harness and approved subscription
   transport under a **Shell Containment Profile**, with provider-only egress,
   no repository mount, no arbitrary tool or deployment access, no unrelated
   Keychain access, and secret redaction from evidence;
2. the **Execution Cell** contains the run-owned workspace and executes
   brokered file, process, build, and test operations without provider,
   repository-remote, or deployment credentials.

Rust binds both parts to one Safety Envelope and brokers only typed operations.
Provider bearer material remains outside the Worker and is never copied into a
Worker image or made readable by the harness tool process. If a harness must run
inside a cell, it may reach only an external destination-bound egress proxy
which adds authentication and never returns the credential. A harness with
unbrokerable built-in host tools or an unprovable provider-only transport is
refused for that Invocation Plan; native Codex's preferred Luna candidacy does
not override this requirement.

Execution Cell backends are replaceable and tiered by the properties an
accepted slice actually requires:

- **P0 — process Execution Cell:** lowest setup cost for proven low-risk,
  narrowly scoped operations, with workspace-only access, no credentials and
  network denied unless an exact Slice capability requires otherwise. Pinned
  `nono` is also the leading Shell Containment candidate because it can isolate
  an agent and delegated tools under distinct policies. Shell and Cell profiles
  are separate: provider-only Shell egress must never become general Cell
  network. Registry profiles and audit output are still claims until hostile
  probes pass.
- **P1 — VM-backed OCI cell:** default candidate for untrusted coding, builds,
  tests, and network-denied Linux tooling on the current Apple-silicon/macOS 26
  target. Apple `container` is the leading compatibility spike because each
  OCI container runs in a lightweight VM. Only a run-owned workspace, pinned
  toolchain/image layers, and exact broker endpoints are exposed.
- **P2 — dedicated machine cell:** Lima or Tart-class VM for kernel, daemon,
  nested-container, macOS, or other workloads whose required isolation or OS
  semantics cannot be proven in P0/P1. This is exceptional, not the default.

Sol states the required isolation and workload properties in the accepted Slice
and Invocation Plan. Rust deterministically selects the cheapest backend whose
conformance manifest proves every property; neither Rust nor a cost estimate
may weaken Sol's requirements. Unknown filesystem, network, credential,
process-tree, resource, mount, or cleanup behavior fails closed. Backend labels
never prove security. Full independent clones remain the workspace correctness
fallback; a linked worktree is never the isolation boundary for an untrusted
Worker.

## Expected result

Most Workers should receive a small, clean, fast environment without seeing
host secrets or unrelated files. Riskier code can gain a VM boundary without
moving subscription credentials into the VM, while simple tasks avoid paying
the full VM cost. The backend can change as Apple `container`, nono, Lima, or a
future mechanism improves without changing Worker Brief, planning, or
acceptance semantics.

## Consequences

Split-plane execution requires tool brokering, a provider egress proxy or
equivalent credential boundary, and prevents use of harness
features that cannot be mediated safely. Apple `container` is not currently
installed locally and is pre-1.0. At decision time nono was also not installed;
the later pinned process-cell proof and its narrower current boundary are
recorded in ADR-0039. Candidate backends require
pinned installation, hostile conformance probes, performance measurements, and
failure/cleanup tests before activation. Some tasks will need more context or a
heavier cell than predicted; those failures become Safety Friction evidence,
not automatic permission expansion.
