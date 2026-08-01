# Delegation guidance

Use these as initial priors, not permanent claims. The local feedback profile outranks them after enough comparable evidence.

## Likely high-value work

- Nuanced Russian prose, tone adjustment, editorial restructuring, and alternative phrasings.
- Document architecture, hierarchy, narrative flow, synthesis, and turning scattered notes into a coherent draft.
- Candidate-visible challenge or a fresh independent perspective that benefits from model diversity.
- Frontend concepting, UX rationale, design handoff language, content hierarchy, and comparing visual directions.
- Long-context synthesis when the necessary source material is supplied explicitly.

## Risks to control

- A polished answer can hide unsupported factual claims. Require source boundaries and verify facts independently.
- Prose can become verbose or overly literary. State audience, tone, maximum length, and forbidden clichés.
- A document outline can be elegant but generic. Supply the decision the document must enable and mandatory evidence.
- Design advice can sound convincing without accounting for responsiveness, accessibility, content density, or implementation cost. Require those constraints explicitly.
- Frontend suggestions can drift toward familiar visual tropes. Ask for concrete differentiation and rejection criteria, not just adjectives.
- Code or technical recommendations may be plausible but untested. Ask for assumptions and edge cases; let Sol run validation.
- Opus may broaden scope or present too many alternatives. Specify whether Sol needs one recommendation, a ranked shortlist, or divergent exploration.

## Prompt shape

Write the control layer in English and prefer this compact order:

1. **Objective:** one outcome, expressed as a verb.
2. **Audience/use:** who consumes the result and what decision or action it enables.
3. **Source boundary:** supplied facts and what must not be invented.
4. **Deliverable:** exact artifact, structure, language, and approximate size.
5. **Constraints:** technical, tonal, visual, accessibility, and scope limits.
6. **Acceptance criteria:** observable checks Sol will perform.
7. **Uncertainty rule:** label assumptions and ask no follow-up unless the missing fact makes the result unsafe.

Keep quoted source material in its original language. Tell Opus to plan privately in English without revealing chain-of-thought and to return only the requested artifact plus concise assumptions or evidence. Default the artifact to idiomatic Russian unless Sol explicitly requires another language.

For revision turns, write the correction brief in English, quote exact failed criteria and raw failing assertions verbatim, and request a corrected replacement rather than a general improvement.

## Pass briefs

### PRODUCE

Use PRODUCE when a bounded specialist artifact does not yet exist. Add
`opus-produce`. Give Opus the sources and criteria, not a duplicate Sol draft.
Require one decision-ready artifact rather than broad exploration unless
divergent options are themselves the deliverable.

Good fits include an idiomatic Russian rewrite from fixed facts, a document
architecture, a design handoff, and a bounded synthesis. Sol checks every fact,
criterion, and implementation implication before integrating.

### CHALLENGE

Use CHALLENGE when the object already exists and candidate-visible defect
discovery is the value. Add `opus-challenge`. Place the exact candidate in
source context, state what is fixed, and ask for:

1. a bounded number of evidence-backed findings;
2. exact quotations, file locations, or triggering cases;
3. impact and confidence;
4. localized replacement text or diff only where useful.

Do not request an unsolicited full rewrite. “Critique”, “review”, “red-team”,
“find weaknesses”, and an informed “second opinion” all use this pass. Sol
verifies each finding and revises the primary artifact.

### INDEPENDENT

Use INDEPENDENT when anchoring risk or doubt about the frame makes a fresh view
valuable. Freeze Sol's compact position before the call, add
`independent-opinion`, start a fresh session, and withhold the position from
`task`, `context`, and `acceptance_criteria`. Also withhold Sol's preferred
conclusion, suspected defect, and loaded framing.

Give Opus the same source boundary and observable criteria. Ask for a
substantive own position adequate to test the frame; it need not be a polished
duplicate artifact when a bounded alternative is enough.

After validation, Sol may:

- **INTEGRATE** discrete verified additions while keeping one primary answer;
- **FUSE** when the independent result is candidate-level and reconciliation
  materially improves the result.

Never repeat the Opus call merely to change the reducer.

## FUSE

FUSE is Sol's reducer, not a `delegate_to_opus` mode. Add
`sol-opus-fuse` only with an INDEPENDENT pass. Use it for an explicit request
or for material ambiguity plus high impact, conflicting evidence,
consequential trade-offs, or complementary strengths such as Sol's technical
verification and Opus's Russian editorial or design judgment.

After validation, Sol alone writes:

1. **Consensus:** claims or choices supported by both views.
2. **Divergence:** material disagreements and the evidence that resolves them.
3. **Accepted contributions:** what Sol retained from each view and why.
4. **Discarded claims:** unsupported, weaker, or out-of-scope material.
5. **Final:** one coherent decision or artifact, not a stitched pair of
   answers.

Do not FUSE merely because Opus was called. A CHALLENGE checklist is not an
independent candidate. Objective implementation with a decisive gate normally
uses SOL_ONLY or PRODUCE plus verification.

Examples:

- Russian rewrite from fixed facts: PRODUCE.
- Existing implementation needing adversarial edge-case review: CHALLENGE.
- Architecture whose underlying frame may be wrong: INDEPENDENT, then
  INTEGRATE or FUSE based on verified divergence.
- Reversible low-cost UI choice: PRODUCE with Opus as design specialist.
- High-cost architecture or brand direction with real trade-offs: INDEPENDENT
  → Sol-owned FUSE.
- `fanout: "small"`: internal Opus parallelism, unrelated to Sol–Opus FUSE.

## Composition

Compose stages only when each has a non-overlapping information role. Before a
later agent pass, require all of:

- it changes the object, candidate exposure, or evaluation role/criteria;
- it has a clear expected contribution that validation alone cannot provide;
- a pass that evaluates a previous Opus result uses a fresh session;
- quota and latency are justified by task impact.

The one recommended multi-stage escalation is:

`OPUS PRODUCE → SOL INTEGRATE/FREEZE → fresh OPUS CHALLENGE → SOL REVISE`

Use it only for long or high-impact authored artifacts with residual subjective
or reasoning risk. The second pass inspects Sol's integrated object under an
evaluation role; it does not ask the authoring session to applaud itself.

Invalid or wasteful combinations:

- one call tagged as both `opus-challenge` and `independent-opinion`;
- the same session producing and challenging its own output;
- showing Sol's candidate to an INDEPENDENT pass;
- asking Opus to author FUSE;
- two identical independent Opus calls by default;
- splitting one bounded CHALLENGE into several same-object calls;
- using fan-out as a substitute for model diversity.

## Gate-first loop

For code or objectively testable file work, have Sol create a minimal gate outside the source checkout and Opus worktree before delegation. Hash it, run a baseline, and keep it immutable to Opus.

- Missing feature or bug: require RED for the intended reason.
- Review or refactor: preserve a legitimate GREEN baseline and add observable checks.
- Prose or design: freeze a numbered rubric instead of inventing executable tests.
- Failure: resume the same `session_id` with exact criterion IDs, exit code, and failing assertions.
- Retry: allow at most three corrections; triage after two non-improving failures.
- Gate defect: allow one Sol-only, documented, non-weakening repair and re-baseline.
- Exhausted cap: reject, retain the worktree, and record the observed failure.

## Examples

### Russian editorial task

> Objective: Rewrite the supplied section for a product executive. Source boundary: preserve every fact, quotation, and link; invent nothing. Deliverable: 500–700 words in natural business Russian, followed by a short Russian list of semantic edits. Constraints: remove bureaucratic phrasing, unnecessary Anglicisms, and repetition.

### Document structure

> Objective: Design a decision-memo structure that enables a choice among three options. Deliverable: a Russian outline covering context, criteria, evidence, risks, reversibility, and recommendation. For each section, state the question it answers. Do not fill missing facts.

### Frontend/design direction

> Objective: Propose three materially different hero directions and recommend one against the supplied criteria. Deliverable: Russian design handoff covering composition, typography logic, color role, motion principle, responsive behavior, accessibility risks, and implementation cost. Avoid a generic SaaS gradient hero.
