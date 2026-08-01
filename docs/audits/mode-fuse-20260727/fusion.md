# Sol-owned FUSE — collaboration-mode revision

Inputs:

- Frozen Sol position SHA-256:
  `f4c044c0bafd2b57e011de3524d36c40a83f76b350e0c997c6e8ad1ebf5edd29`
- Frozen rubric SHA-256:
  `2ae88d6c31b945abe71aa07a3692ad2d11191dc6671ba00612b107bfb859c3d4`
- Independent Opus delegation:
  `80bcff9f-d7e0-480d-a670-e8a058b2152d`

## 1. Consensus

Both passes independently support the same core model:

1. `SOL_ONLY` is a zero-call routing outcome, not an Opus mode.
2. Opus has three materially distinct information roles:
   - create a bounded artifact;
   - inspect a visible candidate for defects;
   - form a fresh view without seeing Sol's candidate.
3. Critique, red-team, weakness search, and an informed second opinion are
   synonyms for the candidate-visible pass, not separate modes.
4. Candidate-visible challenge and blind independence cannot coexist in one
   pass.
5. FUSE belongs to Sol. It is neither an Opus pass, an MCP workflow, a slash
   command, a fan-out alias, nor an automatic suffix on every delegation.
6. Parallel timing is not a mode. Epistemic independence comes from a frozen
   Sol position and candidate withholding, even when calls execute
   sequentially.
7. Validation, Claude Code workflow, filesystem access, web, fan-out, and
   effort are orthogonal execution axes.
8. Multiple stages are justified only when they have distinct information
   roles and expected marginal value.
9. Stable telemetry and evals are necessary; safety and final authority remain
   invariant.

## 2. Divergence

### Naming the candidate-visible pass

- Sol proposed `CHALLENGE`.
- Opus proposed `review`.

Decision: use **`CHALLENGE` as the stable internal pass name and
`opus-challenge` as its tag**, while documenting “candidate-visible review” on
first mention. This avoids collision with the existing Claude Code
`code-review` workflow and makes the information goal explicit. Natural user
phrases such as “review”, “critique”, and “second opinion” route into it.

### Number of Sol reducers

- Sol proposed the minimal user-facing distinction: normal verified integration
  versus exceptional FUSE.
- Opus separated `integrate`, `adjudicate`, and `synthesize`.

Decision: keep **`INTEGRATE` and `FUSE`** in the skill contract.
`INTEGRATE` includes accepting/rejecting challenge findings and revising the
primary artifact; a third reducer name does not change agent behavior enough to
justify more taxonomy. Detailed recipes may use the verb “adjudicate” in prose.

### Shape of an independent result

- Sol allowed a bounded alternative or decision-relevant independent findings.
- Opus preferred a complete own answer.

Decision: require a **substantive own position adequate to test the frame**, not
necessarily a polished duplicate artifact. FUSE requires a candidate-level
independent result. If Opus returns only discrete findings, Sol integrates them
and does not manufacture a ceremonial FUSE.

### When FUSE is selected

- The frozen Sol position selects FUSE before the Opus call when impact,
  ambiguity, complementarity, or an explicit user request justifies it.
- Opus recommends choosing the reducer only after seeing the divergence.

Decision: Sol may **plan FUSE prospectively** for explicit FUSE or high expected
complementarity, but confirms it after validation. A normal independent pass
may be promoted to FUSE without another Opus call when its material divergence
justifies synthesis. It may also resolve through ordinary integration when only
discrete verified deltas emerge. An explicit user request still receives a
transparent fusion record, even when consensus dominates.

### MCP fields

- Sol preferred tags and compatibility.
- Opus proposed optional `opus_role` and `candidate`.

Decision: **do not add either field now**. A separate candidate field cannot
prevent the same text from appearing in free-form `task` or `context`, so it
would create an appearance of enforcement without proving epistemic isolation.
The user also explicitly does not require strict typing. Preserve the API and
use stable pass tags, prompt boundaries, fresh-session rules, evals, and Sol
review. Runtime validation may reject contradictory stable tags without adding
an enum.

## 3. Accepted from Sol

- `PRODUCE`, `CHALLENGE`, and `INDEPENDENT` as the compact pass taxonomy.
- `SOL_ONLY` as a routing result and FUSE as a Sol reducer.
- The five product recipes, including the high-value post-production fresh
  challenge.
- A challenge checklist alone is not a second substantive candidate for FUSE.
- API restraint and stable tags:
  `opus-produce`, `opus-challenge`, `independent-opinion`,
  `sol-opus-fuse`.
- Task signals based on missing artifact, candidate existence, defect goal,
  anchoring risk, impact, ambiguity, complementarity, and validation.

## 4. Accepted from Opus

- Make candidate exposure the first explicit epistemic distinction.
- Let an ordinary independent pass resolve to integration or FUSE after the
  divergence is known, without spending quota on another Opus call.
- Use a marginal-information test for every additional stage: it must change
  the object, information boundary, or evaluation role/criteria and have
  expected value.
- Make candidate-visible challenge return evidence-backed findings and
  localized replacements by default, not an unsolicited full rewrite.
- Explicitly state that parallelism is scheduling, not a mode.
- Measure the accepted marginal value of later stages.
- Treat unrelated adaptive observations injected through generic collaboration
  tags as non-evidence for the current domain.

## 5. Discarded

- Separate named modes for critique, review, red-team, weakness search, and
  informed second opinion.
- A user-facing `ADJUDICATE` mode.
- Mandatory complete polished output for every independent pass.
- Automatic FUSE after every independent pass.
- Multiple same-prompt Opus samples as a default route.
- `opus_role` and `candidate` fields without a demonstrable enforcement gain.
- Case-specific medical-product observations as evidence for orchestration
  design.
- Any recipe that lets Opus author the final synthesis, challenges its own
  output in the same session, or treats internal fan-out as model diversity.

## 6. Final taxonomy

### Routing outcome

`SOL_ONLY`: deterministic code or Sol completes the task when Opus has no
material marginal advantage.

### Opus pass types

| Pass | Candidate visibility | Purpose | Stable tag |
|---|---|---|---|
| `PRODUCE` | No Sol candidate is supplied | Create one bounded specialist artifact | `opus-produce` |
| `CHALLENGE` | The candidate is intentionally visible | Find evidence-backed defects, omissions, edge cases, and costly assumptions | `opus-challenge` |
| `INDEPENDENT` | Fresh session; Sol candidate and preferred conclusion are withheld | Produce an unanchored substantive position that can test the frame | `independent-opinion` |

Exactly one pass type applies to an Opus call. `CHALLENGE` and `INDEPENDENT`
are mutually exclusive.

### Sol reducers

- `INTEGRATE` is the default: validate, accept or reject specific contributions,
  revise as needed, and retain final authority.
- `FUSE` is exceptional: validate at least two substantive independent inputs
  and author a new coherent result with consensus, divergence, accepted
  contributions, discarded claims, and the final decision or artifact.

### Product recipes

1. `OPUS PRODUCE → SOL VERIFY/INTEGRATE`
2. `SOL CANDIDATE → OPUS CHALLENGE → SOL VERIFY/REVISE`
3. `SOL CANDIDATE || OPUS INDEPENDENT → SOL INTEGRATE`
4. `SOL CANDIDATE || OPUS INDEPENDENT → SOL FUSE`
5. High-value escalation only:
   `OPUS PRODUCE → SOL INTEGRATE/FREEZE → fresh OPUS CHALLENGE → SOL REVISE`

The user only mentions `$delegate-to-opus`. Sol chooses and briefly announces
the smallest sufficient recipe. Multiple stages are allowed only when each
adds a non-overlapping information role and clears the marginal-value test.

