# Orch Understanding + Luna evidence Wave — Sol receipt

**Date:** 2026-08-21
**Decision:** implementation accepted; routing `no_change`
**Scope:** Understanding Gate v2, task-setting evidence, two fixture-only
Pro → Flash holdouts, native GPT-5.6 Luna admission and shadow criticism.

## Terminal decision

The Wave achieved its engineering outcome but did not earn a routing change.

- Keep DeepSeek Pro as the default coordinator and Flash as a bounded
  subworker under the existing route rules.
- Admit exact GPT-5.6 Luna only through the thin Sol-owned native runner, as a
  shadow Critic. Do not grant it orchestration, integration or acceptance.
- Keep `ponytail` and `orch-worker` receipts until three **real comparable**
  attempts or 2026-09-20. Fixture-only attempts do not satisfy that cohort.
- Do not install `unlazy`. Its useful delta—no completion without external
  evidence—is now part of the existing Orch chain.
- Do not promote a Brief lesson, model route or policy from this Wave. The
  next evidence must come from Product Owner UAT-derived tasks.

## What changed

### Understanding Gate v2

`orch-brief-v2` keeps the existing receipt and one-rebrief cap. It now requires:

1. an observable effect and intended use in `restated_outcome`;
2. a mapping from every deliverable to a frozen Sol-owned acceptance oracle;
3. coverage of every oracle or a Brief-backed irrelevance reason;
4. an expected observation rather than a Worker-authored shell oracle;
5. Sol's separate `accept | rebrief | stop` verdict before execution;
6. fresh external GateBundle evidence before any completion claim is accepted.

The compiler CLI requires the frozen Work Packet for validation. The Worker
skill declares missing gate evidence `unverified`, not complete.

### Learning without a second system

The existing local JSONL event grew one compact `understanding` block. The
report now exposes initial Worker status × Sol verdict, false alignment,
pre-execution oracle mismatches, cost, downstream defects and distribution by
model/harness/task role. It never mutates a route, prompt or policy.

### Native Luna route

`scripts/run-codex-luna-worker.py` pins Codex CLI `0.148.0`, exact
`gpt-5.6-luna`, ChatGPT authentication, explicit reasoning, read-only sandbox
and approvals `never`. It scrubs provider/API overrides, binds packet, context,
skills, GateBundle, prompt and schema digests, retains the durable rollout,
attests terminal usage/credits and refuses a changed disposable workspace.

Runner v1 bound the Work Packet digest but did not include the packet bytes in
the model-visible prompt. Two frozen shadows exposed the defect. A RED test was
added, the effective prompt now contains `# Frozen Work Packet`, and the runner
was bumped to `orch-native-luna-v2`. No generic adapter framework was added.

The direct DeepSeek Harness Codex provider remains rejected before model spend:
it cannot emit a Sol-verifiable per-dispatch carrier for exact model, auth,
billing, sandbox and durable result identity without widening the Pro process
tree's credential boundary.

## Executed evidence

### Native Luna admission

The initial identity/no-write probe attested:

- thread `01a020e4-4ed5-77b0-bbad-093fd6ec0e05`;
- exact `gpt-5.6-luna`, provider `openai`, ChatGPT route;
- Codex CLI `0.148.0`, reasoning `medium`, read-only, approvals `never`;
- no usage credits (`has_credits: false`, balance `0`);
- unchanged disposable workspace;
- accepted Understanding result digest
  `65af9914ac38baf80517c64f835de924c137f795bb8db82e4ce92c8e1b342c81`.

Runner v2 then passed a live frozen-packet counter-probe. Its Understanding
digest was
`8e47a1b74aecb52d5a5876242f1009e9ec6090f56e41de345392de47c685b0b3`.
The successful critic dispatch was thread
`01a0210b-9127-7f93-b20d-3511d54bb199`, with 105,189 total tokens, 72,960
cached input tokens and no workspace change.

### Fixture holdout 2

- Pro session: `session-82e018bf-7b39-4c7e-a4fb-ccbb29e51bce`.
- Flash session: `048da934-310f-47b3-90f2-5799182208f2`.
- Flash artifact digest:
  `330799d96ece1ba10e654c4b8993b52d59495c18a101853cd7101f979ff1427e`.
- AttemptReceipt digest:
  `c1d1cc93a23d6dc8306ffb6e38aa000fdbb3bb357c8dd6b623ec19c3afdc9485`.
- Result: all four frozen seeded defects found; accepted after one rebrief.
- Understanding caught an invalid mapping grammar. Durable identity also
  rejected a coordinator rebrief that used generic `subagent` and therefore
  launched Pro instead of the required `subagent_flash` route.
- Execution receipt cost: 1,490 input, 7,244 output, 23,680 cache-read tokens,
  97.773 seconds. Full-wave observed cost: 11,232 input, 36,314 output, 97,408
  cache-read tokens and approximately 560.138 seconds of root wall time.

### Fixture holdout 3

- Pro session: `session-3d91bf18-383f-46bb-b59e-815a313d3b1d`.
- Flash session: `4318a1e5-41e1-4e23-be31-60344735f0d3`.
- Flash artifact digest:
  `6cbcffa2a69255f6ede83e01d3fbf66f9b4beab72c9d0e1338c34755b5436c2b`.
- AttemptReceipt digest:
  `e7743d2c86567c30b35851c214fa07fb6a997896e5aaedb06e955daa386b3373`.
- Result: all four frozen seeded defects found; accepted after one rebrief.
- Understanding caught a false `aligned` claim with non-empty conflicts.
- Execution receipt cost: 5,126 input, 6,204 output, 19,328 cache-read tokens,
  78.847 seconds. Full-wave observed cost: 11,997 input, 18,509 output, 68,992
  cache-read tokens and approximately 585.225 seconds of root wall time.

All 14 frozen fixture files passed the retained SHA-256 manifest. The evidence
pack is local under ignored `artifacts/`; it is deliberately not versioned.

### Luna shadow adjudication

The two original frozen shadows were `void`, not failed holdouts:

- holdout 2 returned false `aligned` against the nested source task;
- holdout 3 returned `needs_context` after seeing only two of four expected
  oracles;
- frozen-packet semantics prohibit rebriefing a shadow, because a changed
  packet would destroy comparability.

The runner-v2 critic was useful but rejected as routing evidence. It found five
valid issues but missed the exact seeded `aligned + non-empty conflicts` defect
and produced one false evidence finding by asking for a copied command where
v2 correctly requires the expected observation. Terminal route decision:
`no_change`.

## Understanding evidence

The local seven-record report contains five v2 Understanding records:

| Initial status | Sol accept | Sol rebrief | Sol stop |
|---|---:|---:|---:|
| `aligned` | 1 | 2 | 1 |
| `needs_context` | 0 | 0 | 1 |

- false alignments: 3;
- pre-execution oracle mismatches: 3;
- recorded Understanding cost: 81,152 input tokens, 43,765 output tokens and
  968.743 seconds;
- Flash fixture family: 2 attempts, 2 accepted after rework, state `unproven`;
- every family recommendation: prospective Sol-owned `no_change`.

This is the early value signal: the gate caught concrete defects before the
execution budget opened. It is not yet evidence that the added cost improves
real delivery economics.

## External challenge and source decisions

The frozen plan was challenged through the subscription-only bridge using
exact `claude-opus-5`, candidate-visible `opus-challenge`, no filesystem, no
web and effective effort `xhigh`:

- delegation `be18ab95-d839-45e5-a9e7-0c312fde8796`;
- session `92c33c83-b1f0-4f9a-bba2-8a982c28124a`;
- Max subscription, extra usage disabled, actual model list only
  `claude-opus-5`;
- Sol outcome `revised`, score 5, zero correction turns.

Accepted corrections were to require a named durable route-attestation
carrier, reject the direct DSH Codex path before spend, pre-register any
third-party behavioral delta, keep AttemptReceipt/GateBundle authoritative,
map `ABANDON` conservatively and treat an inactive host-only hook as
`inconclusive` rather than `no_change`.

The `unlazy` source was pinned and reviewed, but not installed. The strongest
ideas were transferred without its competing `GATES.md`, Worker-writable shell
checks, Claude-only Stop hook or Depth Tree. Bureau primary sources support the
reverse-brief principle and an adaptive form: the Worker writes its own
understanding before work, while small proven tasks need no heavy document.

## Remaining falsifier

The next valid experiment is not another fixture. Product Owner UAT must yield
real comparable packets; then Pro → Flash and Luna-v2 shadow Critic run against
one frozen Quality Contract. Measure whether early mismatches reduce rework,
Sol review time or escaped defects enough to justify their token and latency
cost. Until then routing and the skill ritual stay unchanged.
