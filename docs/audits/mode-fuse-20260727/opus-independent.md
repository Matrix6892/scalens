# Independent Opus decision record

Completed on 2026-07-28 through the subscription-only bridge.

- Delegation ID: `80bcff9f-d7e0-480d-a670-e8a058b2152d`
- Session ID: `6fb70e33-d75e-4bb9-a1af-0e9dafe1df9e`
- Model observed at runtime: `claude-opus-5`
- Billing route: `claude.ai_subscription`
- Effective effort: `xhigh`
- Filesystem: `none`
- Workflow: `none`
- Fan-out / web / permission denials: `0 / 0 / 0`
- Sol's frozen candidate was not supplied.

This file is a decision-oriented extraction of the independent Russian report
returned by Opus. The exact raw tool result remains in the originating Codex
task transcript.

## Diagnosis

Opus identified three conceptual collisions:

1. The current labels mix the contribution made by Opus with the reducer that
   Sol applies afterward. In particular, an independent check and a FUSE input
   use the same epistemic boundary; only Sol's later treatment differs.
2. The candidate-exposure boundary is the meaningful distinction: a reviewer
   who sees the candidate is fundamentally different from a fresh session that
   does not.
3. “Parallel” is scheduling, and Claude Code fan-out is internal execution.
   Neither is a Sol–Opus collaboration mode or proof of epistemic independence.

## Proposed taxonomy

Opus proposed three contribution types:

| Contribution | Candidate exposure | Opus output |
|---|---|---|
| `produce` | No candidate exists | One bounded specialist artifact |
| `review` | Candidate is visible | Evidence-backed defects and optional localized replacements |
| `independent` | Candidate is withheld in a fresh session | A substantive own answer under the same sources and criteria |

It separately proposed Sol-side reducers:

- `integrate`: verify and incorporate one artifact;
- `adjudicate`: accept or reject findings while keeping the primary artifact;
- `synthesize` / FUSE: Sol authors a new result from substantive independent
  views, covering consensus, divergence, accepted evidence, and discarded
  claims.

The independent report explicitly classified critique, red-team, weakness
search, and an informed second opinion as synonyms for candidate-visible
`review`. It classified a blind alternative as `independent`, parallelism as a
scheduling property, and FUSE as Sol's reducer rather than an Opus call.

## Routing signals

- Deterministic, mechanical, or directly machine-checkable work: Sol/code.
- No candidate and one missing specialist artifact: `produce`.
- Existing object plus a request to inspect that object: candidate-visible
  `review`.
- Material doubt about the frame or approach, high stakes, or anchoring risk:
  fresh `independent`.
- After an independent pass, discrete findings call for adjudication; a
  material frame-level divergence can justify FUSE.
- An ambiguous “second opinion” maps to candidate-visible review when the frame
  is fixed, and to an independent pass when the frame itself is in doubt.

## Composition rule and recipes

Opus proposed a marginal-information rule: a later agent stage is justified
only when it changes the object, information boundary, or evaluation role and
criteria, and has expected value beyond its quota cost.

Recommended recipes:

1. `produce → Sol verify/integrate`
2. `candidate → review → Sol adjudicate/revise`
3. `Sol candidate || Opus independent → Sol adjudicate or FUSE`
4. For a high-value authored artifact only:
   `produce → Sol integration/freeze → fresh candidate-visible review → Sol revise`

Rejected combinations included:

- one session authoring and reviewing its own output;
- marking a candidate-visible pass as independent;
- repeating an independent call merely to “upgrade” it to FUSE;
- treating fan-out as FUSE;
- asking Opus to author the final FUSE synthesis;
- multiple same-model independent calls with the same brief by default;
- splitting one review into several calls when its criteria fit one bounded
  pass.

## Opus value map

The useful general portion of the report placed language, structure, alternative
framing, long-form sense-making, and candidate critique in the high-value
region. It made technical, legal, factual, and implementation claims
conditional on supplied sources and Sol-run validation. Deterministic
transformations, current unsupported facts, final acceptance, and FUSE
authorship remained outside Opus's authority.

The report also repeated medical-product observations injected from unrelated
historical adaptive feedback. Those observations are not evidence for this
skill-design task and must not influence the final taxonomy.

## API and telemetry proposal

Opus proposed optional `opus_role: produce | review | independent` and a
separate `candidate` field, with server rules that require the candidate for
review and reject it for independent work. It acknowledged that a candidate can
still be smuggled through free-form `task` or `context`, so this would improve
visibility and the happy path rather than prove independence.

It recommended recording pass type, fresh-session status, stage relationship,
object/criteria fingerprints, Sol's reducer, and the marginal accepted value of
later stages.

