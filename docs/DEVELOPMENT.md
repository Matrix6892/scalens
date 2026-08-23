# Development guide

## Scope

The repository and product name is now **Orch**; this guide covers the Delegate
Opus legacy compatibility adapter (currently available for bounded exact-Opus
planning/challenge calls; H00 durable jobs remain blocked), while Orch's
canonical orchestration skill lives at
`plugins/deepseek-harness-orchestrator/`.

This guide governs the **implemented Delegate Opus skill and MCP bridge**. The
H1 Worker Orchestration product is still planning-only beyond the implemented
Preview and separately authorized bounded P00 proof components; its accepted
v4 semantic/architectural foundation lives in
Product Alignment, ADRs, the agent-native foundation, technical specification
and executable plan. IA-0002 accepted the session-aware local application,
staged external Rust pilots and early Delegate Opus hardening; the Preview
closed raw-history/lifecycle scope. IA-0003 adds P00 and economically adaptive
N-level delegation without reducing H1. Bounded P00 authority was exercised on
2026-08-22, and an accepted real repeat through the bounded command completed
on 2026-08-23; H1 still requires separate Product Owner permission. Do not
turn planned Worker behavior into current bridge behavior by implication.

Delegate Opus lets GPT-5.6 Sol obtain one bounded pass from exact Claude Opus 5
through the user's Claude.ai Max subscription. Sol retains planning,
validation, FUSE reduction, integration and final authority.

## Source and activation

- Canonical source: `src/delegate-to-opus/`.
- Active Codex skill path: `~/.codex/skills/delegate-to-opus`, a direct symlink
  to the canonical source rather than a deployed copy.
- Runtime learning state: `~/.codex/state/delegate-to-opus/`; it is deliberately
  outside Git.
- MCP server name: `opus_subscription`.

Edit only the canonical source. After MCP source or dependency changes, run the
full checks and restart `/Applications/ChatGPT.app`; the persistent MCP process
does not reload generated JavaScript merely because source files changed.

## Repository map

```text
README.md                           canonical product explanation
LLM-INDEX.md                        task-specific reading router
continue.md                         current handoff only
apps/session-command-center-preview/ Rust Preview plus bounded `orch p00` local proof command
src/delegate-to-opus/
  SKILL.md                          compact runtime contract and router
  agents/openai.yaml                Codex UI metadata
  references/                       progressive-disclosure operating guidance
  scripts/mcp-server/               TypeScript bridge, generated build and tests
docs/audits/                         frozen current-runtime design evidence
docs/adr/                            accepted future-product decision records
docs/architecture/                   future-product contracts and build plan
docs/product/                        Product Alignment and PRD
docs/research/                       source evidence loaded only when relevant
scripts/                             bootstrap, validation and activation
config/nono/                         pinned provider-specific Worker Cell policies
src/deepseek-worker-skills/          cell-staged support skills, separate from Delegate Opus
plugins/deepseek-harness-orchestrator/  Orch's canonical orchestration plugin, learning/fallback validators and current Worker adapters
```

## Current Orch Worker flow

1. Sol freezes a host-neutral CurrentOrchBriefInputV1 and chooses a proven route from
   `plugins/deepseek-harness-orchestrator/assets/capability-profiles.json`.
   A packet that crosses a real component edge includes only its optional
   evidence-backed `boundary_contracts`; an internal change omits them.
2. `delegation_cycle.py prepare` requires exact `runtime_host_route_id`, calls
   the namespaced selector and then `brief_compiler.py`. Its
   `LessonSelectionReceipt` and `PreparedDelegation` bind selection, resolved
   input, route manifest, actual staged `SKILL.md` bytes and — for execution —
   the accepted UnderstandingReceipt digest. The Brief keeps stable cacheable
   protocol first, bounded context and lessons next, task data last.
3. New, interdisciplinary, medical/business or externally effective work
   passes an UnderstandingReceipt before execution. A mechanical verified
   repeat may skip it. Every supplied boundary maps to its Sol-frozen oracle;
   an unknown or contradictory boundary blocks execution instead of being
   guessed by the Worker.
4. The connector stages only curated cell-local skills and runs an exact
   manifest route. DSH RC7 uses the pinned `nono` credential proxy; native is
   standard-equivalent and code is PTC-equivalent. OpenCode CLI `1.18.21` is a
   second durable adapter for isolated cells, not a claim of equivalent
   credential containment.
5. Sol validates deterministic gates, an independent Critic and a per-actor
   AttemptReceipt from durable session logs. `delegation_cycle.py settle`
   accepts only the matching PreparedDelegation plus Sol event and records
   accepted, rejected and zero-delivery attempts. The Worker cannot accept
   itself; exact settlement replay is idempotent, while rework needs a fresh
   prepare/session.
6. Every adjudicated outcome enters the local ledger before another Brief.
   `route_fallback.py` may then propose one proven single-axis alternative for
   a typed zero-byte/no-effect failure. The next attempt still needs a fresh
   selector call and Brief; the policy cannot launch, activate lessons, widen
   budget or replay partial/possibly effective work.

The Sol-only `activate/select/deactivate` lifecycle belongs to
`delegation_ledger.py`. `delegation_cycle.py` deliberately exposes only
`prepare/settle`; preparing or recording an attempt cannot activate a lesson.

For bounded P00 components, Rust owns the `plan → prepare → status → finalize`
state/effect boundary, typed evidence validation, structural review/adjudication
and deterministic Closure persistence. Fixed Node source-epoch/snapshot and
Python checkpoint/trusted-local-Git processes remain digest-bound
`bootstrap_external` adapters; they receive no live policy or acceptance
authority. Product Alignment, model dispatch, Worker/Critic execution, repair
and Sol adjudication remain current-Orch responsibilities outside the command.

Use `delegation_cycle.py settle` for cycle-prepared work; direct
`brief_compiler.py validate-attempt RECEIPT.json` remains a lower-level or
legacy validator. Every actor must have actual `ponytail` and `orch-worker`
skill calls plus its task-specific skills in the durable log; a model's
`skills_invoked` prose alone is not evidence. Current registry `active` means
only selection-eligible bounded Candidate Lesson trial under single-user
host/skill authority, not H1 Active Policy.

## Current runtime flow

1. Sol reads the compact router and decides between `SOL_ONLY` and one Opus
   pass: `PRODUCE`, candidate-visible `CHALLENGE`, or blind `INDEPENDENT`.
2. Sol freezes an independent validation method: deterministic gate, source
   verification or Sol-owned rubric.
3. The bridge proves Claude.ai Max subscription routing, disabled extra usage,
   quota reserve and exact model identity before spend.
4. The bridge maps only allowlisted workflows, effort, web, fan-out and
   filesystem boundaries. Unknown or silently degraded authority fails closed.
5. Sol validates the result. `FUSE` is Sol's reducer over substantive
   independent views, never a Claude slash workflow or fan-out alias.
6. Sol may record compact outcome evidence. Raw prompts, answers, credentials
   and OAuth material do not enter the adaptive profile.

Stable pass tags are `opus-produce`, `opus-challenge` and
`independent-opinion`; `sol-opus-fuse` is valid only with the independent pass.
Generic execution tags may be telemetry, but must not contaminate
domain-specific adaptive notes.

## Invariants that code must enforce

- Claude access is Claude.ai Max subscription only, exact `claude-opus-5`, with
  no Anthropic API billing, usage credits or provider fallback.
- Missing or malformed billing, model, quota, credential, sandbox or capability
  evidence blocks the exact call.
- Opus never writes to the primary workspace. Any write-capable pass uses a
  bridge-owned isolated worktree.
- The bridge never merges, pushes, opens a PR, deploys, publishes or
  automatically cleans a worktree.
- Public web, fan-out, slash workflows, effort and filesystem access stay
  within the runtime allowlists and quota reserves.
- Learning can improve routing and prompts only after comparable Sol-reviewed
  evidence. It cannot loosen an invariant or accept its own output.
- Deterministic tests, hashes, source checks, lint and type checks take
  precedence over model confidence.

Every enforcement change needs a deterministic negative test. A prose promise
or self-review is not an enforcement mechanism.

## Which documents to update together

| Change | Minimum synchronized surfaces |
| --- | --- |
| Routing semantics or when Opus adds value | Runtime skill contract, orchestration router, MCP description if observable, evals |
| Claude Code workflow, timeout, liveness or filesystem behavior | Claude Code playbook, bridge implementation, deterministic tests, MCP description |
| Billing, identity, quota, credentials or sandbox | Bridge enforcement, tests, runtime contract, relevant ADR/research if the future boundary changes |
| Public skill behavior or arguments | Runtime contract, UI metadata, MCP schema/description, evals and tests |
| Future Worker Orchestration decision only | Product Alignment or Intent Amendment, ADR with motivation/outcome, technical/product spec and executable plan as affected; no current runtime edit |

For current collaboration work, read the orchestration router. For Claude Code
execution, read the Claude Code playbook. Load other references only when the
change touches them.

## Development workflow

On the first checkout or after a dependency change:

```bash
./scripts/bootstrap.sh
```

For a normal change:

1. inspect `git status --short` and preserve unrelated work;
2. run `./scripts/check.sh` to establish the actual baseline;
3. edit canonical source and synchronized documentation/evals;
4. add deterministic tests for every new enforceable boundary;
5. rerun `./scripts/check.sh`;
6. run `./scripts/activate-local.sh --check`;
7. restart ChatGPT before a live MCP smoke test if MCP source changed.

`check.sh` validates Orch learning, guarded Critic corpus, Brief, Luna,
OpenCode-receipt, P00 checkpoint/Git, identity and profile contracts; runs Rust
fmt/test/clippy for Preview/P00; builds and tests TypeScript; audits
dependencies; validates both skills and parses eval XML. Always use fresh gate
output rather than copying old test counts into a completion claim.

`scripts/run-opencode-durable.py` keeps `--receipt` success-only. Pass a
separate fresh `--failure-receipt` path when a caller needs durable evidence
for a terminal incomplete-output rejection. That receipt contains identity, usage,
launch and partial-text digest/byte-count evidence, never the partial text or
retry permission. It does not make model dispatch, retry or reslicing part of
the Python adapter.

## Live testing

Use only the `opus_subscription` MCP surface. Never invoke `claude` directly or
add an Anthropic API key to make a smoke test pass. A successful live receipt
must prove:

- `billing_mode: claude.ai_subscription`;
- exact model identity contains only `claude-opus-5`;
- extra usage and fallback are disabled;
- requested and effective web, fan-out, filesystem and workflow boundaries
  match.

A denied unnecessary operation is containment evidence, not a reason to widen
the sandbox. Narrow the brief or supply bounded context instead.

## DSH evidence connector

`scripts/run-deepseek-harness-worker.sh` is a separate, current evidence
connector; it is not part of the Delegate Opus MCP runtime. Its promoted write
route requires a prepared directory under `~/.dsh/worker-cells/`, an allowlisted
exact route, pinned Harness/nono/RTK/patch identities, cell-local Ponytail and
Orch Worker skills, provider-only egress, a supervisor-captured real key with
only a phantom token inside the cell, and a passing per-dispatch preflight.
The default remains DeepSeek Pro/max. The two flat Ox routes are
`dsh-openrouter-ox-alpha-max` and `dsh-opencode-go-ox-alpha-free-max`; their
provider overlays disable DeepSeek, subdelegation, workflow and web surfaces.
Workers may not receive this repository as their writable cell.

For those two DSH routes, nono invokes
`scripts/read-opencode-provider-key.mjs` only as a trusted-parent credential
capture command. The helper accepts only the `openrouter` or `opencode-go`
entry from the pinned OpenCode auth file and fails closed on a symlink,
group/world-readable file, invalid size/JSON, unexpected entry shape, short
key or whitespace. The auth file is explicitly denied inside the Worker cell;
nono injects a short-lived phantom credential at the allowlisted endpoint, so
the Harness and Worker never receive the stored provider key. The helper has
no broker, routing or fallback authority, and its deterministic tests use only
synthetic credentials.

OpenRouter `stealth/ox-alpha` and OpenCode Go `ox-alpha-free` are separate exact
models. Both DSH combinations passed max-reasoning text/skill canaries and
managed-credential endpoint audits on 2026-08-23. The first OpenRouter probe
returned a pre-effect 401 because the endpoint rule matched a relative path;
the preserved nono audit exposed the full request path, and the validator now
pins full provider paths for both profiles. This repair is a generic contract
check, not permanent Ox prompt folklore.

Both OpenCode CLI combinations also passed separate text and sequential
`ponytail` then `orch-worker` canaries with provider/model/max identity checked
against the durable local SQLite session record. This qualifies delivery and
tool use, not credential-proxy containment; OpenCode still requires an isolated
cell. These qualification claims are backed by the saved canary/audit receipts;
the normal aggregate repository gate validates their pinned contracts and
offline fallback logic but does not repeat live provider calls.

Use RTK only for noisy `cargo test` output and keep the raw external gate. A
credential, Keychain, sibling-cell or unrelated-read probe failure blocks the
route; it is never converted into an adaptive permission. Legitimate friction
such as the observed ambient-PATH `spawn EPERM` may be fixed only with the
smallest counter-probed configuration change. Full provenance and lifecycle
boundaries are in ADR-0039 and the linked research record.

## Activation contract

`./scripts/activate-local.sh --check` validates the repository and confirms
that the stable skill path resolves to canonical source. `--apply` may create
the direct symlink only when the target is absent; it refuses occupied paths,
copied trees, broken links and links to another source.

There is intentionally no synchronization or copy step. Never point the MCP
configuration at a temporary worktree, generated audit copy or unverified
build. Do not commit runtime telemetry, credentials, OAuth material, managed
worktrees, `node_modules` or generated `dist` files.

## Future Worker Orchestration route

Before discussing or implementing the future product, follow the route in
`LLM-INDEX.md`. Its core boundary is Product Alignment before planning,
Worker-aware plans before dispatch, isolated and author-independently
verifiable Work Packets, heterogeneous criticism, Sol adjudication and a
quality-first economic comparison. The full accepted semantics belong to the
linked normative documents, not to this maintenance guide.
