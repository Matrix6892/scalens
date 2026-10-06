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
- Code or technical recommendations may be plausible but untested. Ask for assumptions and edge cases; let Root run validation.
- Opus may broaden scope or present too many alternatives. Specify whether Root needs one recommendation, a ranked shortlist, or divergent exploration.

## Prompt shape

Write the control layer in English. Root supplies the problem and solution
requirements first; every Worker answers all five questions as a short decision
summary. This is the common frame for implementation, research and review:

1. **Problem and premises:** what is wrong or costly, the supplied facts, who
   uses the result, and the observable effect sought. Separate facts from
   assumptions; give exact source boundaries.
2. **Solution requirements:** what an admissible solution must preserve or
   achieve. Include interfaces, allowed files/tools/effects, non-goals, budget,
   failure behavior and Root's acceptance checks. These constrain the search;
   the Worker cannot relax them to favor a candidate.
3. **Candidates:** feasible approaches inside those requirements, starting with
   reuse or no change when suitable. Give each a stable ID and concise
   feasibility statement. Do not invent alternatives to meet a count.
4. **Choice and rationale:** choose the strongest admissible candidate and
   explain the relevant tradeoff. A sole candidate is valid when the rationale
   explains why alternatives are excluded or add no value. Independent reviewers
   receive the problem and requirements without Root's preferred candidate.
5. **Expected observable result:** describe what the actual consumer will see
   after the change and how Root can distinguish it from a plausible wrong
   result. An expected benefit is a hypothesis until measured.

For example: an interrupted job displays as running; status must reflect saved
state without relaxing retry admission; candidates are fixing the shared
formatter or every caller; choose the formatter because all callers use it;
the interrupted line no longer claims live work and unknown outcomes still
refuse redispatch.

New compiled Briefs bind a versioned `decision_frame_contract`. Their
UnderstandingReceipt includes the compiler's exact `decision_frame` extension;
use the prepared-aware skeleton and validator rather than inventing keys.
Historical unmarked preparations retain their exact old field set and hashes.
The frame supplements existing deliverable/oracle/boundary mappings; it never
replaces those checks or authorizes execution.

Use `scalens brief skeleton --prepared FILE` and
`scalens brief validate-understanding --prepared FILE --receipt FILE` for a
saved preparation. The packet-only commands retain their historical format.
For a freeform frame, `brief decision-frame-skeleton` prints the shape and
`brief validate-decision-frame --frame FILE` checks it. New preparation refuses
`--accepted-understanding-receipt-digest`: prepare first, then seal the actual
Root-reviewed receipt with `learning accept-understanding`.

For freeform/native Workers and proven mechanical skips, return the five-point
frame in the existing turn and let Root validate it before accepting delivery.
Do not add an extra model turn just for formatting. In a single edit-capable
turn, the final frame does not prove that it preceded the first write; pre-code
ordering is a Worker instruction, not a claimed runtime guarantee. Missing
facts require `needs_context` or a named Context Request, rather than a guessed
choice. Root still owns semantic review and the final gate.

Keep quoted sources in their original language. Ask for concise decisions and
evidence, not private chain-of-thought. Default the artifact to idiomatic
Russian unless Root explicitly requires another language.

For revision turns, write the correction brief in English, quote exact failed criteria and raw failing assertions verbatim, and request a corrected replacement rather than a general improvement.

## Bound phase calls

A call that omits both `phase` and `prepared_delegation` stays a legacy freeform
call and keeps the prompt shape above. A call that supplies them is bound and
deterministic:

- `phase` is `understanding`, `execution` or `correction`. Execution and
  correction require a `PreparedDelegation` that already carries Root's accepted
  understanding receipt digest; understanding must not carry one.
- `prepared_delegation` is the exact object the learning cycle produced. Its
  `resolved_packet.execution_binding` supplies `source_epoch`, the complete
  ordered `skills` set as `{relative_path, sha256}` and `writable_paths`.
- `task` is exactly the `packet_id` or the exact compiled Brief markdown.
  Nothing else is accepted, because the phase already names the action and the
  compiled Brief is the authoritative task.
- `context` carries bounded correction diagnostics and quoted failures. It is
  evidence and can never replace the frozen task or the accepted oracles.
- `acceptance_criteria` is omitted to inherit the packet oracles, or repeated
  verbatim.
- `filesystem_access` is `isolated-worktree`, `model` is the prepared route
  model, and `effort` is omitted or exactly the prepared reasoning. Max still
  requires an explicit `max`.

The bridge refuses a foreign provider or harness, a skill set that does not
reproduce the compiled skill digest, a changed prepared envelope on resume, an
understanding turn that wrote to the worktree, and any produced change outside
the declared writable paths or touching a bound skill.

## Understanding Gate

Reuse the existing Scalens [UnderstandingReceipt and oracle coverage rules](../../../../../src/deepseek-worker-skills/orch-worker/SKILL.md#before-execution),
including the exact extension required by a new frozen decision-frame marker.
The [executed Understanding Wave](../../../../../docs/research/orch-next-wave-understanding-luna-unlazy-2026-08-20.md#packet-0--refine-the-existing-understanding-gate)
defines the separate-attempt, one-rebrief protocol. Root applies this protocol
either through ordinary freeform bridge turns and project artifacts, or through
the bound phase inputs above when a prepared delegation exists.

1. Freeze the exact Brief version/digest, source epoch, allowed surfaces,
   supplied boundary contracts and Root-owned oracles with gate hashes (or a
   numbered rubric). Give each Worker only its dependency slice. Understanding
   must establish the intended effect and use in the Worker's own words, map
   every deliverable and supplied boundary to its frozen oracle with expected
   evidence, and cover every oracle or justify its irrelevance from the Brief.
2. Dispatch an **understanding-only turn** with `claude_workflow: "none"` and
   `fanout: "none"`. Request only the existing `UnderstandingReceipt`, then end
   the turn. No implementation, generated files or final deliverable edits are
   authorized. Keep the chosen pass tag and its candidate-exposure boundary;
   an INDEPENDENT pass remains blind to Root's candidate during understanding.
3. Choose the filesystem boundary for the complete task before this turn. A
   prepared call always uses `isolated-worktree`, and the bridge rejects
   `read-only` for one; understanding is then a no-edit phase whose source
   fingerprint must remain unchanged. That is a checked phase restriction, not a
   runtime read-only permission inside the writable worktree. Only a freeform
   call may use `read-only` or `none`, and only when the whole task needs no
   writes; a resumed session cannot change its filesystem boundary.
4. Root checks the receipt against the frozen inputs and returns exactly
   `accept | rebrief | stop`. Generic assent, copied requirements, omitted
   oracle coverage or guessed boundaries cannot pass. Allow one corrected
   Brief/receipt; a second mismatch stops that branch. Root can split or repair
   the packet while continuing the overall user task. Needed product decisions
   remain with the authorized owner, never the Worker.
5. After `accept`, seal the decision with
   `scalens learning accept-understanding --prepared FILE --receipt FILE
   [--prior-conflicts N]`. It validates the returned understanding, preserves
   the same envelope and prints the sealed `PreparedDelegation` on stdout. It
   never selects lessons and never reads or writes learning state. Replacing an
   accepted receipt is refused; replaying the same acceptance is idempotent.
6. Issue a **separate execution turn** to the same session and worktree with
   that sealed object, binding the accepted receipt digest, Brief digest, source
   epoch, allowed surfaces and unchanged gate/rubric. Acceptance of
   comprehension grants only this bounded execution; it is not acceptance of
   code. A change to those inputs invalidates the affected acceptance and
   requires a new understanding decision. Runtime recovery or provider failure
   does not silently authorize execution.

For an in-flight task, use the next checkpoint before further dependent work;
inspect any existing edits as unaccepted work. Never relabel a completed
implementation as an understanding-only turn. Final Root verification remains
mandatory after this gate.

## Learn from misunderstandings

Keep the exact Brief, receipt, Root verdict, triggering example, repair and
verification evidence in the project's review artifacts. Attribute each mismatch
before calling it an Opus error: the source may be an ambiguous Brief, missing
context, inconsistent contract, defective oracle, or an unsupported Worker claim.
A rejected reviewer finding is evidence too; record why Root rejected it.

Use the existing `record_opus_feedback` once per reviewed `delegation_id`, with
its actual outcome and substantive `revision_count`. Preserve domain/pass tags;
state the phase (`understanding` or `execution`), observed mismatch, attribution
and evidence handle in compact `notes`, `weaknesses` and `prompt_lessons`.
Comprehension acceptance is evidence about that receipt, not code quality;
exclude understanding-only outcomes from comparable execution-quality evidence.
An expected transition from accepted understanding to execution is not a
correction turn. Do not copy raw transcripts or project secrets into the profile.

Keep project-specific economics, API details and counterexamples in the project.
Promote only an evidence-backed transferable Brief rule to this skill, with the
existing three-comparable-observation threshold for routing/effort changes.
One observation stays tentative; an explicit user-authorized process rule can
apply now without being reported as a learned model-performance result. Reuse
Scalens' existing learning route when it owns the packet; add no parallel learning
store, score or automatic policy promoter.

## Opus plans for a response-only Sol implementer

For this direction, consult the [dated refusal-receipt wave](../../../../../docs/experiments/opus-sol-failure-receipts-20260930.md)
when choosing source coverage or a correction budget. It is one bounded trial,
not model qualification or a measured cost ranking. Root turns the planner's
read list into a supplied-source inventory: preserve complete relevant producer
fixtures/helpers and the consumer's decision logic. A readable digest proves
bytes, not completeness. In this trial an omitted consumer section caused a
useful `needs_context` stop; supplying it enabled the accepted second attempt.
Keep the refusal and its cost under Root/source attribution. Root checks the
planner's contract and its own test inputs before judging the implementer.

## Implementation review reminders

Apply these when the assigned component contains the corresponding boundary;
this is prompt guidance from an attributed implementation wave, not a routing
or effort-policy change.

For a recurring mechanism, use [recurrence review](recurrence-review.md) before
dispatch. Put the relevant distinguishing case and executable public regression
in the existing packet; accepted understanding is not evidence of implemented
behavior. Root also checks its own oracle and publication consumer.

- **Limits and progress:** distinguish finite test exploration budgets from
  product policy. A runtime retry/history cap needs a specified continuation
  path for already-required work. Exercise successful progress beyond model
  budgets and idempotent historical outcomes, including verified absence.
- **Identity and composition:** include the issuer alongside epoch/generation;
  equal counters across origins and delayed results after replacement test
  ownership. Pair rejection with valid local completion. Test compositions of
  individually valid helpers: editing orientation, binding a new preview and
  composing an action must preserve the same immutable target context.
  Availability display and actual command construction must agree, including
  explicit overrides and reset-to-valid paths.
- **Exact data:** immutable copying must preserve every admitted own JSON field,
  including nested unusual keys such as `__proto__`, and allow exact duplicates
  afterward. Distinguish normalized JSON diagnostics from verbatim source text;
  diagnostic signedness and units must match the field being parsed.
- **Mutation evidence:** require a GREEN control, a compiled/running mutant and
  the named intended behavioral assertion. Environment/compilation failures
  are separate. A changed rejection reason proves diagnostic sensitivity only
  when another guard still blocks the action. Inspect individual logs even if
  an aggregate runner exits successfully; preserve meaningful regressions in
  the integrated project, not only temporary artifacts.
- **Source and scope:** separate pinned executable behavior, documentary
  formulas, consumed-field validation and complete protocol validation.
  Resolve contradictory source tables using independent valid examples before
  adding rejection rules. A bounded parser need not grow into a full transport
  or enum decoder during review; record the unimplemented caller obligation.
- **Execution boundary:** specify compiler and scratch/build/temp paths for all
  subprocesses, including rustdoc. Installed cache availability authorizes use,
  not cache write-permission probes. Attribute a denied command to its actual
  attempted action, separately from a later shell-wrapper failure. Root should
  use the project's prepared environment and regenerate derived documents
  before the shared gate; fixture or environment failures are not product RED.

Keep triggering examples and accepted/rejected findings in the project's review
artifacts. Record phase-specific observed outcomes through the existing feedback
mechanism; a correlated multi-lane wave does not establish independent evidence
for changing model routing.

## Pass briefs

### PRODUCE

Use PRODUCE when a bounded specialist artifact does not yet exist. Add
`opus-produce`. Give Opus the sources and criteria, not a duplicate Root draft.
Require one decision-ready artifact rather than broad exploration unless
divergent options are themselves the deliverable.

Good fits include an idiomatic Russian rewrite from fixed facts, a document
architecture, a design handoff, and a bounded synthesis. Root checks every fact,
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
“find weaknesses”, and an informed “second opinion” all use this pass. Root
verifies each finding and revises the primary artifact.

### INDEPENDENT

Use INDEPENDENT when anchoring risk or doubt about the frame makes a fresh view
valuable. Freeze Root's compact position before the call, add
`independent-opinion`, start a fresh session, and withhold the position from
`task`, `context`, and `acceptance_criteria`. Also withhold Root's preferred
conclusion, suspected defect, and loaded framing.

Give Opus the same source boundary and observable criteria. Ask for a
substantive own position adequate to test the frame; it need not be a polished
duplicate artifact when a bounded alternative is enough.

After validation, Root may:

- **INTEGRATE** discrete verified additions while keeping one primary answer;
- **FUSE** when the independent result is candidate-level and reconciliation
  materially improves the result.

Never repeat the Opus call merely to change the reducer.

## FUSE

FUSE is Root's reducer, not a `run_claude_task` mode. Add
`sol-opus-fuse` only with an INDEPENDENT pass. Use it for an explicit request
or for material ambiguity plus high impact, conflicting evidence,
consequential trade-offs, or complementary strengths such as Root's technical
verification and Opus's Russian editorial or design judgment.

After validation, Root alone writes:

1. **Consensus:** claims or choices supported by both views.
2. **Divergence:** material disagreements and the evidence that resolves them.
3. **Accepted contributions:** what Root retained from each view and why.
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
  → Root-owned FUSE.
- `fanout: "small"`: internal Opus parallelism, unrelated to Root–Opus FUSE.

## Composition

The recipes, the marginal-information test and the list of invalid or wasteful
combinations live once, in
[orchestration-router.md](orchestration-router.md#2-high-value-recipes). Use them
from there rather than repeating them here.

## Gate-first loop

For code or objectively testable file work, have Root create a minimal gate outside the source checkout and Opus worktree before delegation. Hash it, run a baseline, and keep it immutable to Opus.

- Missing feature or bug: require RED for the intended reason.
- Review or refactor: preserve a legitimate GREEN baseline and add observable checks.
- Prose or design: freeze a numbered rubric instead of inventing executable tests.
- Failure: resume the same `session_id` with exact criterion IDs, exit code, and failing assertions.
- Retry: one implementation correction per packet (SKILL.md limits); a second
  mismatch returns the packet to Root for triage.
- Gate defect: allow one Root-only, documented, non-weakening repair and re-baseline.
- Exhausted cap: reject, retain the worktree, and record the observed failure.

## Examples

### Russian editorial task

> Objective: Rewrite the supplied section for a product executive. Source boundary: preserve every fact, quotation, and link; invent nothing. Deliverable: 500–700 words in natural business Russian, followed by a short Russian list of semantic edits. Constraints: remove bureaucratic phrasing, unnecessary Anglicisms, and repetition.

### Document structure

> Objective: Design a decision-memo structure that enables a choice among three options. Deliverable: a Russian outline covering context, criteria, evidence, risks, reversibility, and recommendation. For each section, state the question it answers. Do not fill missing facts.

### Frontend/design direction

> Objective: Propose three materially different hero directions and recommend one against the supplied criteria. Deliverable: Russian design handoff covering composition, typography logic, color role, motion principle, responsive behavior, accessibility risks, and implementation cost. Avoid a generic SaaS gradient hero.
