# Resource-aware routing, fresh orchestrator context, and Execution Cells

**Status:** planning evidence; local compatibility is not yet proven
**Evidence snapshot:** 2026-08-08
**Decisions:** [ADR-0024](../adr/0024-select-complete-resource-aware-execution-plans.md), [ADR-0025](../adr/0025-rotate-sol-context-through-verified-epochs.md), [ADR-0026](../adr/0026-use-tiered-split-plane-execution-cells.md), [ADR-0027](../adr/0027-keep-evidence-local-first-with-namespaced-growth.md), [ADR-0028](../adr/0028-govern-economics-with-quality-floors-and-marginal-value.md)

## 1. Product question

The user supplied a conversation surveying frameworks for decomposition and
routing, then clarified the intended operating model:

- Luna uses the approved Codex subscription path, never API pay-as-you-go;
- harness choice and native capabilities should be learned per task rather than
  fixed globally;
- Workers and eventually Sol itself should receive fresh, deliberately small
  context;
- Worker roles rotate and heterogeneous providers cover each other's blind
  spots;
- sandboxing may use a lightweight VM when that earns its cost;
- exact thresholds should follow observed variance rather than intuition;
- RTK, Ponytail, and an adaptive grilling/planning process should remove waste
  and produce a development-ready document.

The central research question is therefore not “which router library wins?” It
is “which reusable mechanisms help Sol select and execute a complete safe plan
under subscription, quota, context, machine, and acceptance constraints?”

## 2. Shared-conversation synthesis

The shared conversation's strongest proposition is:

> Optimize complete execution plans, not isolated model calls, over quality,
> cost, quota, concurrency, latency, and failure risk.

It suggested a stack assembled from planning/decomposition systems such as
OpenFugu or AOrchestra, learned routers such as TRINITY/TinyRouter or Router-R1,
allocators such as MTRouter/OmniRouter, ParetoBandit adaptation, and a
quota-aware gateway.

That decomposition is useful as a catalog of responsibilities. It is not an
appropriate MVP dependency stack. Most projects assume API keys, per-token USD
prices, remote endpoints, or self-hosted inference; several are research
reproductions or narrow benchmark implementations. Installing all layers would
create multiple policy owners and still would not attest a Codex or OpenCode Go
subscription route.

The accepted translation is smaller:

1. Sol accepts one Plan Artifact and Slice DAG, then proposes a bounded
   portfolio of complete Delivery Routes for that same plan.
2. Rust recomputes requirements from typed facts and rejects routes that current
   quota, capability, safety, resources, or authority cannot execute.
3. Sol selects one route and records the decisive evidence for rejected routes.
4. Only after a frozen slice corpus executes every alternative may a learned
   method rank already-feasible slice routes in shadow; it never owns intent,
   decomposition, authorization, or acceptance.

## 3. Routing and planning projects inspected

| Project | Reusable mechanism | Why it is not the live MVP authority |
| --- | --- | --- |
| [AOrchestra](https://github.com/FoundationAgents/AOrchestra) | A subagent as `Instruction × Context × Tools × Model`; explicit fresh context and dynamic specialization; GAIA/SWE-bench/Terminal-Bench fixtures | Python, API keys, Docker/E2B/Daytona assumptions; planner framework would overlap Sol |
| [LLMRouter](https://github.com/ulab-uiuc/LLMRouter) | Broad router baselines; multi-round decomposition → KNN route → execute → aggregate | API-oriented and its own docs acknowledge latency, cost, and complexity; benchmark source, not product controller |
| [ACRouter](https://github.com/LanceZPF/agent-as-a-router) | CodeRouterBench and a useful commercial-CLI comparison surface | The CLI MVP is substantially keyword/subprocess routing; inference heuristics do not justify adaptive authority |
| [TinyRouter](https://github.com/harrrshall/tinyrouter) | Small learned head and an honest **oracle headroom** question: routing only helps when candidates differ by task | Heavy training assumptions, remote workers, no detected SPDX license; reported math result did not beat the best fixed model |
| [OpenFugu](https://github.com/trotsky1997/OpenFugu) | DAG/coordinator and planning-search reference | Independent reverse engineering, Python/torch/TRL/LiteLLM and API defaults; not official Sakana runtime |
| [MTRouter](https://github.com/ZhangYiqun018/MTRouter) | Multi-turn budget-aware objective and evaluation fixtures | Benchmark-specific environments and API assumptions; not a generic parallel Slice DAG scheduler |
| [ParetoBandit](https://github.com/ParetoBandit/ParetoBandit) | Apache-2.0 contextual bandit, budget pacing, drift forgetting, hot model registry | Standard reward/cost path uses live exploration and API USD/token; useful offline/shadow candidate after product evidence, not subscription authority |
| [vLLM Semantic Router](https://github.com/vllm-project/semantic-router) | Strong production control-plane and routing infrastructure patterns | Primarily targets vLLM/self-hosted model endpoints; does not replace Sol planning or subscription adapters |
| [Mahoraga](https://github.com/pockanoodles/Mahoraga) | Local-first LinUCB orchestration experiment | Small experimental project; heuristic quality scoring and incomplete live routing integration |

The first learned-routing gate should calculate oracle headroom before training
anything: if one exact route dominates a task cohort, a router adds maintenance
without value. When complementarity exists, compare a conservative Sol baseline
with an offline/shadow ParetoBandit-style ranker. No framework is installed in
the MVP merely because it appears in the shared architecture.

## 4. Local harness facts updated on 2026-08-08

Read-only local inspection found:

- native Codex CLI `0.147.0`;
- Hermes Agent `0.20.0`;
- native OpenCode `1.18.15`;
- Pi is not installed locally, although the inspected upstream snapshot
  `0524d6897f171d63a79e00946df8ce7f53c605fe` advertises Pi coding-agent
  `0.83.0`, OpenCode Go Flash, Luna/Codex OAuth, RPC, sessions, skills, and
  compaction;
- Hermes is currently configured with `provider: openai-codex`, model Luna,
  and `https://chatgpt.com/backend-api/codex`, which is strong candidacy
  evidence;
- the same Hermes configuration contains fallback providers, so it is not a
  product compatibility proof. A run-owned profile must disable fallback and
  attest the requested and effective provider/model/billing route.

Therefore the route order remains:

1. native Codex is the first Luna proof because it is the intended subscription
   surface;
2. Hermes may compete for Luna only in a clean no-fallback profile with the same
   exact subscription/model/reasoning receipts;
3. Pi may join after installation and the same proof;
4. Luna through OpenCode Go stays excluded by product decision;
5. Hermes, Pi, and native OpenCode remain the paired Flash harness candidates.

Harness features are selected by downstream return, not feature count. A
capability earns a policy rule only when a paired run shows that structured
output, exact skill preload, fresh/resume choice, compaction, command/workflow,
or bounded subagent use reduces defects, Sol effort, latency, quota pressure,
or total accepted cost. Unsupported or silently degraded invocation is useful
negative evidence.

## 5. Execution Cell candidates on the current Mac

The current host is Apple silicon running macOS 26.5.2. None of the candidates
below is currently installed, so this is source/platform evidence only.

| Candidate | Strong fit | Important boundary | Decision |
| --- | --- | --- | --- |
| [nono](https://github.com/nolabs-ai/nono) | Apache-2.0, cross-platform process sandbox; separate session/tool policies, typed filesystem/network/credential rules, L7 and invocation policy | No VM; registry profiles and claimed zero-latency safety need local hostile probes; the model must not control downgrade flags | Leading P0 Agent Shell and delegated-tool sandbox spike |
| [Apple container](https://github.com/apple/container) | Apache-2.0, OCI images, each Linux container in a lightweight VM, optimized for Apple silicon/macOS 26 | Pre-1.0 and not installed; Linux-only workload semantics; mounts/network/service lifecycle require proof | Leading P1 VM-backed cell spike for normal untrusted coding/build/test workloads |
| [Lima](https://github.com/lima-vm/lima) | Mature CNCF project, Linux VMs, file sharing and port forwarding, broad container-engine support | A general VM surface and automatic sharing are more policy to constrain; heavier than necessary for most slices | P2 dedicated Linux machine candidate |
| [Tart](https://github.com/openai/tart) | Near-native macOS/Linux VMs on Apple silicon, OCI distribution, CI-oriented cloning | Large images and machine lifecycle; license metadata requires exact-version review; usually unnecessary for a Linux code slice | P2 candidate when macOS/full-machine semantics are required |
| [libkrun](https://github.com/libkrun/libkrun) | Small embeddable VMM and fast isolation building block | Its own security model warns that guest and VMM share a security context and host isolation remains necessary; main 2.0 API is unstable | Later implementation reference, not first product backend |
| Firecracker | Strong Linux/KVM microVM design | Not native to macOS/Apple Virtualization; would require a Linux VM beneath it | Reject as a first macOS backend |

The useful composition is split-plane: the model harness and approved
subscription transport stay in a narrow host Agent Shell with provider-only
egress, no repository mount, no unrelated Keychain access, and evidence
redaction; file/process/build tools execute in the credential-free cell through
a Rust broker. Copying host OAuth or Keychain material into every VM is
explicitly rejected. If a harness must run inside a cell, a destination-bound
egress proxy outside the Worker adds authorization without returning bearer
material. Unbrokerable built-in host file/shell access fails the capability
gate; no preferred harness receives a weaker promise.

## 6. RTK, Ponytail, and planning support

[RTK](https://github.com/rtk-ai/rtk) is now a large Apache-2.0 Rust project with
100+ command filters and explicit Pi and Hermes integration. It accurately
states that output reduction is not equal to bill reduction. Telemetry is
opt-in and disabled by default, and its tee mode retains full failed output.

RTK should therefore be benchmarked as a pinned Evidence Compression Adapter,
not reimplemented and not globally hooked into the user's agents. Rust keeps
raw stdout/stderr, exit status, and recovery handles. Promote filter classes
individually when Worker quality and Sol effort do not regress; never compact
billing, sandbox, identity, authoritative tests, patches, or effect receipts.

Ponytail remains the default economy capsule. Grilling becomes adaptive
ambiguity discovery inside the Planning Intent Builder and produces the
user-readable Plan Artifact. It asks only questions whose answers cannot be
recovered safely from product decisions, repository evidence, or capability
facts, and stops when the plan is development-ready. Neither mechanism may
remove required safety or tests.

## 7. First disposable deployment adapter

The recommended first adapter is a **Vercel Preview Deployment** against a
separate test account/team and project with no production alias, production
environment variables, or production data. Project-scoped token enforcement is
unproven, so account/team separation is the outer credential boundary until E5
proves something narrower. Vercel's open-source CLI and documented preview
deployment identity provide a bounded initial surface:

- apply one exact built or source artifact to a unique preview deployment;
- record team/project/deployment ID and URL;
- independently health-check the URL and artifact marker;
- compensate by deleting the exact preview deployment and verify that its URL
  is no longer served.

This is deliberately not production promotion or `vercel rollback`. It proves
the generic Effect Adapter contract with a disposable remote effect and narrow
credentials. Non-web projects simply do not receive this capability. Later
adapters can implement prior-deployment rollback for staging targets after the
same conformance suite passes.

## 8. Rust convergence order

No orchestration framework is ported in MVP. The first Rust-owned behavior is
the product-specific deterministic Feasibility Gate and resource ledger, not a
rewrite of AOrchestra, OpenFugu, LLMRouter, or RTK. ParetoBandit may run only as
a pinned offline/shadow laboratory after comparable cohorts exist.

The first post-MVP convergence candidates are deterministic authority-adjacent
seams: tool broker, workspace/COW backend, journal, and evidence index. A
learned ranker remains in Sol's offline policy laboratory even if a later Rust
implementation executes the algorithm; kernel code never owns the choice.
RTK is already Rust and should stay an upstream pinned adapter unless a missing
filter or authority seam creates measurable product value that cannot be
contributed or wrapped.

## 9. Remaining white spots

The product direction is sufficiently complete to start bounded evidence
spikes. The following are engineering proofs, not reasons to reopen the product
architecture:

1. exact Luna subscription/model/reasoning/quota receipts in native Codex, then
   a clean Hermes no-fallback comparator and optional Pi installation;
2. Shell Containment plus Apple `container`/nono Cell conformance on provider-
   only egress, repository absence, filesystem escape, mounts, symlinks, process
   trees, network denial, resource exhaustion, credentials, redaction, crash
   cleanup, and startup/caching cost;
3. whether each candidate harness can route every file/shell tool through the
   broker without hidden host access;
4. repeated-run variance and oracle routing headroom before setting numeric
   topology, planner-sampling, concurrency, compaction, or promotion thresholds;
5. a separate credential-free Vercel test account/team/project, effective token
   scope, and exact preview deletion receipt;
6. exact post-MVP retention, encryption/key, authorization, and opt-in
   cross-project policies for a team Evidence Archive. The architectural
   boundary is now accepted: MVP is local single-user/project-scoped, every
   record is namespaced, and export/delete/storage-adapter contracts preserve
   future growth.

Items 1–5 are engineering evidence decisions with accepted success criteria.
Item 6 is a deliberately horizon-scoped future product decision, not an MVP
white spot; no team adapter may infer it from the local backend.
