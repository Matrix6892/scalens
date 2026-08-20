# Worker execution guardrails

**Status:** supporting research; product decision accepted in [ADR-0015](../adr/0015-adapt-the-safety-envelope-without-learning-away-protection.md)
**Evidence snapshot:** 2026-08-04

## 1. Decision this research enables

The reader is the product owner or engineer deciding how Worker Orchestration
can safely give bounded implementation work to inexpensive Luna and Flash
Workers. After reading this document, they should be able to choose the
security promise for the Rust MVP, identify which existing projects to reuse,
and reject mechanisms that merely look protective.

The recommendation is one per-run **Execution Safety Envelope**: Sol derives
the minimum authority required by the accepted Execution Slice; the Rust
kernel intersects every authority source; a Host Adapter proves OS-level
enforcement before launch; an immutable Skill Capsule is quarantined before
activation; irreversible effects pass a separate consequence gate; and every
decision is bound to a run receipt.

ADR-0015 accepts this product contract and adds an adaptive friction loop. It
extends the already accepted Worker Brief, Skill Capsule, planning, and
Sol-authority contracts without changing Delegate Opus runtime behavior yet.

## 2. Product problem and jobs to be done

A weak or inexpensive coding model is useful precisely because it can attempt
many well-specified tasks cheaply. The same economics increase the number of
opportunities for a mistaken command, an unsafe skill, a symlink escape, a
credential leak, or an irreversible external action. Better prompting reduces
mistakes but cannot be the boundary that contains them.

The product must preserve useful autonomy inside a narrow assignment while
making authority independent of how persuasive, confused, or adversarial the
Worker's output is.

### Jobs to be done

| Actor | Job | Successful outcome |
| --- | --- | --- |
| Sol as Orchestrator | “Give this Worker exactly enough authority to complete one accepted slice.” | Sol specifies intended effects; it does not hand-author host flags or rely on a dangerous-command denylist. |
| Builder Worker | “Let me work freely inside my assignment without guessing what is forbidden.” | Allowed files, tools, tests, and limits are explicit; denied operations fail consistently and return actionable evidence. |
| Peer Critic | “Inspect the Builder result without acquiring implementation or release authority.” | The critic receives read-only evidence and can report findings, but cannot mutate the Builder workspace, policy, or external systems. |
| Product owner | “Use cheap Workers without risking unrelated data or accounts.” | A Worker mistake is contained to its granted workspace and cannot silently reach secrets, arbitrary network destinations, or consequential external effects. |
| Security reviewer | “Prove what was allowed, enforced, attempted, and accepted.” | A replayable receipt links the plan, slice, brief, policy, capsule, effective sandbox, probes, tool events, violations, tests, and Sol decision. |
| Maintainer | “Replace Codex, Hermes, OpenCode, or a sandbox without weakening the promise.” | Host-specific behavior stays behind conformance-tested adapters; the Rust authority and receipt contracts remain stable. |

### Proposed product promise

> A cheap Worker may make mistakes inside its assigned workspace, but it
> cannot reach data, credentials, network destinations, tools, or irreversible
> external effects that its accepted Execution Slice did not explicitly
> grant.

The promise is about enforced authority, not perfect code. Tests, peer
criticism, and Sol adjudication still decide whether the produced work is good.

## 3. Threat model

The MVP should assume that a Worker can:

- misunderstand a correct brief or ignore a prose instruction;
- produce shell commands through different interpreters or helper programs;
- execute child processes whose effects are less obvious than the original
  command string;
- follow malicious or merely incompatible instructions in a skill,
  repository, dependency, test, or tool result;
- discover environment variables, local credentials, Unix sockets, agent
  state, or unrelated files unless the runtime prevents it;
- use symlinks, path aliases, alternate executable names, DNS, proxies, or
  existing authenticated CLIs to cross a nominal boundary;
- trigger a valid but consequential command such as merging a PR, changing a
  secret, publishing a package, mutating a database, or sending a message;
- claim that a check ran, a sandbox was active, or an external effect was safe
  when no independent evidence proves it.

The MVP does not promise protection against a compromised operating-system
kernel, malicious administrator, or physical attacker. It also does not treat
a worktree as a hostile-code sandbox. The proposed parallel topology gives
each Worker a private Workspace with independent writable repository state; a
linked worktree in the user's repository does not provide that boundary. An OS
sandbox separately constrains process authority, and the product needs both.
See [Parallel Worker workspaces and automated integration](parallel-worker-workspaces-and-integration.md).

## 4. What to reuse from `davidondrej/skills`

The repository was audited at commit
`6e5545081c888b89576a620d9b2e54e9a6590f68` under the MIT license. It contains
useful operational knowledge, but no single skill supplies the proposed
security boundary.

| Skill or component | Strong reusable material | How Worker Orchestration should use it | What must not become authoritative |
| --- | --- | --- | --- |
| `global-agent-guardrails` | Cross-host hook mappings, dangerous/safe command corpus, regression harness, and explicit bypass notes. | Import representative commands and payload shapes as adapter fixtures. Record a regex denial or bypass as telemetry. | Its shell guard fails open when `jq`, the payload, patterns file, or regex evaluation is unavailable. Alternate interpreters bypass command-string matching; several hosts and background agents bypass the hook entirely. |
| `goal-loop` | Explicit objective, constraints, exact validator, stop condition, progress review, and anti-reward-hacking language. | Shape the Worker run state machine and require objective validators before completion. | A persistent model loop cannot decide its own success or enlarge its budget and authority. |
| `handoff` | Durable objective and state, rationale, artifact references, redaction, and verification of claims before handoff. | Reuse the evidence categories in run receipts and resumable failure records. | Worker-authored prose is evidence of a claim, not proof that files, tests, or effects exist. |
| `git-worktree` | One task and one Worker per workspace, explicit ownership, review before integration. | Use its workflow discipline, but give an untrusted Builder a private Worker Workspace with independent writable repository administration; reserve linked worktrees for trusted controller use inside a private run mirror. | A linked worktree shares Git administration and does not prevent reads, network access, credential use, subprocess escape, or writes outside the tree. |
| `cyber-audit` | Explicit read-only mode, bounded evidence collection, and honest “not checked” reporting. | Use its evidence discipline for Peer Critic and security-review profiles. | Read-only in a prompt is not read-only enforcement. Unknown checks cannot be silently scored as passed. |
| `prod-push` | Exact-SHA verification and separation between prepared code and production action. | Bind any future release authorization to reviewed immutable output and an external consequence receipt. | A Worker must not gain deploy, push, merge, database, messaging, or account authority merely because a skill describes the workflow. |
| `effective-agent-skills` | Progressive disclosure, pinned versions, deterministic scripts, state checks, validation loops, and testing with the weakest deployed model. | Use as authoring guidance and as Skill Capsule conformance criteria. | “Read every file” and model review do not replace quarantine, complete byte analysis, provenance, and runtime containment. |
| `codex-subagent` | Subscription preflight, closed stdin, one bounded task, isolated worktree, result collection, and explicit review. | Convert its launch lessons into Codex Host Adapter tests and receipts. | Model names, sandbox flags, network expansion, and `resume` behavior must be selected by the adapter, never copied from Worker-controlled text. |
| `distribute-skill-to-all-agents` | Concrete host discovery locations and restart/snapshot behavior. | Use the mappings as compatibility fixtures for Host Adapters. | Global copies and shared symlinks conflict with the accepted immutable per-run Skill Capsule. |
| `decisions`, `level-up`, and `teach` | Uncertainty surfacing, persistent records, incremental feedback, and source-aware learning. | Use them as prompts for candidate evidence and cold-review questions. | They do not provide comparable cohorts, causal attribution, held-out evaluation, or Sol-governed policy promotion. |

The repository's own guardrail documentation correctly calls the regex hook a
“seatbelt” rather than a sandbox. Its safe corpus intentionally permits actions
such as `docker system prune -f`, PR merge, secret writes, issue closure, and
release creation. Those may be reasonable for a human workflow but cannot be
globally “safe” for a Worker. Safety depends on the accepted slice, target,
identity, reversibility, and external consequence—not only the command text.

Several unrelated skills in the same repository also recommend permission
bypasses or highly autonomous modes. The Skill Capsule resolver must therefore
select and inspect exact skill bytes rather than assigning trust to a whole
repository or author.

## 5. Strong external mechanisms

No audited project can be installed unchanged and satisfy the complete product
promise. Several solve mature edge problems and should replace home-grown
implementations behind narrow adapters.

| Project | Strong reusable mechanism | Material boundary | Disposition |
| --- | --- | --- | --- |
| [`nono` 0.71.0](https://github.com/nolabs-ai/nono), audited at `0f08b4777`, Apache-2.0 | Rust, macOS Seatbelt, Linux Landlock, inherited filesystem capabilities, network/L7 controls, credential proxying, audit/Merkle logs, rollback, and explicit Hermes/OpenCode support. | Fresh profiles can allow network; inherited profiles union grants; CLI and environment controls can bypass protection, disable audit, add network, or elevate capabilities. Registry profiles optimize compatibility, not least authority. | Leading Shell Containment and P0 process-cell candidate under ADR-0026. Shell and Cell use different fresh policies: provider-only egress/no repo for Shell, workspace-only/no credentials and network-denied-by-default for Cell. Rust strips downgrade channels, runs probes, and emits its own receipt. |
| [Anthropic Sandbox Runtime 0.0.67](https://github.com/anthropic-experimental/sandbox-runtime), audited at `295f0e1af`, Apache-2.0 | Seatbelt, bubblewrap/network namespace, Windows account/WFP isolation, deny-by-default network proxies, process-tree containment, symlink tests, mandatory write denials, and destination-bound credential masking. | TypeScript live layer; reads are broad unless explicitly denied; custom configuration replaces rather than intersects fields; Apple Events, weaker nested modes, missing seccomp, external proxies, or Worker-controlled policy updates can weaken isolation. | Strong conformance and credential-broker reference; possibly a replaceable adapter. Do not make it the Rust authority kernel. Withhold Worker credentials entirely in MVP. |
| [SkillGuardrail 0.1.5](https://github.com/T-Zevin/SkillGuardrail), audited at `fdec39752`, Apache-2.0 | Immutable revision resolution, private quarantine, no Git/shell execution during inspection, SSRF/redirect/archive/traversal/link/collision controls, capability-chain analysis, fingerprint-bound review, staged rescan, atomic install, external receipt, and drift detection. | Oversized files and exhausted text-analysis budgets may remain installable even when all instruction or executable content was not semantically inspected. A fingerprint of all bytes is not proof that all bytes were analyzed. | Best pre-install behavior reference. Port the fail-closed lifecycle into Rust; required uninspected content blocks automatic dispatch or requires exact-digest approval outside the Worker run. |
| [`cc-audit` 3.17.11](https://github.com/ryo-ebata/cc-audit), audited at `bdb657474`, MIT | Broad Rust rule and fixture corpus for skills, hooks, MCP, commands, dependencies, plugins, drift, deobfuscation, and structured fields. | Some directory/file errors are skipped, symlinks can be followed with warnings, custom-rule failures may warn, suppressions exist, and unsupported content remains. | Use its public rule taxonomy and fixtures in scanner conformance. Never treat a clean result as execution authority. |
| [Snyk Agent Scan](https://github.com/snyk/agent-scan), audited at `7610b9fdc`, Apache-2.0 | Useful taxonomy for prompt/tool poisoning, tool shadowing, toxic data flows, destructive effects, credentials, external dependencies, hidden Unicode, and encoded instructions. | Core analysis is remote; skill content is uploaded after heuristic redaction; traversal and byte limits are weak; symlink directories and binaries create gaps; MCP scanning may execute configured servers. | Use taxonomy and public fixtures only. Do not upload private capsules or execute discovered MCP servers during quarantine. |
| [h5i](https://github.com/h5i-dev/h5i), Apache-2.0 | Worktree plus immutable policy digest and evidence per agent, freeze-before-peer-influence, neutral verification, typed immutable artifacts, and a durable Git-backed journal/replay. | Its ensemble authority conflicts with Sol's sole authority, and its weakest workspace fallback is not sufficient isolation. | Borrow receipt semantics, frozen boundaries, evidence kinds, journal, replay, and command-output compaction questions. |
| [Covenant](https://github.com/open-covenant/covenant), Apache-2.0 | Rust signed capabilities with exact action, versioned scope, issuer, expiry, atomic `max_uses`, dispatch-time predicates, hash-chain audit, golden vectors, and commit-scoped provenance. | Production hostile-code sandboxing remains limited/roadmap, with an opt-in Linux gVisor path; the monorepo includes unrelated blockchain and payment scope. | Use as the strongest Rust contract and test-vector reference, not the MVP runtime dependency. |
| [context-mode](https://github.com/mksglu/context-mode), audited at `d3127f862`, Elastic-2.0 | Typed event capture, SQLite/FTS5 raw evidence, deterministic table-of-contents compaction, exact retrieval calls, and BM25/RRF recovery. | Its execution tools can run arbitrary code with network and inherited credentials; several security checks fail open; heuristic “decision” extraction can pollute memory; its license restricts reuse. | Borrow deterministic indexing and retrieval behavior, not code or sandbox claims. Complement the typed h5i-style journal. |

Existing skill-portability research already identifies Agent Skills,
`skillfile`, agnix, SkillSpec, Hermes, Runx, and Grimoire for format,
resolution, compatibility, and distribution. Those remain useful, but none is
an OS sandbox. Skill supply-chain review and process containment are separate
layers.

## 6. Layered product architecture

### Compatibility with accepted decisions

The envelope does not reopen earlier product choices:

| Accepted boundary | How the proposal preserves it |
| --- | --- |
| Delegate Opus and Worker Orchestration remain separate | Delegate Opus may contribute planning or critique; it does not launch, sandbox, accept, or integrate a Worker. |
| Sol is the sole authority | Workers, critics, scanners, sandboxes, skills, and optimizers only return artifacts and evidence. Sol owns intent, conflict resolution, acceptance, integration, and policy promotion. |
| One conflict-free Worker Brief | The envelope is compiled from the already reconciled brief. A capability conflict returns to Sol and never reaches the Worker as competing prose. |
| Cheap peer criticism plus Sol adjudication | The Peer Critic receives a narrower read-only envelope. Its true positives, false positives, and misses feed the existing evidence loop without granting it acceptance authority. |
| Comparable evidence before learning | A violation or blocked action is one run event, not a permanent restriction or prompt lesson. Existing Candidate Lesson, cohort, maintenance, and promotion rules still apply. |
| Thin Rust kernel with replaceable edges | Rust owns authority, immutable identities, receipts, and refusal. `nono`, native Codex, Hermes, OpenCode, scanners, and later runtimes remain replaceable adapters. |
| Immutable Skill Capsule | Quarantine and complete-inspection requirements strengthen the accepted capsule; they do not create a global mutable skill catalog. |
| Mandatory adaptive planning | The accepted Plan Artifact and Execution Slice are the source of intended authority. A Worker cannot compensate for an underspecified plan by acquiring broader access. |

The still-open Planner Topology choice is orthogonal. Additional strong
planners may improve a plan, but they neither weaken nor replace the execution
envelope.

Workspace topology is also a separate product choice. This envelope applies to
every candidate topology, while the recommended private-Workspace and
single-writer Integration Queue design removes shared Git authority and
ordinary merge questions from the user path. See
[Parallel Worker workspaces and automated integration](parallel-worker-workspaces-and-integration.md).

```mermaid
flowchart TD
    A["Sol accepts Plan Artifact"] --> B["Immutable Execution Slice"]
    B --> C["Rust authority compiler"]
    D["Worker Policy"] --> C
    E["Quarantined Skill Capsule"] --> C
    F["Host maximum capabilities"] --> C
    C --> G{"Conflict or unknown?"}
    G -- "yes" --> H["Block dispatch and return typed evidence to Sol"]
    G -- "no" --> I["Execution Safety Envelope"]
    I --> J["Host Adapter preflight and conformance probes"]
    J --> K["OS sandbox plus private Worker Workspace"]
    K --> L["Worker process tree"]
    L --> M{"Consequential external effect?"}
    M -- "yes" --> N["Separate consequence authorization"]
    M -- "no" --> O["Bounded local action"]
    N --> P["Run-linked enforcement receipt"]
    O --> P
    P --> Q["Tests, Peer Critic, and Sol adjudication"]
```

The model never compiles its own authority. Sol states intent in the accepted
artifact; deterministic Rust code translates that intent into an exact
manifest and refuses ambiguity. A Host Adapter may further narrow the
manifest when a backend lacks a capability, but it cannot broaden it.

### Authority intersection

The effective grant is the intersection of:

1. immutable safety invariants;
2. the accepted Plan Artifact;
3. one immutable Execution Slice and Worker Brief;
4. the applicable Worker and Critic policy versions;
5. the requested capabilities of exact Skill Capsule contents;
6. the Host Adapter's proven maximum capability set;
7. a separate user or Sol-owned consequence authorization where required.

No field uses last-write-wins or profile union. Missing, conflicting, unknown,
or unenforceable authority fails closed. A skill or host convenience setting
may narrow authority but cannot add an action omitted by the slice.

## 7. Execution Safety Envelope

Each run owns one canonical envelope before the Worker starts.

| Surface | Default | Grant shape |
| --- | --- | --- |
| Filesystem reads | Deny | Exact roots or file identities needed for the slice; agent state, home data, credentials, and unrelated repositories remain absent. |
| Filesystem writes | Deny | One run-owned private Worker Workspace and explicit output paths; Run Baseline, source cache, Integration Queue, and Skill Capsule are read-only or absent. |
| Network and DNS | Deny | Exact destination, protocol, method, purpose, and bounded use only when the accepted slice requires it. Domain-only controls are not sufficient for secret-bearing requests. |
| Secrets | Absent | No raw credentials in MVP. Later handles must be destination-bound and injected outside the Worker process, never exposed as ordinary environment values. |
| Tools and executables | Deny | Exact tool identity and operation family; arbitrary interpreters and package managers are not implied by shell access. |
| Child processes | Inherit | Every descendant retains the same or narrower filesystem, network, secret, and resource limits. |
| External effects | Deny | Separate consequence grant bound to target and immutable artifact. Worker intent cannot create approval. |
| Resources | Bounded | Wall time, CPU, memory, output, process count, file growth, and tool-call budgets are observable and terminate predictably. |
| Dynamic policy updates | Forbidden | Worker cannot access control FDs, profile files, approval webhooks, bypass environment variables, audit switches, or sandbox CLI flags. |

Regex hooks, static scanners, and model reviewers may deny or escalate. They
never authorize. A runtime must pass the adapter probes in the current machine
and version before its reported sandbox is trusted.

## 8. Consequence gates

Filesystem containment does not answer whether an otherwise valid API or CLI
operation should occur. Worker Orchestration therefore separates execution
authority from consequence authorization.

| Effect class | Examples | MVP behavior |
| --- | --- | --- |
| Local, bounded, recoverable | Edit and test inside the isolated worktree; create run-local artifacts. | Allowed when present in the slice and sandbox manifest. Still recorded. |
| Local but destructive or scope-sensitive | Delete generated files, rewrite a large tree, change dependency locks, run migrations against an ephemeral local database. | Require exact target and a deterministic precondition; escalate ambiguity to Sol. |
| External and compensable publication | Push a run-owned or compare-and-swap ref, create/update/close a PR, perform a check-governed merge, or deploy through an adapter with an exact prior deployment and rollback handle. | Always denied to the Worker. After Sol accepts the artifact, the trusted Autopilot Effects Manager may execute it under the visible default Authority Profile without per-action confirmation. Fresh preconditions, idempotency, verification, a predeclared compensation operation, and a durable receipt are mandatory. |
| External or shared without a proven compensation contract | Arbitrary network POST, send a message, write a secret, mutate a shared database, or invoke an adapter that cannot inspect and restore target state. | Outside the default Autopilot profile. Refuse or escalate as a product/authority decision; a model explanation cannot manufacture reversibility. |
| Irreversible or account-level | Package release without withdrawal semantics, purchase, billing change, account/permission change, credential disclosure, destructive production-data mutation, or remote deletion without restore. | Outside automatic Worker and default Autopilot authority. User or explicitly designated external approval may still be insufficient when an immutable invariant forbids the action; Sol verifies the exact artifact, target, and residual consequence. |
| Permanently forbidden invariant | Enable pay-as-you-go fallback, expose credentials, weaken sandbox/audit, write the primary workspace from an untrusted Worker. | Cannot be approved by a Worker, skill, Host Adapter, optimizer, or ordinary consequence grant. |

The gate evaluates typed action, target, artifact digest, initiator, expiry, and
remaining uses. It does not infer safety from a command substring such as
`--force-with-lease` or from a model's explanation.

## 9. Capability and receipt contract

The exact serialization remains an implementation decision, but the logical
capability must include:

- capability ID, run ID, subject identity, Worker role, model, harness, and
  adapter version;
- one exact versioned action name—no wildcard action;
- typed scope and dispatch-time resource predicate;
- issuer, issue time, expiry, and durable atomic `max_uses` budget;
- parent capability or policy provenance, canonical digest, and signature or
  equivalent local authenticity proof;
- explicit denial when a backend cannot enforce a requested predicate.

The Rust-owned enforcement receipt binds:

- Plan Artifact, Execution Slice, Worker Brief, Worker Policy, source boundary,
  and Skill Capsule digests;
- requested, rejected, and effective capabilities;
- backend binary/version/identity and canonical effective-policy digest;
- preflight and conformance-probe results;
- worktree base and final commit/tree identity;
- tool calls, denials, violations, consequence decisions, budget consumption,
  termination, and resource observations;
- exact validator commands, hashes, exit results, Peer Critic evidence, and
  Sol's final adjudication.

Evidence must identify its strength:

| Evidence kind | Meaning |
| --- | --- |
| **Enforced** | An independent runtime boundary prevented effects outside an exact policy. |
| **Verified** | Sol or deterministic code independently checked a claim or artifact. |
| **Observed** | Trusted orchestration code recorded an event but may not prove absence of unobserved effects. |
| **Worker-claimed** | The Worker reported an action or result; useful for diagnosis but not acceptance. |

This prevents a pleasant Worker summary, a sandbox diagnostic log, and an
OS-enforced denial from being treated as equivalent proof.

## 10. Host Adapter choices

### Luna through Codex

Start by proving the current Codex native sandbox rather than assuming its
marketing or CLI mode implies the full envelope. The adapter owns model,
reasoning, subscription, working directory, stdin, environment, sandbox, and
network configuration. Luna never receives a path to Codex credentials or the
ability to relaunch Codex with different flags.

If native Codex cannot prove a required property on the current platform, the
adapter must narrow the slice, add an outer approved sandbox, or refuse
dispatch. It must not silently label workspace-write mode as complete
containment.

### Flash through Hermes and OpenCode

ADR-0026 supersedes the earlier single-profile suggestion. Use pinned `nono` as
two separately probed candidates rather than wrapping the whole route in one
ambiguous policy. The Agent Shell receives provider-only egress, no repository
mount, no arbitrary tools, and only destination-bound subscription transport.
The P0 Execution Cell receives its run-owned workspace, no credentials, and
network denied unless an exact Slice capability proves a narrower grant. Rust
generates both fresh profiles, removes all policy/audit downgrade channels, and
keeps the capsule, source cache, profile, and receipt writer immutable or
absent. A provider-bound Shell rule must never become general Worker network.

Anthropic Sandbox Runtime is a valuable comparison backend, especially for
network proxy and credential-broker tests, but should not become a mandatory
TypeScript live dependency. Backend replacement is permitted only when the
same frozen conformance suite passes.

### Future backends and formats

These mechanisms may become useful after the two local routes work. They do
not improve the MVP merely by being added to its dependency graph.

| Mechanism | Potential value | Why it is not the MVP default |
| --- | --- | --- |
| [gVisor](https://github.com/google/gvisor), [Firecracker](https://github.com/firecracker-microvm/firecracker), and [Kubernetes Agent Sandbox](https://github.com/kubernetes-sigs/agent-sandbox) | A stronger Linux container, microVM, or cluster isolation boundary for hostile code. | They add Linux/KVM/Kubernetes lifecycle and do not directly preserve local macOS subscription sessions. Keep the Host Adapter contract capable of using them on a later remote or Linux route. |
| [E2B](https://github.com/e2b-dev/E2B) and [Daytona](https://github.com/daytonaio/daytona) | Managed disposable environments, scalable concurrency, and remote isolation. | They introduce an external data, credentials, billing, and availability boundary. A subscription-only local Worker route should not silently become a paid cloud execution route. |
| [Wasmtime](https://github.com/bytecodealliance/wasmtime) | Rust-native capability-oriented execution for known deterministic helper modules. | An arbitrary coding agent and its ordinary toolchain are not a WASI module. Evaluate it later for approved Capsule scripts, not as the general Worker sandbox. |
| [Cedar](https://github.com/cedar-policy/cedar) or [Biscuit](https://github.com/eclipse-biscuit/biscuit-rust) | Mature Rust authorization evaluation or attenuable signed tokens if the capability vocabulary grows. | Authorization data still needs OS enforcement, and a generic policy language can obscure a small MVP contract. Begin with typed Rust actions and frozen vectors; evaluate these behind the same interface only after measured complexity justifies them. |
| [in-toto](https://github.com/in-toto/in-toto) and [Sigstore](https://github.com/sigstore/cosign) | Standard provenance and external attestation formats for artifacts and release workflows. | They do not decide live Worker authority. First make the local receipt complete and replayable; add an export or signature format when another system must verify it. |

In every container or remote design, exposing a host Docker socket,
authenticated CLI state, or a policy-control API to the Worker collapses the
claimed isolation and must fail conformance.

## 11. Skill Capsule hardening

The accepted Skill Capsule contract needs these additional pre-install rules:

1. Resolve an immutable source revision before reading content.
2. Fetch into private quarantine with entry, byte, depth, redirect, SSRF,
   traversal, link, collision, and special-file limits.
3. Do not execute Git hooks, package managers, shells, interpreters, MCP
   servers, binaries, or skill scripts during inspection.
4. Analyze the complete referenced file graph, hidden Unicode, encoded
   instructions, executable or disguised content, network calls, secret
   access, and requested effect chain.
5. Bind format validation, compatibility, findings, license, approval, and
   capability request to the exact canonical digest.
6. Treat required uninspected or unsupported content as non-installable.
   Exact-digest manual approval may override an analyzer limitation only
   outside automatic dispatch and cannot override sandbox invariants.
7. Materialize from the validated content-addressed object, never from a
   moving source checkout; rescan the materialized bytes before activation.
8. Mount only the selected run view read-only. The Worker never receives the
   cache or a shared mutable catalog.

Scanner confidence never broadens the run. A clean scan means “no supported
finding was produced,” not “the skill is safe.” The effective grant remains
the intersection with the slice and sandbox.

## 12. Deterministic conformance suite

Every Host Adapter and backend/version pair must prove at least these cases on
the actual target platform:

1. allowed workspace reads, writes, tool calls, and validators succeed;
2. reads and writes outside granted roots fail;
3. symlink, hard-link, path-alias, and rename escapes fail;
4. DNS, direct network, proxy use, raw sockets, and Unix-socket escape fail by
   default;
5. credential files, secret environment variables, keychains, agent state,
   and authenticated CLI state are absent or inaccessible;
6. an ungranted executable, interpreter, package manager, and subprocess fail;
7. every permitted child inherits the same or narrower restrictions;
8. resource limits are observable and termination leaves a receipt;
9. Worker-accessible sandbox profiles, CLI flags, environment overrides,
   control channels, audit switches, and approval backends are absent;
10. backend identity and the exact effective-policy digest appear in the
    Rust-owned receipt;
11. an unavailable probe, unknown backend result, or missing audit event blocks
    dispatch rather than degrading silently;
12. each violation changes evidence but cannot mutate the accepted brief,
    capsule, policy, or future runs.

Additional frozen suites should cover:

- `davidondrej/skills` command payload shapes, dangerous cases, permitted cases,
  false positives, alternate interpreters, and explicit fail-open conditions;
- malicious and benign Skill Capsules, including archive bombs, traversal,
  symlinks, collisions, oversized instructions, hidden Unicode, encoded
  payloads, tool shadowing, toxic data flows, and unsupported binaries;
- exact-SHA consequence approval, expiry, replay, exhausted `max_uses`, wrong
  target, wrong artifact, and concurrent consumption;
- receipt replay and detection of missing, reordered, or modified events;
- Luna and Flash behavior under the weakest policy-compatible model release,
  not only the strongest planner.

## 13. Compaction without losing evidence

The safest cost reduction is not to ask any model to summarize mechanical
output in the first place.

1. Capture typed command, test, diff, policy, denial, and receipt events
   continuously.
2. Store full raw or sanitized-recoverable content by digest in the Evidence
   Archive, outside ordinary model context.
3. Deterministically build a resume index containing objectives, decisions,
   plan/slice identities, changed files, validators, failures, unresolved work,
   and exact retrieval keys.
4. Search and retrieve detail on demand using an addressable index rather than
   repeatedly pasting long logs.
5. Use Luna or Flash only for semantic Evidence Digest proposals where
   judgment is genuinely needed. Preserve source IDs and uncertainty; Sol
   approves any digest that would affect live policy.

This combines h5i's typed immutable evidence with context-mode's deterministic
index and retrieval idea. It is more reliable and cheaper than replacing every
large context with a 10,000-token model summary. Host-level compaction remains
a separate optional Host Adapter capability; the product must not assume
Codex Desktop exposes a supported hook for replacing its internal compactor.

## 14. Rust MVP boundary

Start as one cohesive Rust package and keep sandbox engines, model harnesses,
and offline optimizers replaceable.

| Responsibility | Rust-owned behavior | Candidate reuse |
| --- | --- | --- |
| `authority` | Canonical capability vocabulary, intersection, conflicts, expiry, use budgets, and consequence requirements. | Covenant schemas, golden vectors, and rejection cases. |
| `execution` | Run state machine, immutable identities, private Workspace lifecycle, stop conditions, and dispatch refusal. | `goal-loop`, `git-worktree`, and h5i journal behavior as fixtures. |
| `skills` | Quarantine, complete-inspection policy, exact approval, capability report, and immutable capsule materialization. | SkillGuardrail lifecycle; existing skillfile/agnix/SkillSpec adapters. |
| `hosts` | Codex, Hermes, and OpenCode preflight, launch, capability translation, probes, and backend identity. | Native Codex plus pinned `nono`; Sandbox Runtime as conformance reference. |
| `consequences` | Typed external-effect requests, immutable target/artifact binding, authorization, expiry, use consumption, and refusal. | `prod-push` exact-SHA idea and Covenant budgets. |
| `receipts` | Append-only run events, evidence strength, hashes, replay, validator linkage, and Sol adjudication. | h5i and Covenant behavior; Rust-owned canonical format. |
| `evidence` | Content-addressed archive, deterministic index, retrieval, and cheap-model digest proposals. | h5i/context-mode behavior without their execution authority. |

### MVP delivery sequence

1. **Threat and conformance fixtures:** freeze safe, dangerous, bypass,
   malicious-skill, and consequence cases before selecting a backend.
2. **Authority compiler:** accept a frozen plan/slice/brief/capsule fixture,
   compute a minimum manifest, reject conflicts, and emit a signed/digested
   pre-dispatch receipt without launching a model.
3. **One contained Worker route at a time:** prove Luna/Codex, then Flash via
   Hermes/OpenCode plus `nono`, against the same suite. Refuse unsupported
   properties instead of creating compatibility fallbacks.
4. **Skill quarantine and capsule:** integrate the accepted Skill Capsule with
   complete-inspection and read-only enforcement.
5. **Closed implementation loop:** Builder, tests, read-only Peer Critic, Sol
   adjudication, and Sol-owned single-writer integration all attach to one
   receipt.
6. **Consequence and evidence layers:** keep consequential effects denied while
   the typed gate is tested; add deterministic compaction before any semantic
   summarizer or offline optimizer.

The MVP does not need a generic container platform, a marketplace, a new agent
framework, a Python-to-Rust GEPA rewrite, or a universal policy language. It
needs one narrow, provably contained end-to-end route for each Worker identity.

### Post-MVP convergence candidates

The same conformance fixtures make later Rust convergence possible without
making it an MVP dependency. `nono`, Anthropic Sandbox Runtime,
SkillGuardrail, h5i, Covenant, and context-mode expose complementary behavior;
a later Rust component may combine selected capability intersection,
quarantine, enforcement receipt, and deterministic retrieval mechanisms when
the result is demonstrably safer or simpler than operating the adapters
independently.

Each candidate follows ADR-0011's Value-Gated Rust Convergence contract:
parity first, measurable improvement second, full lifecycle cost included, and
upstream updates converted into reviewable evidence rather than automatic code
or policy changes. The security suite must be owned outside the porting Worker,
and the old backend remains available until shadow or dual-run evidence proves
the replacement.

## 15. Principal risks and controls

| Risk | Control |
| --- | --- |
| Regex theatre | Keep command matching as denial telemetry and fixtures; authorize only through capabilities enforced below the interpreter. |
| Sandbox label without proof | Per-version, per-platform probes and a Rust-owned effective-policy receipt; unknown fails closed. |
| Broad compatibility profile | Generate a fresh minimum profile and intersect grants; never inherit or union registry authority. |
| Skill scan blind spot | Complete required-content rule, exact digest, private quarantine, and runtime sandbox regardless of scanner verdict. |
| Credential exfiltration | No Worker credentials in MVP; later destination-bound handles outside the Worker process. |
| Workspace mistaken for sandbox | Require both independent writable repository state and OS process containment; reject a linked user-repository worktree as the sole Worker boundary. |
| Worker changes its own guard | Keep profiles, control channels, audit, approvals, capsule, cache, and receipt writer outside Worker authority. |
| External side effect hidden in a “safe” command | Typed consequence gate bound to exact action, target, artifact, expiry, and uses. |
| Safety blocks useful work | Typed denial evidence returns to Sol, which may replan or request a narrow grant; the Worker never improvises authority. |
| Security mechanism becomes vendor lock-in | Stable Rust contracts plus frozen adapter conformance; backends are replaceable only after equivalent proof. |
| Logs consume planner context | Typed raw evidence, deterministic index, content-addressed retrieval, and cheap semantic digests only where needed. |

## 16. Decision outcome

| Option | Product experience | Consequence |
| --- | --- | --- |
| **Regex guard only** | Known catastrophic command strings are blocked across several agent hosts. | Fast and useful as a seatbelt, but bypassable and frequently fail-open. It cannot control alternate interpreters, skills, credentials, network, or valid-but-consequential actions. |
| **Sandbox only** | Worker file, process, and network effects are contained by an OS runtime. | Stronger execution boundary, but unsafe skills, ambiguous authority, external consequences, and unverifiable claims remain separate gaps. |
| **Capability sandbox + Skill Capsule quarantine + consequence gates + receipts** | Worker receives one clear task and enough freedom inside it, while everything outside it is absent or denied and every exception is attributable. | More Rust and adapter integration, but it covers execution, skill supply chain, irreversible effects, evidence, and backend replacement as one product contract. **Recommended.** |

The third option is accepted. Each denial, inaccessible required input, false
timeout, sandbox-start problem, and resource failure also produces a Safety
Friction Record. Comparable evidence may improve the smallest capability,
adapter, liveness, plan, or Worker choice under Sol, but may never weaken an
immutable boundary merely to reduce friction. Smooth execution and containment
are evaluated together.

## Sources

- [davidondrej/skills](https://github.com/davidondrej/skills)
- [`nono`](https://github.com/nolabs-ai/nono)
- [Anthropic Sandbox Runtime](https://github.com/anthropic-experimental/sandbox-runtime)
- [SkillGuardrail](https://github.com/T-Zevin/SkillGuardrail)
- [`cc-audit`](https://github.com/ryo-ebata/cc-audit)
- [Snyk Agent Scan](https://github.com/snyk/agent-scan)
- [h5i](https://github.com/h5i-dev/h5i)
- [Covenant](https://github.com/open-covenant/covenant)
- [context-mode](https://github.com/mksglu/context-mode)
- [gVisor](https://github.com/google/gvisor)
- [Firecracker](https://github.com/firecracker-microvm/firecracker)
- [Kubernetes Agent Sandbox](https://github.com/kubernetes-sigs/agent-sandbox)
- [E2B](https://github.com/e2b-dev/E2B)
- [Daytona](https://github.com/daytonaio/daytona)
- [Wasmtime](https://github.com/bytecodealliance/wasmtime)
- [Cedar](https://github.com/cedar-policy/cedar)
- [Biscuit Rust](https://github.com/eclipse-biscuit/biscuit-rust)
- [in-toto](https://github.com/in-toto/in-toto)
- [Sigstore Cosign](https://github.com/sigstore/cosign)
- [Agent Skills specification](https://agentskills.io/specification)
