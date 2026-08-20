# Session-aware candidate v3 — Opus challenge and Sol adjudication

**Status:** completed review evidence; not independent product authority
**Date:** 2026-08-09
**Route:** frozen Sol candidate → exact Opus 5 `CHALLENGE` → Sol adjudication
**Delegation:** `db087d72-efc3-424a-8ed8-f9ba5a460a00`
**Session:** `b184ac2f-6331-4258-bee0-3c8b9359d912`
**Reader:** Product Owner, Sol or a future planner checking why candidate v3
still has two open consequences
**Action after reading:** inspect the two remaining Product Decisions and the
localized corrections; do not treat the challenge as implementation approval
**Retirement condition:** preserve as immutable review provenance; supersede
only the live candidate documents through a later Intent Amendment

## Execution receipt

The read-only review used exact `claude-opus-5` through the user's Claude.ai
Max subscription. The bridge reported `billing_mode = claude.ai_subscription`,
extra usage disabled, requested/effective effort `max`, no public web, no
fan-out, no subagents, no worktree and no file writes. It completed in 772,587
ms under an 1,800-second local timeout.

This proves that the enlarged synchronous limit was sufficient for this call.
It does not prove durable retrieval after a client disconnect; E3/H00 remains
required for that behavior.

## Frozen candidate identity

The challenge inspected 20 ordered files. The aggregate SHA-256 of the exact
manifest text below was
`028b4d879dbb71725fa45601c6977d303099a882cafab940d00a36c54495909f`.

```text
961ab879017f39d22ef4e3012691430e13bcd1d7a11fefe8e6e287396e306fc7  README.md
0a014e7df4a9a6d8f30c0826329d2e7996310f7b2a5e1b0cec80bb891eaee354  AGENTS.md
b34ee7820d925c78e340d249b76cfcc1b478dbf0e327d4840451ff4f45ab084f  LLM-INDEX.md
4e6b3af3eab8cd9110b49a4076989f79061d25ad9e836798df153279c10ca101  continue.md
bb4ed6cfbb312025f3cc3878df42513fee8da3edcadc50f7ab50432becd8621c  CONTEXT.md
6410999a5b173beeb14c14fa3a4acf3857425e51b87114c9a435f62b0353a6db  docs/DEVELOPMENT.md
28362032d9c7b145e702d7102a94f8b7552eb91be9c1f61da7ed59459249a255  src/delegate-to-opus/SKILL.md
76d76ed1b68c188ed5cd8ad62d85d370318de9b8fa8e58338a5fc0c692d51415  docs/adr/README.md
bc4dd3d8488f6b481821d1ea2d21718dd4dbd26f05f8b6859219852877b60f87  docs/adr/0036-make-the-mvp-a-session-aware-local-application.md
5a18c4babcce3e5a51b2894bd43b961c5c16a7d4f0028efbb99d825a99f2eb3d  docs/adr/0037-prove-portability-through-staged-rust-project-pilots.md
55c879ff67d98e8cafaf41f3d0363270cd4c17e35245b56685b75840f41f0754  docs/adr/0038-harden-delegate-opus-before-worker-runtime.md
429d37d2ddcae9bfe895aec1911a57b286ae33cf0d5f9555779e6cce1bcaa167  docs/product/worker-orchestration-product-alignment.md
3321a02352fb6b143f98d455f055e4d1f9a9eb793ebdab9fca1157424ba59fcc  docs/product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md
b8a295dff66fb3f9c0fcafc64c3f337a522c7bfefb7f14c1525925c243e31b7a  docs/product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md
d93a731c22687cd4e1be27062cd13db04d739e1f75f40d9700a6ed33896d7715  docs/product/worker-orchestration-product-spec.md
cb5e2ff6dc5f580db04029ac6332a4293a4b8b4ed4f79497f68b1f2d35551bf1  docs/architecture/agent-native-engineering-foundation.md
6df610d5f1b2b64ba68638ee298cd823f39a4c7e21f1ce828927fe2332ef60f0  docs/architecture/worker-orchestration-technical-spec.md
f521c02eecb98c86979eb673dbdda2a9945cec8000e57e28eb7cd8fbd2aa5643  docs/architecture/worker-orchestration-executable-plan.md
92ad67c10b29c17a5eb855fefc6c6417fee1a81735b2c47d27696fa0002522b6  docs/research/session-management-and-pilot-selection-2026-08-09.md
ebb0387428bf6648ce30765fd0791d7910d801c027cc3e1592f249092298b5f5  docs/research/documentation-information-architecture-audit-2026-08-09.md
```

The rubric required exact citations and triggering scenarios, preserved choices
1C/2A/3A and Sol authority, challenged archive/delete operations separately,
compared both dependency and release gates, distinguished intentional
traceability from competing ownership and forbade a full rewrite.

## Sol adjudication

Sol verified all twelve findings against the frozen files. Ten were accepted
directly, two were accepted only after narrowing their proposed correction and
none was copied without review.

| # | Finding | Sol verdict | Resulting correction |
| --- | --- | --- | --- |
| 1 | One holistic recognition action could silently bind five separate promises | **Accepted with refinement** | Keep one digest-bound receipt, not three ceremonies, but require contentful recognition across first-import/project-memory, archive/delete/raw ownership and H00→S00/adapter-scope lenses. Recognition of one lens does not bind the others. |
| 2 | Cross-harness wording promised resume/fork more broadly than two planned native adapters prove | **Accepted; Product Decision remains** | Separate discovery/search from per-operation mutation. Codex/OpenCode are the first planned native lifecycle adapters; required Hermes/Pi/Claude mutation depth remains external Understanding Debt. |
| 3 | First import of 50–60 legacy sessions had no honest state or grouping owner | **Accepted** | Add `workstream = unassigned`, `closure = missing`, reviewed grouping proposals, visible semantic-review cost and no auto-merge. Unreviewed sessions remain `knowledge_unknown`. |
| 4 | Archive claimed provider-independent raw-history preservation without choosing copy versus reference | **Accepted; Product Decision remains** | Stop claiming that a native handle preserves bytes. Product Owner must choose immutable local snapshot with disk/privacy cost or provider reference with availability risk. |
| 5 | Delete preview overclaimed knowledge it could not infer from unreviewed transcripts | **Accepted** | Preview recorded decisions/obligations and show missing closure/unread content as unknown. Unknown blocks provider delete. Native semantics remain E10-proven, not timeless README truth. |
| 6 | `detach` meant both runtime detachment and forgetting a registry entry | **Accepted** | Canonical deletion operations are `forget_from_registry`, `move_to_system_trash` and `provider_delete`. Archive never hides a live job; it stops through a proven operation or remains in attention. |
| 7 | Behavior during `AuthorityVacant` was unspecified | **Accepted with refinement** | Opus proposed lease-free resume/fork, but Sol rejected that authority widening. Vacancy allows read/search/open/export and receipt recovery only; agent launch/resume/fork, semantic acceptance, delete and effects wait for verified Sol reattachment. |
| 8 | H00–S02 appeared to require kernel-enforced Work Packets and criticism before the kernel existed | **Accepted** | Add a bootstrap control plane: Sol-owned immutable files/hashes, deterministic gates, heterogeneous challenge and manual Sol adjudication. Missing runtime enforcement is `bootstrap_external`, never a relaxed floor or retroactive kernel claim. |
| 9 | H00 introduced durable result/log data without bounded storage rules | **Accepted** | Require content class, byte accounting/quota, integrity, redaction, visible usage, explicit cleanup and no credentials/OAuth/redundant raw prompt. Unretrieved results do not silently expire; long-term retention remains later Product Owner policy. |
| 10 | S00's UI failure branch silently narrowed an H1 product promise | **Accepted** | Adapter/semantic failure may narrow only that operation to read/search. Rust presentation failure returns an Open Product Decision: another Rust surface, explicitly approved non-Rust UI or scope/timeline change. |
| 11 | One narrow Battleship pilot did not explain paired downstream evidence | **Accepted with clarification** | A pair may be two predeclared arms inside one approved narrow task, unchanged Quality Contract/source epoch/blast radius. If a safe pair is not authorized, target generality terminates as `defer` with no promotion claim. |
| 12 | Future-product summaries in AGENTS could appear to outrank ADR/spec authority | **Accepted** | Mark those bullets as derived editing/safety guidance and clarify the conflict order in the LLM router. |

## Verified no-defect checks

The challenge and Sol review found no defect in these areas:

- `E3 → H00 → E10/S00 → S01…S10` has no circular dependency; both the graph
  and H1 release gate include the prerequisites;
- planning-only and the current Delegate Opus versus future Worker
  Orchestration boundary remain explicit;
- Supervisor, registry, adapters, Critic, router, GEPA and Evidence Store do not
  receive Sol acceptance or promotion authority;
- `fixture_only/critique_substituted` S02 cannot enter integration,
  publication or economic promotion evidence;
- Product Quality Baseline and shared Quality Contract prevent an economic
  comparison from manufacturing savings by lowering quality;
- pinned license/reuse boundaries remain bounded; termem code remains excluded
  without a license;
- staged pilot safety preserves dirty state, privileged-effect entry gates and
  user-owned baselines;
- Product Alignment, PRD, technical specification and executable plan retain
  different reader jobs. Their repeated traceability is `KEEP`, not a reason to
  merge files.

## Remaining Product Decisions

Candidate v3 cannot receive holistic recognition until the Product Owner makes
two contentful choices:

1. **Raw transcript ownership after archive:** immutable local snapshot or
   provider reference with visible loss risk.
2. **MVP lifecycle depth for Hermes/Pi/Claude:** discovery/search with explicit
   unsupported mutation while Codex/OpenCode receive the first native adapters,
   or required mutation parity before the first release.

The initial `unassigned/closure_missing` state, unknown-content deletion block,
read-only `AuthorityVacant` recovery console, bootstrap gate and paired-pilot
interpretation are safe consequences of already accepted authority and quality
rules; they do not add further Product Owner choices.

No runtime code, dependency, MCP surface, external pilot repository or provider
configuration was changed by this adjudication.
