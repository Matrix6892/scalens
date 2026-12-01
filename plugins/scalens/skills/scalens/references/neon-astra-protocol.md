# Neon–Astra/Sol dispatch and acceptance

Neon Root owns the consumer decision, private oracle, writer assignments,
integration, and verdict. Astra or Sol owns a bounded result. Sol ↔ Astra
is same-lab adversarial QA. Neon supplies cross-lab oversight of OpenAI
results and verifies the deterministic evidence. Neon exploration remains
advisory. Work follows current authorization and the project SOP.

## Anti-Spiral Author Contract

Freeze these fields and lint the exact brief with `scalens-v2 brief lint`
when the v2 runtime is available.

- One consumer outcome and the decision it changes. Pin source, inputs, tool,
  config and lockfile where material. Name the incumbent, measurement unit,
  comparison conditions, and a cheap smoke test of the actual consumer.
- A two-sided corridor `[floor, ceiling]`. The floor names required behavior,
  quality and evidence. The ceiling bounds paths, scope, and full effort.
  Give an explicit word cap and step cap. Default hypothesis report cap is
  120 words, with the command and pinned evidence linked.
- One writer per mutable resource, isolated writable paths and output,
  and a verified lease for shared state. Name dependencies, fallback actions
  already authorized, resource limits and recovery. If a pinned input changes,
  start a new version and invalidate dependent evidence.
- At a blocker, stop the affected path. Report the exact component, error and
  next discriminating check, and finish independent work. For a timeout,
  inspect the original ID and actual state before retrying. Retry only with
  known idempotency or confirmed non-execution. For a frozen artifact, prepare
  and verify a minimal versioned delta for any required re-approval.

## Mandatory Subagent Empirical Proof Directive

Embed this contract verbatim (or its Russian equivalent) in every `ambition-wave`
and implementation/QA subagent brief (enforced by `scalens-v2 brief lint --kind ambition-wave`):

> **Be empirical and prove empirically:** Never claim a speedup, fix, or invariant without executing the pinned command/oracle on the frozen input (`input_sha256` / binary SHA-256). Report negative results or falsified hypotheses **first** as `falsified_honest` with exact counterexamples, denominators, and before/after measurements. Never extrapolate to unmeasured hardware, skip end-to-end consumer checks, or treat `exit 0` alone as proof. Trigger the kill/revert rule immediately if the quality floor regresses.

## Reverse-Brief Economic Rule

R0 and R1 use zero extra turns. The Worker includes these three lines in its
normal response or kickoff and proceeds within the brief.

1. Consumer outcome and pinned input.
2. Expected pass and failure plus the command that distinguishes them.
3. Write boundary, budget and stop condition.

Use a separate pre-execution turn only when
`P(catch) * rework_cost > turn_cost`. For example, when rework costs twenty
turn-equivalents the threshold is above 5%. Estimate this for R2 money,
irreversible effects or multi-writer boundaries. Use one or two distinguishing
cases to correct misunderstandings before release of authorized execution.

## Expectation-First Oracle and Neon Paranoia Triage

1. Before reading the artifact or summary, derive expected output from the
   original requirement. On the pinned result run the real consumer and a
   material failure case. Record expected vs observed, command and version.
2. For each suspected finding ask **“Which decision changes?”** Reproduce
   before fixing. Merge findings that share a root cause. Rank confirmed issues
   by impact and evidence rather than by the number of observations.
3. After two confirmed findings, require positive expected value for further
   discretionary investigation. Compare expected avoided harm or rework with
   verification cost. Never spend 99% of effort on 0.1% of value. Run every
   mandatory acceptance check regardless of the discretionary cutoff.
4. Root issues `accept`, `bounded rework`, or `cannot verify`. Give an exact
   defect and fix boundary or name the missing access or evidence. Distinguish
   prepared, tested, verified and accepted. Record a confirmed recurring class
   via the [failure playbook](failure-classes.md).

## Empirical Astra / Sol Dispatch Guardrails (50+ Live Delegates)

1. **Pre-override stale `AGENTS.md` before wave launch (`FC-9`):** Sol infers
   priority from the latest instruction, while Astra treats stale prohibitions
   in `AGENTS.md` literally and stalls in `pending_request`. Update or place an
   explicit `Latest User Instruction Wins` override in the top 20 lines of
   `AGENTS.md` before spawning a wave.
2. **Split build and benchmark locks + RAM arena (`FC-10`, `FC-14`):** Hold
   `.cargo.lock` ONLY for `cargo`/`fplint`. Copy the SHA-256-verified binary
   into a private `<slug>/bin/` (or run via `scalens-v2 pin run`), release
   `.cargo.lock`, and run benchmarks under a separate `.bench.lock` yielding
   between balanced blocks. On Vint Hill, never build or stream heavy JSONL on
   HDD `/srv/agents` — use `/mnt/vint-build-arena/agent/<project>/{target,tmp}`
   (`CARGO_BUILD_JOBS=3`, `RAYON_NUM_THREADS=4`), and clean scratch on exit.
3. **Never revive crashed Codex workers via `t3_thread_send` (`FC-11`):**
   `thread/resume` hung 9/9 times after `codex app-server` crashes. Mark the
   attempt `ambiguous` via `scalens-v2 attempt recover` and spawn a fresh
   `delegate_task` referencing the preserved worktree files/commits on disk.
4. **End-to-End Consumer Gate & Explicit Delete-List (`FC-12`, `FC-13`):**
   Every algorithmic brief requires full-pipeline / mirrored end-to-end
   evaluation (paired stats across strata), never local micro-benchmarks alone.
   Every compression brief must list explicitly what legacy code/wrappers are
   authorized for deletion plus a hard LOC ceiling, and Root steers to stop
   micro-refactoring once the product floor is met.
5. **Mandatory Sol QA before merging Astra:** Always run an independent
   `GPT-6.2 Sol High` `Expectation-First` review on Astra deliverables across
   crate/API seams; reserve `Astra High/XHigh` for hard proofs and deep oracle
   or trust-boundary critique.
6. **Two-Layer Report Architecture:** Every finished attempt records one
   machine-readable receipt (`attempt_id`, `task_class`, phase `wall_secs`,
   `binary_sha256`, `fplint_clean`, `verified_bugs`, `paranoia_cut`,
   `failure_classes`, `end_to_end_verified`, `outcome` including
   `falsified_honest`) plus a ≤400-word operator summary (delta table,
   provenance line, TOP-5 `decision_changed` findings only). Synthesize the
   cross-project playbook via `scalens-v2 report synthesize`.

## Astra → Luna Hierarchical Delegation Default (Owner Policy 2026-12-01)

Whenever the user requests an **Astra** (`gpt-6.2-astra`) fleet — even without naming **Luna** (`gpt-6-luna`) — Root and Astra automatically evaluate whether attaching bounded child **`GPT-6 Luna` (`high`/`xhigh`)** workers adds net speed/quality (**owner default: spawn automatically when beneficial, no extra user ask**):

- **Split of responsibility:** Astra owns architecture, math, strict invariants, integration, and final synthesis; child `GPT-6 Luna` (`high`/`xhigh`, proven `2.6×` faster at `xhigh` than `max` at identical `fplint`-clean Rust) handles high-volume/routine Rust implementation, data harvesters, sweep runners, and boilerplate scaffolding. Skip Luna on small single-file proofs/audits where delegation overhead exceeds work.
- **Hard invariants (non-negotiable):**
  1. **Depth `<= 1`:** Astra may delegate ONLY to leaf `codex-pro20/gpt-6-luna` (`high` or `xhigh`) workers; Luna MUST NEVER spawn grandchildren.
  2. **Narrow-only authority:** Astra may subdivide its own frozen packet, budget, and write allowlist, NEVER widen intent, quality floor, write boundaries, or approval authority. **Root remains sole final acceptance authority.**
  3. **Disjoint ownership & isolated Vint RAM Arena:** Zero overlapping writable paths between Astra and any Luna child; every child uses a unique `CARGO_TARGET_DIR=/mnt/vint-build-arena/agent/<project>/<child-slug>/target` + `TMPDIR=.../tmp` (`CARGO_BUILD_JOBS=3`, `RAYON_NUM_THREADS=4`, `trap 'rm -rf "$ARENA"' EXIT`), zero local MacBook Air builds, default `<= 2` concurrent Luna children per Astra lead within host CPU/RAM and `codex-pro20` quota.
- **Mandatory T3 Brief Clause for Astra** (required because T3 forbids a child from spawning subagents unless its task explicitly authorizes it):

> **Hierarchical delegation authorized (owner default 2026-12-01):** You are explicitly authorized to invoke `delegate_task` on `codex-pro20` model `gpt-6-luna` (`high` or `xhigh`, max 2 concurrent children, depth=1 only) for bounded routine/volume Rust implementation, data harvesters, sweep runners, or boilerplate scaffolding whenever it materially improves throughput or quality — without asking the user. You own architecture, math, strict invariants, and synthesis. Enforce: (1) strict disjoint writable paths per child, (2) unique `/mnt/vint-build-arena/agent/<project>/<child-slug>/{target,tmp}` with `CARGO_BUILD_JOBS=3` and `trap 'rm -rf "$ARENA"' EXIT` (zero Mac builds), (3) instruct each Luna child verbatim: *"Start NO subagents"*, and (4) never widen intent, quality floor, or write scope — Root retains final acceptance.

## Codex verification phrasing

Use literal terms for authorized QA, such as “independent QA,” “false
negative,” or “missed diagnostic.” Describe the actual action, target and
scope accurately. Record any safety refusal and stop the affected route.
