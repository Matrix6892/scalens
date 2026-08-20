# Parallel Worker workspaces and automated integration

**Status:** supporting research; workspace topology accepted in [ADR-0014](../adr/0014-isolate-worker-runs-and-integrate-through-one-writer.md), default user experience accepted in [ADR-0021](../adr/0021-make-git-autopilot-the-default-experience.md)
**Evidence snapshot:** 2026-08-04

## 1. Decision this research enables

The reader is the product owner or engineer deciding how Worker Orchestration
can run many Luna and Flash Builders concurrently without corrupting the
user's checkout, sharing mutable Git state, exhausting the machine, or turning
every merge conflict into a user question.

After reading this document, they should be able to choose the default Worker
workspace topology and implement a bounded Rust MVP that produces one tested
Integration Candidate from many isolated Worker results.

The recommendation is:

> Create one immutable Run Baseline from the user's current source state, give
> every Worker a private clone/workspace with its own Git administration and
> safety envelope, and serialize accepted Change Artifacts through one
> Sol-owned Integration Queue in a separate integration workspace.

The physical backend may use copy-on-write files, a read-only object cache, or
later another VCS. “Worktree” in the product means an isolated Worker
Workspace, not necessarily `git worktree` attached to the user's repository.

The product decision is now accepted in ADR-0014. Physical backend selection
remains evidence-gated: Ephemeral Sandbox receives a compatibility spike before
a custom layered workspace is implemented.

## 2. Product problem and jobs to be done

Launching twenty model processes is easy compared with preserving one coherent
codebase. Native Git worktrees prevent Workers from editing the same filesystem
directory, but linked worktrees still share repository administration, refs,
objects, configuration, hooks, locks, and cleanup behavior. A mistaken or
untrusted Worker with ordinary Git access can therefore affect more than its
own files.

The user's checkout creates a second problem. It may contain staged, unstaged,
or untracked work that belongs to the user. Stashing, committing, resetting,
switching branches, or asking the user to choose a merge strategy transfers
orchestration cost back to the person the product is meant to help.

### Jobs to be done

| Actor | Job | Successful outcome |
| --- | --- | --- |
| Product owner | “Run many cheap Workers without supervising Git.” | The user receives one coherent tested candidate and is not asked about branch names, dirty state, textual conflicts, retries, or cleanup. |
| Sol as Orchestrator | “Turn a slice DAG into parallel work and integrate only verified results.” | Sol chooses slices and adjudicates real ambiguity; deterministic Rust handles workspace and Git mechanics. |
| Builder Worker | “Implement one slice in a stable private environment.” | The Worker cannot see or mutate another Worker, the user's checkout, shared refs, integration state, credentials, or remote Git authority. |
| Peer Critic | “Review one immutable result without racing its author.” | The critic receives the exact Change Artifact and evidence under a read-only workspace. |
| Integrator | “Combine accepted changes continuously and detect conflicts early.” | One serialized queue advances immutable Integration Epochs and produces attributable conflict or test evidence. |
| Maintainer | “Replace Git plumbing or workspace backends without changing product semantics.” | Snapshot, lease, result, merge, reconciliation, and receipt contracts remain Rust-owned and conformance-tested. |

### Proposed product promise

> Twenty Workers may execute concurrently, but no Worker shares writable
> source or Git authority with another. Worker Orchestration absorbs ordinary
> Git complexity, publishes accepted work through its visible Autopilot
> Authority Profile, and asks the user only when code reveals a genuine
> unresolved product decision or an effect has no honest compensation path.

The default promise includes trusted-control-plane push, pull-request
creation/update, check-governed merge, and deployments whose adapter proves a
target, health gate, and rollback handle. It does not give those powers to a
Worker, mutate a user-owned dirty checkout, or pretend that an irreversible or
account-level effect can be undone.

## 3. Why linked worktrees are not enough

A Git linked worktree has its own working directory and index, but its
administrative files remain attached to one common repository. This is useful
for trusted human workflows and insufficient as the only boundary for
untrusted Workers.

| Risk | Shared linked worktree consequence |
| --- | --- |
| Shared refs and objects | One Worker can move, delete, rewrite, pack, or otherwise interfere with state used by other worktrees. |
| Shared configuration and hooks | A local Git configuration or hook change can alter later operations outside the Worker that made it. |
| Shared locks and maintenance | Concurrent Git processes can contend over refs, index-adjacent administration, garbage collection, or worktree metadata. |
| Shared remotes and credentials | Ordinary Git configuration may expose fetch or push paths that the slice never required. |
| Cleanup authority | Force removal, branch deletion, pruning, and background cleanup can destroy unintegrated work or race another process. |
| No process containment | Worktrees do not restrict filesystem reads, network, secrets, subprocesses, CPU, memory, ports, or external effects. |

The Execution Safety Envelope remains mandatory. Workspace isolation and
process isolation solve different problems.

## 4. Workspace topology options

| Option | Product experience | Consequence |
| --- | --- | --- |
| **Linked worktree per Worker in the user's repository** | Very fast creation and low disk use. | All Workers share writable Git administration with the user and each other. Simple for trusted humans; too weak for inexpensive untrusted agents at high concurrency. |
| **Complete independent clone per Worker** | Strong Git isolation and simple failure containment. | Safe but repeats object storage, checkout, dependency setup, and cache cost twenty times unless the filesystem provides efficient copy-on-write behavior. |
| **Immutable Run Baseline + private Worker clones + one Integration Queue** | Workers receive independent refs and administration while sharing only immutable or content-addressed inputs. The user sees one integrated result. | Requires a Snapshotter, Workspace Broker, result artifacts, and serialized integration, but balances safety, throughput, disk, and automation. **Recommended.** |

The recommended topology can use a read-only Git bundle or object cache plus a
private writable object/ref layer for each Worker. A backend optimization may
reduce copying; it may never reintroduce shared writable refs or give Workers
access to the Integration Queue's repository administration.

## 5. Layered architecture

```mermaid
flowchart TD
    A["User-owned source checkout, possibly dirty"] --> B["Rust Snapshotter"]
    B --> C["Immutable Run Baseline"]
    C --> D["Read-only source/object cache"]
    E["Accepted Plan and Execution Slice DAG"] --> F["Scheduler and Lease Manager"]
    F --> G1["Luna Worker Workspace 1"]
    F --> G2["Luna Worker Workspace N"]
    F --> H1["Flash Worker Workspace 1"]
    F --> H2["Flash Worker Workspace N"]
    D --> G1
    D --> G2
    D --> H1
    D --> H2
    G1 --> I["Immutable Change Artifacts"]
    G2 --> I
    H1 --> I
    H2 --> I
    I --> J["Tests and read-only Peer Critic"]
    J --> K["Sol acceptance"]
    K --> L["Single-writer Integration Queue"]
    L --> M["Integration Epoch"]
    M --> N{"Conflict or regression?"}
    N -- "no" --> O["Next accepted artifact"]
    O --> L
    N -- "yes" --> P["Conflict Artifact and bounded repair"]
    P --> K
    M --> Q["Latest-source reconciliation"]
    Q --> R["Tested Integration Candidate"]
```

The parallel section ends at immutable Change Artifacts. Integration itself is
single-writer and deterministic. This deliberately trades a small serialized
merge cost for removal of shared-ref races and ambiguous repository state.

## 6. Run Baseline: dirty source without user interruption

The user's source checkout is an input, not a Worker Workspace and not an
integration target.

### Snapshot behavior

1. Record the current commit, index identity, tracked-file state, relevant
   untracked-file manifest, repository configuration needed for interpretation,
   and source-boundary policy.
2. Copy or filesystem-clone the permitted source into a private run staging
   area without writing the checkout, index, branch, stash, refs, or hooks.
3. Hash the staged tree and repeat the observation needed to detect files that
   changed during capture. Retry a bounded number of times or return a typed
   volatile-source result; never silently mix two moments into one baseline.
4. Exclude ignored files, credentials, agent state, build output, and unrelated
   untracked content by default. Include an untracked file only when the
   accepted source boundary identifies it as task input.
5. Materialize one run-local baseline commit/tree and canonical digest. All
   slices, workspaces, results, and receipts bind to it.

The Snapshotter never runs `stash`, commits to the user's branch, resets files,
switches the checkout, or asks how to handle “dirt.” Dirt is normalized into a
versioned run input.

### Reconciliation with later user edits

The user may continue working while Workers run. At the end, the Reconciler
captures a new source baseline and performs a three-way integration inside a
new private workspace:

- old Run Baseline;
- accepted integrated result;
- latest permitted source state.

Ordinary conflicts use the same automated conflict ladder as Worker results.
The original checkout remains untouched. If the source continues to change,
the system may produce a newer candidate or stop after its bounded retry
budget; it does not hide a race by overwriting user work.

## 7. Worker Workspace and lease contract

Every dispatch receives a unique Worker Workspace and an expiring Worker
Lease.

### Workspace identity

The workspace binds:

- run, plan, slice, brief, policy, source, Skill Capsule, and safety-envelope
  digests;
- Worker model, harness, role, adapter, and exact Integration Epoch;
- private filesystem root, private Git administration, result area, and
  resource namespace;
- permitted input roots, output paths, executables, validators, and network
  grant;
- wall-time, CPU, memory, process, file-growth, log, tool-call, and model-quota
  budgets.

### Worker Git authority

The Worker may inspect local history and diffs when useful. It never needs
authority to integrate. In particular, the Worker cannot:

- access the user's `.git`, the run mirror, another workspace, or the
  Integration Queue's refs;
- fetch, push, merge to a shared target, open a PR, modify remotes, or use
  repository credentials;
- choose its own base, rewrite the accepted slice identity, or publish a
  branch as completion evidence;
- decide which uncommitted files should be swept into a result.

The Rust harness captures the final filesystem tree after the Worker stops.
Worker-created commits are advisory local history; they do not define the
accepted result.

### Lease behavior

The Lease Manager supplies heartbeats, bounded renewal, cancellation, process
tree termination, and an idempotent result handoff. Loss of the parent process
or subscription capacity expires the lease and leaves a recoverable receipt.
The same slice is never accepted twice merely because a Worker was retried.

## 8. Scheduler and resource control

“Ten Luna and ten Flash” describes an available pool, not an obligation to
launch twenty jobs regardless of value or machine state.

The Scheduler considers:

- dependency-ready Execution Slices and declared file/output ownership;
- Luna and Flash subscription or provider concurrency and quota reserves;
- CPU, memory, disk, file descriptors, process count, and I/O pressure;
- build, test, database, browser, port, and other scarce-resource semaphores;
- setup cost, expected duration, cancellation cost, and current integration
  backlog;
- comparable evidence for which Worker is most efficient for the Task Family.

Independent slices may share one Integration Epoch. A dependent slice starts
from an accepted later epoch rather than guessing what an unfinished parent
will produce. This creates bounded **execution waves**: wide parallel work,
then continuous accepted integration, then newly unblocked work.

### Caches and local services

- Dependency sources and verified toolchains may be shared read-only.
- Writable build output, package state, databases, sockets, ports, and temp
  directories are per Workspace or use a concurrency-safe content-addressed
  service.
- Copying another Worker's mutable `target`, `node_modules`, database, or
  language-server state is not a cache optimization.
- Network-dependent setup occurs before dispatch or under a separate bounded
  preparation capability. Workers remain network-denied by default.

Backpressure is a product feature. When integration, tests, disk, or Sol review
cannot keep up, the Scheduler pauses new leases instead of manufacturing a
larger queue of stale branches.

## 9. Change Artifact: result without trusting Worker Git

After a Worker stops, Rust produces one immutable Change Artifact:

- Run Baseline and Integration Epoch identities;
- before/after tree digests and a canonical binary-safe diff;
- changed, added, deleted, renamed, generated, and out-of-scope path manifests;
- filesystem, symlink, executable-bit, submodule, and large-file changes;
- exact validators, outputs, exit states, resource use, and Worker claims;
- safety violations, denials, timeouts, and incomplete-result state;
- optional local commit history retained only as diagnostic evidence.

Out-of-scope changes, missing required evidence, forbidden file types, or an
unstable result block acceptance. Once accepted by Sol, Rust may represent the
artifact as a run-owned Git commit for efficient integration. The commit is
created by trusted orchestration code, not treated as valid because the Worker
created it.

The Peer Critic reviews this frozen artifact. It cannot observe an author's
moving workspace or modify the result it is judging.

## 10. Single-writer Integration Queue

The Integration Queue is the only component allowed to advance the integrated
run state.

### Queue algorithm

1. Select an accepted Change Artifact whose dependencies are present in the
   current Integration Epoch.
2. Verify its immutable identities and re-run cheap structural and scope
   checks.
3. Compute a three-way merge against the current integrated tree without
   touching a user or Worker working directory. Native `git merge-tree
   --write-tree` is a suitable replaceable MVP edge.
4. On a clean merge, create the next Integration Epoch with compare-and-swap;
   if another integration advanced the head, recompute rather than overwriting
   it.
5. Run the artifact-specific gate and the integration checks selected for the
   affected dependency surface.
6. Publish the new epoch only after those checks pass. Otherwise retain the
   previous good epoch and emit a regression or Conflict Artifact.

Accepted artifacts are ordered by dependency edges, then a deterministic
tie-breaker such as slice identity. File ownership and predicted write sets
reduce conflicts but never replace an actual tree merge and tests.

### Integration cadence

Integrate continuously after acceptance rather than waiting for all twenty
Workers. Early integration:

- shortens branch drift;
- exposes false independence and semantic coupling sooner;
- gives dependent Workers a stable newer epoch;
- attributes a regression to a smaller set of changes;
- limits the amount of work invalidated by a replan.

## 11. Automated conflict and regression ladder

The product distinguishes Git mechanics from product ambiguity.

| Level | Evidence | Action | User interruption |
| --- | --- | --- | --- |
| 0 — clean | Tree merge and selected gates pass. | Advance the Integration Epoch. | Never. |
| 1 — deterministic | Identical edits, rename bookkeeping, generated output, formatting, or another rule with an exact validator. | Rust applies the frozen rule and re-runs gates. | Never. |
| 2 — bounded code repair | Textual conflict or integration regression with an accepted product contract. | Launch a fresh Integration Repair Worker on the exact Conflict Artifact and permitted paths; cheap peer critique follows. | Never. |
| 3 — Sol adjudication | Multiple plausible repairs, critic disagreement, architecture impact, or repeated failure. | Sol selects or writes the repair, checks the complete integrated result, and improves future planning evidence. | Never for Git mechanics. |
| 4 — product conflict | Two accepted requirements cannot both hold, a safety invariant needs new authority, or user intent is genuinely missing. | Preserve both alternatives and request one product decision. | Yes, because guessing would change the product. |

A formatter, “ours/theirs,” file timestamp, Worker confidence, previous
resolution, or model majority never resolves a product conflict by itself.
Run-local conflict reuse may become evidence after repeated verified cases; it
does not become a global automatic rule from one merge.

## 12. Integration Candidate and Autopilot effects boundary

The closed Worker loop ends with one Integration Candidate:

- one exact tree and run-owned ref or bundle;
- complete slice and merge provenance;
- full selected test result and unresolved limitations;
- latest-source reconciliation identity;
- no dependency on a live Worker workspace.

The candidate is ready for Sol's final acceptance and then enters the trusted
Autopilot Effects Manager. The default project authority profile permits
ordinary remote Git publication and a deployment only where the corresponding
adapter proves exact target identity, fresh preconditions, required checks,
idempotency, and a compensation operation. The Worker never receives this
authority.

Every applied effect creates a durable receipt and an ordered compensation
chain. A pushed commit is compensated through revert history, a pull request
through close or supersession, a merge through a checked revert, and a
deployment through its recorded rollback handle. This is operational reversal,
not erasure: the receipt preserves residual consequences that cannot be
unsent. An effect without a provable compensation path is refused or returned
to Sol as a product-level decision. A manual or candidate-only profile remains
an expert opt-out rather than the default experience.

## 13. Rust controller and skill boundaries

High-concurrency correctness cannot live only in prompts.

| Owner | Responsibilities | Must not own |
| --- | --- | --- |
| **Rust Workspace and Integration Controller** | Snapshot consistency, workspace namespaces, leases, resource allocation, process cleanup, authority, result capture, path checks, merge computation, compare-and-swap epochs, receipts, and safe garbage collection. | Product interpretation, model judgment, or acceptance of code quality. |
| **Orchestrator skill used by Sol** | Slice/write-set planning, Worker selection, wave composition, review strategy, conflict classification, repair briefs, test selection, final adjudication, and candidate lessons from integration evidence. | Direct mutation of user dirt, weakening safety, or replacing deterministic Git checks with prose. |
| **Worker execution skill** | Execute one brief, respect scope, use the supplied workspace and skills, run required checks, report discoveries and evidence, and stop on a missing product decision. | Workspace creation, shared Git operations, merge/rebase/push, integration acceptance, policy mutation, or cleanup. |
| **Peer Critic skill** | Review an immutable Change or Conflict Artifact, produce evidence-backed findings, and learn from Sol's precision/recall adjudication. | Editing the artifact or deciding integration. |

The two skills improve from existing comparable-evidence policy. The Rust
controller changes only through ordinary tested product development. A Worker
cannot teach the controller to loosen a safety or Git invariant.

## 14. Existing mechanisms to reuse

### Source-audited references

| Mechanism | Strong reusable behavior | Boundary | Disposition |
| --- | --- | --- | --- |
| Native Git worktrees | Fast multiple checkouts and familiar branch tooling. | Linked worktrees attach to one repository and do not isolate Git authority or processes. | Use for trusted development and possibly inside a private run mirror, never as the sole Worker boundary in the user's repository. |
| Native `git merge-tree` | Performs a real three-way merge and returns a tree/conflict status without touching an index or working tree. | External Git remains part of the trusted edge; output still needs scope, receipt, and test validation. | Leading MVP merge engine behind a versioned adapter. Avoid experimental `git replay`. |
| [Ephemeral Sandbox](https://github.com/Ephemeral-AI-Lab/ephemeral-sandbox), audited at `e4974d1f9aac702b35e052629cb070c897989352`, MIT | Rust LayerStack/CAS, stable shared base, isolated writable sessions, bounded observability, hostile archive validation, authenticated gateway, and atomic all-or-nothing change publication. | It explicitly does not claim a hardened microVM boundary for mutually untrusted tenants; compatibility with dirty-source snapshots, Skill Capsules, local model routes, and our receipts is unproven. | Mandatory compatibility spike before custom workspace implementation. Candidate backend behind our contracts, never product authority. |
| [Worktrunk](https://github.com/max-sixty/worktrunk), audited at `286004f1e`, MIT/Apache-2.0 | Excellent Rust worktree UX, JSON status, hooks, local merge pipeline, integration-aware deletion checks, compare-and-swap race refusal, trash-first cleanup, and process reaping. | Designed for trusted human worktrees: shared `.git`, configurable hooks, stage-all, squash/rebase, `--yes`, force deletion, target-branch mutation, and asynchronous `rm -rf` are too much authority for an untrusted Worker. | Reuse behavior, fixtures, status UX, and cleanup questions. Consider a pinned trusted-controller adapter only inside the private run mirror; never expose its force or hook surface to Workers. |
| [Jujutsu](https://github.com/jj-vcs/jj), audited at `5adc319b3`, Apache-2.0 | Rust operation log, undo, lock-free operation model, multiple workspaces, first-class conflict commits, and automatic descendant rebase. | Git backend concurrency can still corrupt and recover by reindex; conflicted commits do not map cleanly to ordinary Git; shared repository authority and an additional VCS model remain. | Valuable integration-laboratory and conformance reference. Defer as a production backend until the simpler Git artifact/queue route exposes a measured limitation. |
| [h5i](https://github.com/h5i-dev/h5i) | Immutable policy/evidence per agent, freeze boundaries, durable journal/replay, and explicit evidence strength. | Its ensemble authority conflicts with Sol's role, and its weakest workspace fallback is not a sufficient isolation boundary. | Reuse artifact and journal semantics, not product authority. |

Worktrunk solves the human worktree experience exceptionally well; this
product has a different trust boundary. Jujutsu solves valuable concurrency
and conflict representation problems; adopting it before the Worker artifact
contract is proven would make a VCS migration part of the MVP.

### Later Rust convergence

The Workspace Controller itself is a suitable future Value-Gated Rust
Convergence candidate. It may combine Worktrunk lifecycle ergonomics,
Jujutsu-style operation evidence, h5i journaling, and native Git merge behavior
only after frozen differential suites prove that the integrated component is
better than replaceable adapters per total lifecycle cost.

## 15. State machine and receipts

The run state is explicit and restartable:

`planned → snapshotting → baseline-ready → leased → running → result-captured → validating → accepted/rejected → queued → integrating → integrated/repairing → reconciled → candidate-ready → retained/cleaned`.

Every transition is idempotent and records its predecessor. A process restart
replays durable state rather than inspecting directories and guessing what was
happening.

The receipt links:

- source checkout observation and Run Baseline digest;
- Workspace and Lease identities, backend, filesystem root, model, Host
  Adapter, Skill Capsule, and safety envelope;
- process lifecycle, resource budgets, cache identities, logs, violations, and
  termination reason;
- captured tree, Change Artifact, Peer Critic, validators, and Sol decision;
- Integration Epoch before and after, merge engine/version, conflict evidence,
  repair lineage, and regression checks;
- latest-source reconciliation and final Integration Candidate;
- retained artifacts, cleanup eligibility, process reaping, and actual cleanup
  outcome.

### Safe cleanup

The Rust controller may clean only run-owned, receipt-bound paths and refs after
the result is durably captured and no lease or process remains. Cleanup uses
exact namespaces, compare-and-swap ref checks, and a recoverable quarantine or
trash interval before deletion. Failed, conflicted, or unintegrated artifacts
follow a retention policy rather than a force flag. User worktrees, branches,
stashes, refs, and files are never cleanup candidates.

Delegate Opus worktree cleanup remains governed by its separate approval-only
contract. This research applies to the separate Worker Orchestration product.

## 16. Rust MVP boundary and sequence

Start as cohesive modules, not one service per noun:

| Responsibility | Rust-owned MVP behavior |
| --- | --- |
| `snapshot` | Read-only source capture, drift detection, source manifest, baseline tree/digest, and latest-source reconciliation input. |
| `workspace` | Private clone/copy-on-write materialization, namespace ownership, filesystem identity, and safe retention/cleanup. |
| `scheduler` | Slice readiness, Worker/model pools, leases, backpressure, resource semaphores, retry identity, and cancellation. |
| `result` | Filesystem capture, canonical diff/tree, scope validation, Change Artifact, and immutable acceptance input. |
| `integration` | Queue ordering, merge adapter, compare-and-swap Integration Epochs, Conflict Artifacts, regression rollback, and candidate publication. |
| `receipts` | Durable state transitions, evidence strength, replay, logs, and artifact relationships. |

### Delivery sequence

1. **Snapshot fixture:** prove that staged, unstaged, and explicitly selected
   untracked inputs become one consistent baseline without modifying the
   source checkout.
2. **Workspace isolation fixture:** create many private workspaces from one
   baseline and prove each has independent writable Git administration,
   filesystem output, cache overlay, and process namespace.
3. **Scripted parallel Workers:** simulate twenty results, failures, timeouts,
   overlapping files, and resource pressure without spending model quota.
4. **Artifact and queue:** capture results, integrate accepted disjoint and
   conflicting changes deterministically, and preserve the last green epoch.
5. **Two real Workers:** run one Luna and one Flash through complete safety,
   critique, integration, reconciliation, and cleanup paths.
6. **Measured scaling:** increase concurrency only while integration latency,
   Sol review, resource pressure, failure attribution, and total cost remain
   healthy. Ten plus ten is a stress target, not the first live test.

## 17. MVP acceptance checks

1. Creating a run never changes the user's files, index, branch, stash, refs,
   hooks, or remotes.
2. A dirty source state produces a reproducible Run Baseline or a typed
   volatile-source refusal; it never triggers an interactive Git question.
3. Twenty scripted Workers have no shared writable Git administration, result
   directory, temp directory, port, database, or mutable build cache.
4. Corrupting or deleting one Worker clone cannot alter the baseline, another
   Worker, accepted artifacts, or the Integration Queue.
5. Workers cannot push, merge, publish, change a shared ref, or define their
   result by self-authored commits.
6. Accepted non-overlapping results integrate deterministically regardless of
   completion order.
7. Overlapping or semantically incompatible results leave the previous green
   epoch intact and emit a complete Conflict or regression artifact.
8. A bounded repair can resolve a technical conflict; only incompatible
   product requirements reach the user.
9. A dependent slice cannot start from an unaccepted parent result.
10. CPU, memory, process, disk, model-concurrency, test, and integration
    backpressure prevent overload and are visible in receipts.
11. The final Integration Candidate is independent of live Worker workspaces
    and reconciled against an explicit latest-source baseline.
12. Cleanup cannot name or remove a user path/ref and cannot erase the only
    copy of an unintegrated result.
13. In a test remote, the default Autopilot profile can push an accepted tree,
    create/update and merge a check-governed pull request, and compensate each
    effect from its receipt without granting remote credentials to a Worker.
14. In a reversible test deployment target, Autopilot records the prior
    deployment, validates health, and restores that exact target on rollback;
    an adapter without this contract is refused before execution.
15. A plain-language undo request identifies dependent published effects,
    applies valid compensations in reverse order, revalidates the resulting
    state, and reports any residual external consequence.

## 18. Learning and efficiency

Parallel execution should improve planning rather than normalize conflict
repair. Every run records:

- predicted versus actual changed paths and dependency edges;
- workspace setup, cache, queue, test, integration, repair, and Sol-review
  latency;
- conflicts prevented by ownership, discovered by Git, and discovered only by
  tests;
- Worker failure, retry, cancellation, and wasted-compute rates;
- merge-repair precision, false repairs, regression attribution, and user
  escalations;
- accepted value per total model, machine, integration, and maintenance cost.

Repeated false independence should improve future slice boundaries and Task
Families. Repeated Worker-specific integration defects may improve its Brief or
Critic Policy. One conflict remains evidence, not a permanent merge rule.

## 19. Decision outcome

The first decision is the physical workspace topology:

| Option | What the user experiences | Recommendation |
| --- | --- | --- |
| Shared linked worktrees in the user's repository | Fast starts, but ordinary Worker mistakes can affect common Git state and create user-facing cleanup. | Reject for untrusted parallel Workers. |
| Full independent clones | Strong isolation with predictable semantics, at higher setup and disk cost. | Safe fallback and useful baseline. |
| Immutable run snapshot, private clone/workspace per Worker, single Integration Queue | Strong separation with reusable immutable inputs, continuous integration, and no interaction with user dirt. | **Recommended default.** |

The third option is accepted in ADR-0014. Git Autopilot is accepted in ADR-0021:
ordinary repository mechanics are handled by deterministic Rust and Sol rather
than exposed as user questions. The next action is not another topology choice;
it is an Ephemeral Sandbox compatibility spike plus conformance tests for the
accepted contract. Remote publication and reversible deployment are part of
the default visible Autopilot Authority Profile and are executed only by the
trusted control plane; non-compensable and permanently forbidden effects remain
outside that default.

## Sources

- [Git worktree](https://git-scm.com/docs/git-worktree)
- [Git merge-tree](https://git-scm.com/docs/git-merge-tree)
- [Worktrunk](https://github.com/max-sixty/worktrunk)
- [Jujutsu](https://github.com/jj-vcs/jj)
- [h5i](https://github.com/h5i-dev/h5i)
- [Ephemeral Sandbox](https://github.com/Ephemeral-AI-Lab/ephemeral-sandbox)
