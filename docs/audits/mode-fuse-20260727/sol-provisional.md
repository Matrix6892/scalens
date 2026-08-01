# Sol provisional position — collaboration modes

Frozen before the independent Opus pass on 2026-07-27.

## Problem statement

The current labels mix three different things:

1. who performs a bounded piece of work;
2. what epistemic relationship the Opus pass has to an existing Sol artifact;
3. how Sol reduces one or more results.

That makes “critique”, “second opinion”, “independent check”, and “FUSE” sound more interchangeable than they are. It also encourages users or calling agents to choose jargon instead of letting the skill route from task signals.

## Proposed model

### Routing outcome

`SOL_ONLY` is not an Opus mode. It is the zero-call outcome when deterministic code or Sol already covers the task and model diversity has no material expected value.

### Opus pass types

Each Opus call has exactly one pass type:

- `PRODUCE`: create one bounded artifact where Opus has a specialist advantage. It may see the source material and constraints but has no Sol candidate to inspect.
- `CHALLENGE`: inspect an existing candidate and actively look for defects, unsupported claims, omissions, edge cases, or costly assumptions. The candidate is intentionally visible. “Critique”, “red team”, “find weaknesses”, and an informed “second opinion” are synonyms for this pass, not separate modes.
- `INDEPENDENT`: solve or assess the same bounded problem in a fresh session without seeing Sol’s candidate, conclusions, suspected defect, or preferred answer. This buys de-anchoring and model diversity, not merely criticism.

Pass types are instructions for a call, not new MCP enum values. Encode them through the brief, isolation protocol, and stable task tags.

### Sol reducers

- `INTEGRATE` is the default reducer: Sol verifies one primary result or specific findings and incorporates only accepted deltas.
- `FUSE` is an exceptional Sol-owned reducer for two or more substantive, epistemically independent results. Sol records consensus, divergence, accepted contributions, discarded claims, and authors a new coherent result. FUSE is not an Opus pass, slash command, automatic append, or synonym for fan-out.

The skill need not advertise `INTEGRATE` as a user-facing mode; naming it here makes the execution model complete.

## Product recipes

Expose recipes to the calling agent, while letting users simply invoke the skill:

1. `OPUS PRODUCE → SOL VERIFY/INTEGRATE`
   - Default when Opus is the best specialist author.
   - Examples: Russian rewrite, document architecture, design handoff.

2. `SOL CANDIDATE → OPUS CHALLENGE → SOL REVISE`
   - Use when a primary artifact exists and targeted defect discovery is more valuable than another full answer.
   - Examples: architecture review, edge-case search, critique of a proposal.

3. `SOL CANDIDATE || OPUS INDEPENDENT → SOL ADJUDICATE`
   - Use when anchoring is a meaningful risk but a full fused artifact is unnecessary.
   - Opus returns a bounded independent answer or decision-relevant deltas; Sol reports whether its position changed.

4. `SOL CANDIDATE || OPUS INDEPENDENT → SOL FUSE`
   - Use when reconciliation itself creates value: high-impact ambiguity, complementary strengths, consequential trade-offs, or explicit FUSE.
   - Freeze Sol’s position and rubric first; keep it hidden from the fresh Opus session.

5. Optional escalation: `PRODUCE → SOL VERIFY → fresh CHALLENGE → SOL REVISE`
   - Use only for high-value authored artifacts where an adversarial second pass has expected value beyond the acceptance gate.
   - Never let the same Opus session author and independently challenge its own work.

“Parallel” means epistemically independent passes; calls may execute sequentially. Claude Code `fanout: small` remains unrelated internal Opus parallelism.

## Composition rules

- Allow multiple stages when each has a distinct information role.
- A single Opus call cannot be both `CHALLENGE` and `INDEPENDENT`: candidate exposure makes them mutually exclusive.
- `FUSE` requires at least two substantive independent candidate-level results. A checklist critique alone is not a second candidate and does not justify FUSE.
- `CHALLENGE` after `PRODUCE` requires a fresh session and a verified intermediate artifact.
- Avoid `PRODUCE + INDEPENDENT` unless two genuinely different candidate artifacts are needed; otherwise it is duplicated quota.
- Deterministic validation, frozen rubrics, source verification, Claude workflows, filesystem access, web, fan-out, and effort remain orthogonal axes.
- Safety, subscription, exact-model, quota, sandbox, and Sol-authority guards never change with a recipe.

## Automatic routing signals

1. First ask whether Opus has a concrete marginal advantage. If no, choose `SOL_ONLY`.
2. If one bounded specialist artifact is missing, choose `PRODUCE`.
3. If a candidate exists and the goal is defects, omissions, or stress-testing, choose `CHALLENGE`.
4. If the goal is a genuinely unanchored alternative or anchoring risk is material, choose `INDEPENDENT`.
5. Add `FUSE` only when the two independent views are substantive and their reconciliation materially improves the final result.
6. Add a post-production `CHALLENGE` only for high-impact artifacts with residual subjective or reasoning risk after ordinary verification.

User phrases are signals, not exact mode names:

- “покритикуй”, “найди слабые места”, “red team” → `CHALLENGE`;
- “второе мнение” → default to `CHALLENGE` if examining an existing artifact, but use `INDEPENDENT` when anchoring would undermine value;
- “пусть оба решат независимо” → `INDEPENDENT`;
- “сравни и объедини”, “FUSE” → independent candidate passes plus Sol-owned `FUSE`;
- only naming `$delegate-to-opus` → infer the smallest sufficient recipe automatically and briefly state it.

## Value map for Opus

- Strong expected value: idiomatic Russian prose, editorial restructuring, document architecture, narrative synthesis, design direction/handoff, alternative framing, long-context sense-making from supplied material.
- Distinct diversity value: blind alternative, adversarial reading, missing assumptions, edge cases, and human-facing quality critique.
- Conditional value: technical architecture, code/security review, and research only with source/code access and Sol-run verification.
- Low expected value: deterministic transformations, exact calculations, simple repository edits, mechanical extraction, tests/lint/type checks, or tasks Sol can complete and validate directly.

## Implementation direction

- Rename the visible taxonomy around `PRODUCE`, `CHALLENGE`, and `INDEPENDENT`; document `FUSE` as a Sol reducer and `SOL_ONLY` as a routing outcome.
- Put the compact chooser in `SKILL.md`; keep detailed recipes and signal tables in `orchestration-router.md` and `delegation-guidance.md`.
- Preserve the current MCP API unless a pass-type enum produces a proven enforcement benefit. Stable tags should be enough for learning and telemetry:
  - `opus-produce`
  - `opus-challenge`
  - `independent-opinion`
  - `sol-opus-fuse`
- Add evals for ambiguous “second opinion”, blind isolation, invalid `CHALLENGE + INDEPENDENT`, justified multi-stage composition, no-value `SOL_ONLY`, and FUSE ownership.

