# DeepSeek Pro economy wave and Matt Pocock skills

**Date:** 2026-08-15

**Status:** Sol-adjudicated planning evidence; not implementation authority

> **Later full audit:** the current upstream remained on the same pin, but a
> complete 35-skill review and architecture deep dive narrowed several earlier
> `Wrap` dispositions to prose-only adaptations or benchmarks. The later
> [product-route and full Matt skills audit](deepseek-pro-product-route-and-matt-skills-full-audit-2026-08-15.md)
> supersedes this record for current backlog order, skill dispositions,
> learning-loop shape and the Pro→Flash experiment. This record remains the
> authority for the evidence actually collected in the earlier economy wave.

**Purpose:** spend transiently inexpensive DeepSeek Pro capacity on the
smallest evidence that can improve later Worker Orchestration work, while
reusing Matt Pocock's development workflow instead of recreating it.

> **Later evidence:** the local-read limitation described below was the state
> of the bare Harness connector. A later pinned `nono` wrapper proved a bounded
> read-confined process-cell route and promoted RTK for noisy `cargo test` output.
> See [ADR-0039](../adr/0039-run-deepseek-workers-in-nono-cells-with-bounded-rtk.md)
> and the [live evidence record](deepseek-nono-rtk-production-evidence-2026-08-15.md).

## Product conclusion

Today it is more valuable to prove that inexpensive agents can receive a
precise brief, work independently, criticize one another and recover after a
failure than to start ten agents on the product code.

The intended result is a repeatable production line:

1. the user and planner deliberately agree on the product;
2. the planner turns that understanding into an executable specification;
3. inexpensive Workers receive small, independently verifiable slices;
4. another provider finds different blind spots;
5. deterministic gates and Sol adjudicate both the work and the criticism;
6. only recurring, comparable evidence may improve future briefs or policy.

Matt Pocock already supplies much of steps 1–4 as composable skills. Our
product should reuse that intellectual work, while retaining the authority,
isolation, evidence, economics and session-lifecycle layer that those skills do
not provide.

## Evidence collected

Four independent `deepseek-v4-pro` processes inspected the current plans from
different angles: minimal Rust foundation, safe concurrency and improvement
loop, Matt Pocock skill reuse, and an adversarial portfolio critique. A fifth
Pro reconciled the four reports. All ran through Codex CLI `0.147.0` with the
`deepseek-pro` profile, provider `deepseek`, reasoning `high`. The custom
provider's native `spawn_agent` path remains unsuitable because its initial
payload was previously lost; the proven temporary route is ordinary
`codex exec --ephemeral -p deepseek-pro`.

The council agreed on these points:

- ten parallel product edits would manufacture integration debt before the
  orchestration assumptions are proved;
- H00 transport pre-flight and a disposable Worker/Critic benchmark can run as
  evidence without opening Worker Orchestration implementation;
- H00 is the first code slice already supported by the accepted delivery
  order; a minimal Rust journal is a later, separately authorized slice;
- full Work Packets, SQLite, copy-on-write sandboxes, GEPA, RTK and universal
  skill update machinery are premature for the first proof;
- upstream skills must be pinned and evaluated, never silently updated into
  live policy.

Unknown billing and quota were not inferred. The Product Owner explicitly
authorized DeepSeek Pro for this temporary planning/evidence wave; that does
not promote it into the durable Worker portfolio.

### Completed evidence wave

The four planned scratch experiments are now complete and Sol-checked:

- three Builders passed three one-defect Rust fixtures on their first attempt;
- three Critics produced one exact seeded finding and two correct empty reviews
  (`TP=1`, `FP=0`, `FN=0`, `TN=2`);
- the Rust isolation/replay spike passed its external acceptance script with
  disjoint writes, overlap rejection, one-writer integration, append-only
  replay, interrupted-job classification and no duplicate completion;
- the Matt workflow comparison added a contentful Decision Card, worker-aware
  spec, bounded tickets, reusable templates and an independent gate without
  removing the upstream tracer-bullet flow;
- the learning scorer emitted two `candidate` lessons, zero promotions and an
  explicit `unknown` marginal-value verdict because each comparable cohort had
  only one aggregate record.

These results prove the mechanics on small controlled fixtures. They do not
prove production economics, ten-way concurrency or a globally better Worker
policy.

## DeepSeek Harness adapter audit and live probe

The inspected checkout is
[`deepseek-ai/deepseek-harness`](https://github.com/deepseek-ai/deepseek-harness)
at commit `47f943859bef60e4160492346772ded9b24f765a`, local version
`0.1.0-rc.5`, MIT. It is a developer preview with explicit compatibility-break
risk.

Harness already supplies the parts we should not rebuild for an early pilot:
headless one-shot execution, exact DeepSeek Pro/Flash routes, durable compressed
session events, filesystem and shell sandboxing, permission receipts, tool and
skill discovery, subagents/workflows, cancellation through ACP and a plugin
architecture. Its ACP surface supports fresh sessions and cancellation but not
load/list/resume/fork/delete; headless itself prints only the final answer and
cannot reconnect to a running task. It therefore replaces the temporary
`codex exec` transport for experiments, not the future Rust Job/Receipt owner.

The local sandbox is an important limit, not a production isolation answer. It
confines writes but deliberately permits reads; the Code Mode worker is also
documented as containment rather than a security boundary. A model operating
on untrusted or confidential source could therefore read beyond its selected
workspace. Until an E2B, lightweight-VM or equivalent read-confined cell is
proved, local Harness dispatch is restricted to staged secret-free scratch
fixtures. A prompt is not accepted as a replacement for this boundary.

Sol ran four live probes from isolated workspaces:

1. A read-only receipt task completed through exact `deepseek-v4-pro`. The
   durable log recorded `permission/preset=read-only`,
   `sandbox/mode=read-only`, `approval/policy=ask`, the exact provider/model and
   a completed turn. The workspace hash was unchanged.
2. A blind write-capable Rust Worker implemented correct archive behavior but
   chose methods where the hidden consumer gate required free functions. The
   unchanged Sol gate rejected eight missing function symbols. The Worker had
   explicitly named this interface uncertainty in its report; a correction
   packet containing the exact consumer signatures then passed all four tests.
3. A comparable correction through Harness Code Mode also passed. Against the
   native-tool correction it used six rather than seven model steps, 1,767
   rather than 2,785 output tokens, and 64,384 rather than 77,568 cache-read
   tokens. This is one encouraging A/B, not enough evidence for a default.
4. The committed connector then repeated an exact read-only receipt and a
   write-capable one-line edit. Its logs proved the expected `read-only/ask`
   and `worker-write/never` permission pairs, exact Pro identity and completed
   outcomes; each workspace contained only the expected file. Disabling the
   headless title plugin reduced `session/title-llm-request` events to zero.

The first failed source launch also found an operational boundary: running the
TypeScript checkout directly outside its repository did not resolve workspace
packages. Building the shipped CLI fixed this and let the invoking directory
become the true Agent workspace. The configured `.env` was gitignored but had
mode `0644`; it was tightened to `0600` before any live call. No credential
value was printed or copied.

### Thin experimental connector

`scripts/run-deepseek-harness-worker.sh` is the only repository-side adapter.
It pins the audited Harness commit and exact Pro model, disables telemetry and
the headless-only LLM title call, verifies secret-file permissions, defaults to
read-only, and refuses write authority over the primary Delegate Opus checkout.
`--write` is intended only for a prepared Worker cell; `--code` opts into the
still-candidate Code Mode. Harness session evidence remains under `$DSH_HOME`.
Its `--check` path composes the selected Harness profile without model spend so
bad YAML, a missing build, a moved checkout or an unsafe secret mode fails
before dispatch.
Local `--write` additionally requires a disposable temp workspace and rejects
a workspace containing `.env`. This reduces accidental exposure but does not
pretend to add read confinement; real-source Workers still wait for the
Execution Cell backend.

The connector deliberately does not implement a queue, retry engine, session
manager, result database or Rust abstraction over Harness. Add those only when
the headless/ACP limitations become measured blockers.

### What the failure teaches

The first blind P2 failure is not a new universal prompt rule. It is one
observation that reinforces an already accepted invariant: a Work Packet must
bind the public consumer contract, not merely desired behavior and public
names. For the next comparable packet, expose exact callable signatures or an
equivalent compile-time consumer fixture before dispatch. If that change
reduces rework under the same Quality Contract in a second comparable outcome,
it becomes eligible for shadow evaluation; until then it stays a candidate.

Other observations remain below promotion threshold:

- Critics attempted `git status` in disposable non-Git fixtures; name the
  absence of Git only if the same wasted call recurs or an A/B shows value.
- Native Harness headless exposes a broad tool surface and spends a separate
  title call by default. The title call is safely removed for headless Workers;
  Code Mode routing remains task-family-specific and experimental.
- A foreground stream disconnect occurred in the earlier Codex route. Harness
  durable logs improve diagnosis, but headless cannot yet reattach to a live
  run, so it does not satisfy H00-style reconnectability.

## Sol adjudication and corrections

Sol accepts the common direction with five corrections:

1. A Product Owner, not Sol, ends planning-only mode for a code slice. Sol may
   recommend and enforce the boundary but cannot grant itself product scope.
2. The two open session decisions block the complete S00 product promise and
   holistic candidate-v3 recognition. They do not block isolated H00 transport
   hardening.
3. `RAS` is unresolved terminology, not yet a Product Decision. It blocks only
   a packet whose promised capability depends on its meaning.
4. Matt's most useful initial path must include specification, not only
   interviewing and ticketing.
5. A first proof needs a minimal Job/Receipt/Epoch record, not the complete
   future Work Packet digest graph. Safety invariants remain; unused ceremony
   does not.

## Matt Pocock adoption decision

The inspected upstream is
[`mattpocock/skills`](https://github.com/mattpocock/skills) at commit
`8b78b531ab965735c5dc74f6f7a219e1e37326df`, version `1.2.3`, MIT. It contains
35 `SKILL.md` files and intentionally favors small model-neutral skills over a
framework that owns the whole process.

### Pilot flow

| Upstream capability | Our disposition | Why |
| --- | --- | --- |
| `grill-with-docs` with `grilling` and `domain-modeling` | Wrap | Strong discovery and shared language; our plain-language Decision Card and anti-assent receipt remain authoritative. |
| `to-spec` | Wrap | Reuse synthesis; require a Worker-aware plan with observable outcomes and exact acceptance. |
| `to-tickets` | Wrap | Reuse vertical tracer bullets and dependency edges; add budget, blast radius, rollback, model/harness and provenance. |
| `tdd` | Wrap | Reuse red/green/seam discipline; the implementation Worker may not author or weaken its own final gate. |
| `code-review` | Evidence template | Reuse Standards-versus-Spec review; require heterogeneous provider criticism and Sol adjudication. |
| `writing-for-agents` | Adopt as authoring guidance | Its pointer and information-hierarchy discipline directly reduces Worker context. |
| `codebase-design`, `diagnosing-bugs` | Optional task-family guidance | Useful vocabulary and feedback-loop discipline, not control-plane dependencies. |
| `ask-matt`, `setup-matt-pocock-skills` | Reject as runtime dependencies | They assume Matt-owned routing/global installation rather than immutable run-scoped capsules. |

Matt does not replace our deliberate comprehension receipt, Sol authority,
Worker/model/harness-aware planning, immutable acceptance oracle,
cross-provider criticism, marginal-value economics, isolated workspaces,
single-writer integration, Session Manager or evidence-bound policy promotion.

### Updates without losing control

The safe lifecycle is:

`detect → pin bytes/commit/license/hash → diff → security and capability scan
→ quarantined shadow evaluation → Sol promote/reject → reversible activation`.

A new upstream commit never activates itself. `NO_CHANGE` is a successful
evaluation outcome. The first experiment should use pinned copies plus a
manifest. A Rust fetcher is justified only after that experiment demonstrates
enough update frequency or cross-harness friction to repay its lifecycle cost.

## Pareto backlog

### NOW — evidence, no product-repository writes by Workers

1. **Frozen Pro Builder/Critic benchmark.** A tiny disposable Rust fixture,
   Sol-frozen oracle and seeded semantic defects measure first-pass acceptance,
   rework, critic precision/recall, false positives, gate tampering and scope
   escape. Three Builders and three independent Critics are the maximum first
   cohort; the benchmark stops if identity/quota is unresolved or the oracle is
   not reproducible.
2. **H00 transport pre-flight.** Trace every ADR-0038 durability requirement to
   current TypeScript source or `MISSING`; freeze a
   disconnect → reconnect → same status/result without resubmission fixture.
3. **Isolation/replay spike.** In scratch only, snapshot a fixture dirty repo,
   create private full clones, admit two disjoint write sets, serialize
   integration and replay append-only receipts after a forced crash.
4. **Pinned Matt conformance experiment.** Run the pilot flow on one frozen
   product scenario; compare the upstream-only result with our wrapped result
   for comprehension, specification completeness, Worker executability and
   context size. Do not install or auto-update the family.
5. **Adapter capability matrix.** Record `PROVEN`, `UNSUPPORTED` or `UNKNOWN`
   for Codex/OpenCode/Hermes/Pi/Claude session operations. This may proceed in
   parallel but has lower immediate leverage until the two product choices are
   closed.

Each packet gets immutable input hashes, an exact output path outside the
primary checkout, at most three Attempts, a finite resource/deadline budget,
declared write and forbid sets, an external acceptance oracle and an explicit
stop/escalation reason. A Worker cannot accept or integrate itself.

### NEXT — code only after named authorization

1. **H00:** durable Delegate Opus transport hardening in the existing
   TypeScript bridge. It depends on E3 compatibility evidence and preserves
   exact Opus/subscription/sandbox/worktree/no-auto-integration invariants.
2. **R0/E2:** minimal Rust run-journal walking skeleton after H00 is green and
   after a separate authorization. Begin with an append-only local journal,
   content-addressed artifacts, illegal-transition and duplicate-effect tests,
   and restart reconciliation. Do not begin with SQLite, a queue framework or
   the full future Work Packet schema.
3. **S00:** only after the two remaining Product Decisions and the adapter
   matrix make the session promise honest.

### LATER — admitted only by measured marginal value

Full Session Manager, GEPA online promotion, RTK integration, Graphify in the
default path, copy-on-write/VM execution cells, a Rust upstream-skill updater,
complete Work Packet/SliceCompletion graphs and fixed `10 Pro + 10 Flash`
concurrency.

## Concurrency policy for the evidence wave

Capacity is not the default. Ramp `1 → 2 → 4 → 10` only after the previous
level produces an accepted artifact, survives cancellation and crash replay,
and leaves the integration queue and machine headroom healthy.

Stop admitting work when write sets overlap, a dependency is not accepted,
model/subscription/quota state becomes unknown, a heartbeat is missed, a
completed result cannot be replayed, integration falls behind, or observed
CPU/RAM/disk/process pressure crosses the envelope recorded by the spike.
Concurrency thresholds are measurements, not permanent policy constants.

## Narrow authorization boundary

The next code-bearing request, if the Product Owner chooses it, is:

> I end planning-only mode only for H00: make long Delegate Opus jobs
> reconnectable in the existing TypeScript bridge without changing the exact
> Opus model, Claude.ai Max subscription route, sandbox, isolated-worktree,
> Sol-authority or no-automatic-integration rules. Rust Worker Orchestration,
> Session Manager and all other product slices remain planning-only.

That sentence does not authorize the Rust control plane or the full product.

## Decisions still needed

Product decisions:

- after archive, store immutable raw transcript bytes locally or retain only a
  provider reference with a visible availability risk;
- in the first release, give Hermes/Pi/Claude discovery/search only with exact
  unsupported operations, or require full lifecycle parity.

Experiment questions, not Product Decisions:

- can Pro Builders and Critics improve accepted quality under a frozen oracle;
- which model × harness route wins for each task family;
- what concurrency level the machine and subscription actually sustain;
- whether Matt wrappers improve the unchanged Quality Contract enough to repay
  their context and maintenance cost;
- whether RTK, Graphify, GEPA or another mechanism adds attributable value;
- what the user meant by `RAS`, if a future packet depends on it.
