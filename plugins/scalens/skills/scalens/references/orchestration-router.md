# Root–Opus orchestration router

Route on collaboration, validation, and Claude execution separately. Do not
turn their combinations into new named modes.

This reference chooses the *information role* of a pass. It does not choose the
Worker identity: work class, exact model, effort, cheap-route admission and
fallback belong to [route-policy.md](route-policy.md) and to
`scalens route select`. Nothing here dispatches a route.

## 1. Collaboration route

### Choose the information source

| Observable task signal | Smallest sufficient route |
|---|---|
| Deterministic, mechanical, straightforward for Root, or no material Opus advantage | **SOL_ONLY** |
| No candidate exists; one bounded specialist artifact is missing | **PRODUCE** |
| A candidate is intentionally visible; the goal is defects, omissions, edge cases, or stress-testing that object | **CHALLENGE** |
| The frame or approach is in doubt; anchoring risk makes an unexposed fresh view valuable | **INDEPENDENT** |

Use exactly one pass tag per new Opus delegation:

- PRODUCE → `opus-produce`
- CHALLENGE → `opus-challenge`
- INDEPENDENT → `independent-opinion`

CHALLENGE and INDEPENDENT cannot share a pass: candidate exposure cannot be
both visible and withheld. “Critique”, “review”, “red-team”, “find weaknesses”,
and an informed “second opinion” are CHALLENGE phrasing, not separate modes.

For an ambiguous “second opinion”, choose CHALLENGE when the user wants an
existing object inspected under an accepted frame. Choose INDEPENDENT when the
frame, approach, or conclusion itself needs de-anchoring. Ask the user only
when the unresolved choice has irreversible consequences.

### Choose Root's reducer

- **INTEGRATE**: the default. Root verifies and incorporates a PRODUCE artifact,
  adjudicates CHALLENGE findings, or applies discrete INDEPENDENT deltas.
- **FUSE**: Root validates at least two substantive independent inputs and
  authors a new coherent result. Use it for frame-level divergence,
  consequential trade-offs, complementary strengths, high-impact ambiguity, or
  an explicit FUSE request. Add `sol-opus-fuse` only with
  `independent-opinion`.

An INDEPENDENT result can be integrated or promoted to FUSE after Root sees the
divergence. Do not repeat the Opus call merely to change the reducer. A
challenge checklist is not a second candidate and cannot support FUSE.

An explicit user request to use Opus or FUSE overrides the value heuristic, but
never billing, quota, model, sandbox, or source-boundary guards. If the user
only names this skill, choose and briefly announce the smallest sufficient
recipe automatically.

## 2. High-value recipes

| Recipe | Use | Non-overlapping value |
|---|---|---|
| `OPUS PRODUCE → ROOT VERIFY/INTEGRATE` | Default specialist authorship | Opus creates; Root validates and owns the final artifact. |
| `ROOT CANDIDATE → OPUS CHALLENGE → ROOT REVISE` | Existing artifact needs defect discovery | The candidate is the object; Opus contributes evidence-backed findings rather than a duplicate answer. |
| `ROOT CANDIDATE \|\| OPUS INDEPENDENT → ROOT INTEGRATE` | Anchoring risk exists, but one primary answer should remain | Opus tests the frame; Root accepts only verified deltas. |
| `ROOT CANDIDATE \|\| OPUS INDEPENDENT → ROOT FUSE` | Reconciliation itself creates value | Two candidate-level views remain independent until Root resolves consensus and divergence. |
| `OPUS PRODUCE → ROOT INTEGRATE/FREEZE → fresh OPUS CHALLENGE → ROOT REVISE` | Long, high-impact authored artifact has residual subjective or reasoning risk | The second pass evaluates a changed, integrated object in a fresh session and has a different information role. |

The `||` symbol means epistemic independence, not necessarily simultaneous
execution.

Before adding a stage, apply the marginal-information test: it must change at
least one of the object, candidate exposure, or evaluation role/criteria, and
its expected value must justify quota and latency.

Reject or discourage:

- the same session authoring and challenging its own output;
- CHALLENGE and INDEPENDENT in one pass;
- showing Root's candidate during an independent pass;
- repeating a same-prompt pass to manufacture confidence;
- splitting one bounded challenge across calls when the criteria fit together;
- using a critique checklist as a FUSE candidate;
- asking Opus to author FUSE;
- treating Claude Code fan-out as Root–Opus diversity.

## 3. Validation route

Select validation separately from the actor route:

- **Deterministic gate:** code, file changes, schemas, calculations, builds, lint, type checks, tests, hashes, or other machine-checkable behavior.
- **Frozen rubric:** Russian prose, document structure, design, or another artifact without a meaningful executable test.
- **Source verification:** research, citations, factual synthesis, and current claims.

Run deterministic validators outside Opus and return exact failures to the same Opus session. Never accept “tests should pass” or an agent's self-review as a substitute for executing the check. Keep Root at the two constraints: planning/criteria at the beginning and acceptance/integration at the end.

## 4. Claude execution route

Only after choosing actors and validation, select `claude_workflow`, filesystem access, effort, web, and fan-out from the Claude Code playbook. `fanout: "small"` is internal Opus parallelism; it is not Root–Opus FUSE.

## Task-class defaults

| Task class | Actor route | Validation | Claude execution |
|---|---|---|---|
| Typo, formatting, extraction, deterministic transformation | Root/code only | Direct deterministic check | No Opus call |
| Russian rewrite, document outline, design handoff with no candidate | PRODUCE | Frozen rubric plus Root review | `none`, filesystem `none`, effort `auto` |
| Review an existing repository or proposal for defects | CHALLENGE | Verify every finding against code or sources | `code-review` or `security-review`, read-only |
| Implementation or refactor | SOL_ONLY or PRODUCE only when Opus adds material value | Root-owned RED/GREEN or behavior-preserving gate | Isolated worktree; `simplify`, `verify`, or bounded plain task |
| Existing Root result with frame-level uncertainty | INDEPENDENT, then INTEGRATE or FUSE | Gate, rubric, or sources as appropriate | Fresh session, `independent-opinion` |
| High-cost ambiguous architecture, strategy, or brand/design direction | INDEPENDENT → FUSE | Sources plus frozen criteria or rubric | Fresh session, `independent-opinion` and `sol-opus-fuse` |
| Broad current-source research | PRODUCE; use INDEPENDENT/FUSE only when reconciling views is itself valuable | Verify citations and claims | `deep-research`, public-web, bounded small fan-out |

## Confidence escalation

Start with the least complex route capable of meeting the acceptance criteria.
Add CHALLENGE, INDEPENDENT, another justified stage, or FUSE only when impact,
ambiguity, residual risk, failed criteria, or evidence justifies the extra
quota and latency. Do not create a race of duplicate agents for routine work.

For a new recurring workflow, run the complete route end to end under Root supervision before treating it as established. Promote routing guidance only after the existing three-comparable-observation feedback rule is met.

## Handoff contract

Pass compact artifacts between steps rather than conversation dumps:

1. objective and source boundary;
2. evidence or input artifact;
3. requested output and acceptance criteria;
4. assumptions and unresolved uncertainty;
5. exact validator failures on correction turns.

This keeps context separable, makes failures attributable, and lets deterministic code and agents evolve without collapsing into one opaque prompt.
