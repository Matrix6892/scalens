# Heterogeneous Worker portfolios and recoverable tool-output compression

**Status:** supporting research; heterogeneous portfolio accepted in
[ADR-0020](../adr/0020-route-a-heterogeneous-worker-portfolio.md); RTK adoption
pending a compatibility and quality benchmark
**Evidence snapshot:** 2026-08-04

## 1. Product problem

The product has two related opportunities:

1. Luna, Flash, and later inexpensive Workers can provide unusually strong
   cross-provider implementation, evidence gathering, and criticism when Sol
   changes their roles and topology by task rather than hardcoding one Builder
   and one Critic.
2. Those Workers should not spend model context reading repetitive command
   output that deterministic code can compact more cheaply.

The second opportunity is valuable only if compression does not hide the fact
needed to plan, debug, review, or accept the result. Token reduction is an
optimization of evidence delivery, never a replacement for evidence.

### Jobs to be done

| Actor | Job | Successful outcome |
| --- | --- | --- |
| Sol | “Choose the cheapest useful combination of independent model strengths.” | Worker topology changes from evidence; Sol retains planning and acceptance. |
| Planner | “Use cheap Workers for factual preparation without inheriting their conclusions.” | Repository facts have exact sources and can be checked before entering a plan. |
| Worker | “See the failures and structure that matter without drowning in progress output.” | Compact output is actionable and full evidence is one exact retrieval away. |
| Verifier | “Run authoritative checks independently of what the Worker was shown.” | Exit status, raw output, structured results, hashes, and artifacts remain canonical. |
| Product owner | “Save time and usage without losing quality.” | Accepted value per total cost improves; the product does not advertise shell-output reduction as total bill reduction. |

## 2. Accepted heterogeneous portfolio

The accepted policy is not “Luna builds and Flash criticizes.” Sol may choose:

- Luna builds, Flash criticizes;
- Flash builds, Luna criticizes;
- both produce independent candidates and Sol selects or synthesizes;
- each owns complementary vertical slices and cross-reviews the other's
  immutable Change Artifact;
- one gathers exact repository evidence for strong planning;
- one performs a bounded repair after the other exposes a failure;
- a later third, fifth, or sixth Worker joins only where marginal accepted
  value exceeds its complete cost.

Every topology records exact Worker, provider, release, harness, reasoning,
policy, role, task family, latency, quota, output, defects, false findings,
Sol-review effort, and accepted outcome. Bounded exploration prevents a fixed
early assignment from becoming folklore. A new model release creates a new
comparability boundary until transfer is demonstrated.

## 3. RTK source audit

[RTK — Rust Token Killer](https://github.com/rtk-ai/rtk) was audited at commit
`3044911b50bc59777d0dedbcd17eb513305c8de5`, package version `0.42.4`, under
the Apache-2.0 license. `cargo test --locked` completed successfully on the
audited source, including its large unit suite and integration suites for
search fidelity, exit codes, pipelines, guards, and compression behavior.

### Strong mechanisms

- One Rust binary with command-specific filters for Git, search, builds, tests,
  package managers, containers, cloud tools, and many other CLIs.
- Structured parsers where a tool supports JSON, NDJSON, TRX, or another
  machine-readable result; targeted line/block filters elsewhere.
- Child exit codes and signal-derived codes are preserved.
- `never_worse` avoids returning a filtered representation whose approximate
  token count exceeds the raw output.
- Many truncating filters emit a recovery hint to locally stored raw output;
  failure-oriented wrappers retain the failure output and summarize passing
  work.
- Hook adapters exist for Hermes, OpenCode, Codex, Claude Code, and other
  hosts, so their payload shapes provide useful conformance fixtures.
- Hook integrity checks, project-filter trust, private local files, and a broad
  test corpus show serious engineering rather than a README-only prototype.
- Local tracking records command category, estimated input/output reduction,
  and elapsed time, offering a starting point for an efficiency benchmark.

### Boundaries and failure modes

1. **The headline is shell-output reduction, not product economics.** RTK
   explicitly says that “up to 90%” applies to Bash output. It estimates tokens
   from character or byte length and cannot establish total context, output,
   reasoning, subscription quota, or accepted-result savings.
2. **RTK is not a sandbox.** It invokes ordinary Git, network, cloud, package,
   test, and shell commands. Its permission and rewrite layer cannot grant the
   Worker any authority; an outer Execution Safety Envelope remains mandatory.
3. **Several integrations intentionally fail open to the original command.**
   The Hermes and OpenCode plugins leave the command unchanged when RTK is
   missing, times out, or errors. The RTK hook documentation also records a
   Codex permission limitation that can allow by default. This is tolerable for
   an optional compression optimization only when the outer authority is
   unchanged and the receipt records the fallback. It is not a safety gate.
4. **Raw recovery is useful but not canonical enough for this product.** The
   default tee mode stores failures only, ignores small output, caps a file at
   1 MiB, rotates after 20 files, and the streaming capture itself caps each
   stream near 10 MiB. A successful compact response may therefore have no
   complete durable raw counterpart.
5. **Filtering can remove semantically relevant detail.** Aggressive source
   reading strips implementations and comments; Git diff and log filters omit
   detail; failures-only test output can hide context needed for diagnosis.
   “Shorter” and “faithful enough for one parser fixture” are not equivalent to
   “safe as acceptance evidence.”
6. **Global installation is the wrong authority boundary.** `rtk init` may
   patch agent configuration or instruction files and installs host hooks. A
   run-owned Worker must not change global host behavior or inherit mutable
   project-local filters.
7. **Local data needs product ownership.** Tracking is enabled by default and
   stores original command text and canonical project paths for a retention
   period. Telemetry is disabled without explicit consent, but the product
   should still disable RTK-owned telemetry and use its own run-scoped receipts.
8. **The current crate requires a recent Rust toolchain.** Direct dependency or
   source reuse needs a pinned compatibility spike rather than an assumption
   that the MVP toolchain already fits.

## 4. Recommended reuse boundary

RTK is a strong candidate **behind** a Rust-owned `EvidenceCompressionAdapter`.
It is not adopted as the orchestration runtime, sandbox, hook authority, Git
integrator, or canonical evidence store.

The compatibility experiment should evaluate a pinned RTK binary or selected
library/filter mechanisms under these rules:

1. The kernel executes an allowlisted exact command through the Safety Envelope
   and captures canonical stdout, stderr, exit status, timing, and structured
   artifacts before or independently of compaction.
2. The adapter receives only the output it is allowed to compact. It cannot
   change command authority, add network, read credentials, install global
   hooks, trust project filters, or mutate agent configuration.
3. The Worker receives the compact view, an exact raw-evidence identity, and a
   bounded retrieval operation. A filter failure returns the raw view and a
   typed efficiency event; it never changes whether the command may execute.
4. Authoritative validators consume raw or independently structured evidence.
   Billing, model identity, quota, sandbox probes, permission/audit records,
   source hashes, integration patches, security findings, and publication
   receipts are never accepted from a lossy view.
5. RTK tracking and telemetry are disabled. Worker Orchestration records
   command category, raw and compact sizes, retrievals, parse failures, latency,
   and downstream outcome in the Run Journal.
6. Built-in filter bytes, RTK version, configuration, and adapter version are
   pinned in the run receipt. No Worker-created filter reaches the live path.

## 5. Quality and economics benchmark

Shell-output shrinkage is a leading indicator, not the acceptance metric. A
frozen benchmark compares raw output with RTK/adapted output for representative
search, build, test, Git-inspection, and log tasks. It measures:

- exact preservation of exit status, failure count, file/line identity, and
  recovery of every omitted fact required by the task;
- Worker success, clarification, retries, wrong fixes, missed defects, and raw
  retrieval frequency;
- Sol review and repair time;
- command latency and local storage;
- actual host context or quota use when the host exposes trustworthy evidence;
- total accepted value per cost, not estimated bytes divided by four.

A filter class is promoted only when it stays within baseline quality noise,
never regresses a safety or acceptance invariant, and yields enough complete
savings to justify maintenance. A weak filter can be disabled per command,
Worker, task family, or repository without disabling the whole adapter.

## 6. Product conclusion

RTK confirms that a large amount of agent context can be removed by deterministic
Rust rather than another model call. Its strongest contribution is the filter
and fixture corpus, not its global hook installation. The recommended path is a
bounded compatibility benchmark followed by selective adapter reuse with
product-owned raw evidence. Value-Gated Rust Convergence may later internalize
the proven filter classes if that is cheaper and safer than tracking upstream;
porting them before the benchmark would merely recreate RTK.

## Sources

- [RTK](https://github.com/rtk-ai/rtk)
- [ADR-0006: Sol adjudicates work and peer critique](../adr/0006-sol-adjudicates-work-and-peer-critique.md)
- [ADR-0010: reversible Policy Memory](../adr/0010-keep-policy-memory-reversible-and-tiered.md)
- [ADR-0015: adaptive Execution Safety Envelope](../adr/0015-adapt-the-safety-envelope-without-learning-away-protection.md)
- [ADR-0019: worker-aware evolutionary planning](../adr/0019-make-planning-worker-aware-and-evolutionary.md)
- [ADR-0020: heterogeneous Worker portfolio](../adr/0020-route-a-heterogeneous-worker-portfolio.md)
- [ADR-0022: host-independent compaction](../adr/0022-keep-product-compaction-reversible-and-host-independent.md)
