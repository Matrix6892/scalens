# Verification — collaboration-mode revision

Verified on 2026-07-28 against the frozen rubric.

## Live subscription-only evidence

- `opus_status`: Claude Code `2.1.220`, `claude.ai`, subscription type `max`,
  billing mode `claude.ai_subscription`, exact required model
  `claude-opus-5`.
- Extra usage: explicitly disabled. Historical credit counters were treated as
  informational only, never as a billing route.
- Independent delegation:
  `80bcff9f-d7e0-480d-a670-e8a058b2152d`.
- Runtime model identities: only `claude-opus-5`.
- Effective effort: `xhigh`; workflow/filesystem/fan-out/web:
  `none/none/none/0`.
- Permission denials on the accepted pass: `0`.
- A prior read-only attempt made one out-of-policy operation and was rejected
  by the bridge rather than weakening the sandbox.
- Sol feedback ID: `11aecbd9-a154-4d84-8ffc-cd4e12e9011e`; outcome `revised`,
  score `4/5`, zero correction turns.

## Frozen-input integrity

| Artifact | SHA-256 |
|---|---|
| Frozen rubric | `2ae88d6c31b945abe71aa07a3692ad2d11191dc6671ba00612b107bfb859c3d4` |
| Frozen Sol position | `f4c044c0bafd2b57e011de3524d36c40a83f76b350e0c997c6e8ad1ebf5edd29` |
| Independent Opus decision record | `f32a6638877d62deea5c3a879d5bfdbd5883736bc04ce4f87ec657da7b7a96e4` |
| Sol-owned FUSE | `047adcdada64e5188f217dd3d2376a7c832a4a5a108af6a3f1e99bc524f73b80` |
| Existing full gate script | `1c85c4ee2ad035e3d1e81c0a79738eb29aa1377a5c1647c4921f30fc9a6b74d1` |

## Frozen rubric result

| # | Result | Direct evidence |
|---|---|---|
| 1 | PASS | `SKILL.md` and `orchestration-router.md` define only PRODUCE, CHALLENGE, and INDEPENDENT as Opus passes; critique/review/red-team/weakness search are explicit CHALLENGE synonyms. |
| 2 | PASS | CHALLENGE intentionally sees the candidate; INDEPENDENT uses a fresh session and withholds candidate, conclusion, framing, and suspected defect. |
| 3 | PASS | FUSE is a Sol reducer; docs reject MCP workflow, slash command, fan-out alias, automatic append, and Opus-authored synthesis interpretations. |
| 4 | PASS | Router defines five recipes, including the justified `PRODUCE → Sol integration/freeze → fresh CHALLENGE` escalation and its distinct information role. |
| 5 | PASS | Router and guidance reject mixed visibility, same-session self-review, duplicate samples, checklist-as-FUSE, split challenges, and fan-out substitution. |
| 6 | PASS | Router uses missing artifact, candidate existence, defect goal, frame doubt, anchoring risk, impact, ambiguity, complementarity, and available validation. |
| 7 | PASS | The skill says that naming `$delegate-to-opus` is sufficient; Sol chooses and briefly announces the smallest recipe. |
| 8 | PASS | `delegation-guidance.md` maps high-value, conditional, and excluded Opus work and lists prompt controls for known weaknesses. |
| 9 | PASS | SOL_ONLY, deterministic validation, final acceptance, integration, and safety authority remain with code or Sol. |
| 10 | PASS | Collaboration, reducer, validation, workflow, filesystem, web, fan-out, and effort are documented as separate axes. |
| 11 | PASS | Subscription, exact-model, quota, sandbox, worktree, source-boundary, and Sol-authority guards remain intact; tests cover them. |
| 12 | PASS | No MCP enum or candidate field was added. Legacy no-pass-tag calls remain valid; only contradictory stable tags fail closed. |
| 13 | PASS | `SKILL.md` contains the compact contract; routing recipes, prompt forms, and Claude execution details remain in directly linked references. |
| 14 | PASS | Stable tags distinguish `opus-produce`, `opus-challenge`, `independent-opinion`, and `sol-opus-fuse`. Generic collaboration/execution tags are excluded from domain-specific adaptive prompt notes when domain tags exist. |
| 15 | PASS | `evals.xml` has 42 unique evals, including default PRODUCE, ambiguous second opinion, explicit CHALLENGE, blind INDEPENDENT, FUSE, invalid visibility, justified composition, redundant sampling, and SOL_ONLY. |
| 16 | PASS | Full gate, TypeScript build/tests, npm audit, skill validation, XML validation, and MCP list-tools/schema/conflict smoke all pass. |

## Commands and results

```text
run-gate.sh <skill-root>
  27 tests passed
  Skill is valid
  evals.xml is well formed
  GREEN

npm audit --json
  total vulnerabilities: 0

xmllint count(/evals/eval)
  42

duplicate eval IDs
  none
```

The MCP schema smoke lists exactly:

- `delegate_to_opus`
- `finalize_opus_worktree`
- `get_opus_profile`
- `opus_status`
- `record_opus_feedback`

It also calls `delegate_to_opus` with contradictory
`opus-challenge + independent-opinion` tags and observes
`collaboration_tag_conflict` before any Claude preflight or model call.
