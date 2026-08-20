# Documentation information-architecture audit

**Date:** 2026-08-09
**Scope:** project Markdown included in the 2026-08-08 documentation archive
**Question:** are 72 Markdown files harmful duplication, and what should be
compressed to improve understanding rather than merely reduce file count?

## Conclusion

The corpus does not contain a copy-paste duplication problem. It contains an
**entry-point competition problem**: several documents each tried to explain
the whole product, while normative specifications, ADRs and research correctly
preserved different views of the same decisions.

Deleting evidence to reach a smaller file count would reduce quality. The
effective fix is layered disclosure:

1. one canonical product explanation;
2. one LLM reading router;
3. one current handoff;
4. normative product, architecture and execution documents loaded by task;
5. ADR and research evidence loaded only for the decision being examined;
6. separate Core and Full Evidence archives.

## Baseline

Before consolidation, the project contained 72 Markdown files, 14,019 lines
and 1,054,723 UTF-8 bytes. The largest artifacts were the technical
specification, PRD, executable plan, decision-quality research, agent-native
foundation, Product Alignment, glossary and accumulated handoff.

A normalized long-paragraph comparison found no repeated copy-paste groups.
The strongest literal containment was only 18.4%, between the plain-language
safeguard summary and Intent Amendment 0001. The meaningful duplication was
semantic:

- `LLM-INDEX.md` retold the product instead of routing the reader;
- `continue.md` accumulated session history and repeated nearly every accepted
  decision;
- the development guide repeated the future architecture even though its main
  job is current runtime maintenance;
- a plain-language safeguard summary repeated an accepted Intent Amendment;
- Product Alignment, PRD and technical specification appeared to compete
  because no entry document clearly assigned their different jobs.

## Ownership after consolidation

| Document class | One job | Must not become |
| --- | --- | --- |
| `README.md` | Canonical plain-language explanation of the problem, product, process and current/future boundary | Session history or exhaustive specification |
| `LLM-INDEX.md` | Route a fresh model to the minimum authoritative context for its task | Second product summary |
| `continue.md` | Current durable state, validation, blockers and next safe action | Chronological project diary |
| Product Alignment + accepted amendments | Product Owner-recognized intent and its immutable semantic changes | Technical implementation plan |
| PRD | Product promises, JTBD, costs, success measures and product roadmap | Source of technical contracts |
| Agent-native foundation | Cross-cutting engineering principles and evidence rules | Checklist of fashionable practices |
| Technical specification | Canonical technical artifacts, states, authorities and interfaces | Product-marketing explanation |
| Executable plan | Agent-grabbable dependencies, slices, gates and completion evidence | Alternative architecture |
| ADRs | Motivation, decision, expected result, consequences and status | Another narrative overview |
| Research/challenges | Primary-source evidence, alternatives and adjudication history | Live product authority |
| Glossary | Exact meanings and anti-meanings for domain terms | Required cold-start reading |

## Changes made

- Added the canonical product README.
- Reduced the LLM index to navigation and conflict order.
- Reduced the handoff to current state and next action; the previous exact
  version remains recoverable in the dated 2026-08-08 archive.
- Narrowed the development guide to the implemented Delegate Opus runtime and
  links to future-product authority.
- Removed the archival safeguard summary after redirecting its only inbound
  product link. Its authoritative substance remains in Intent Amendment 0001,
  Product Alignment v2 and the README.
- Preserved ADRs and research as separate load-on-demand evidence.
- Introduced a self-contained Core Pack for fast orientation and a complete
  Full Evidence Pack for exact retrieval.

The previous current-maintenance entry route — LLM index, agent rules, handoff
and development guide — occupied 64,791 bytes. The new route, even after adding
the canonical README, occupies about 41.6 KB: approximately **36% less default
context** while answering the missing product question more directly.

The full corpus shrinks only modestly because evidence is intentionally
retained. This is desirable: default comprehension cost, contradiction risk and
retrieval ambiguity are the quality measures; Markdown file count is not.

The consolidated repository has 73 project Markdown documents: one redundant
summary was removed, while the missing canonical README and this audit were
added. Its text payload is about 1.03 MB, roughly 2% smaller than the baseline;
the meaningful gain is the 36% reduction in the default maintenance reading
route and the much smaller orientation-only Core Pack.

## Second-pass conflict audit and Opus challenge

After consolidation, Sol ran a focused authority/readiness audit and froze the
candidate at aggregate SHA-256
`354fd0d0f1446a06a2e699353cf97f318db80fd2f6d1ef6502b90b141675aae7`.
Exact Opus 5 then challenged that candidate read-only through delegation
`d1ee81f5-3ed8-478c-bb81-96303712975e`; Sol independently adjudicated every
finding before editing.
The call completed in 652.5 seconds under an explicit 1,800-second local
timeout. This is evidence that the raised synchronous limit prevents the old
premature cutoff for a large review; it is not evidence that a client
disconnect can retrieve the result, which is why durable-job sequencing remains
an open product choice.

The review confirmed that no file or section should be deleted or merged.
It found local wording conflicts rather than structural duplication:

- introductory language no longer implies that every strong model owns
  acceptance; Sol alone owns plan and verdict, while tests provide evidence;
- published effects are described through compensation and residual trace,
  not a false promise that external history is literally reversible;
- the product journey now promises a disposable compensated preview, not a
  production deployment hidden inside the MVP;
- current manual Product Owner receipt provenance is distinguished from the
  future digest-bound runtime receipt;
- planning documents no longer claim implementation readiness while the MVP
  surface, operating boundary, first external pilot and Delegate Opus job
  sequencing remain open.

Opus proposed four product questions. Sol combined its interface and installer
questions because they are one user-visible choice, retained the external-pilot
question, and retained the Delegate Opus sequencing question instead of
silently accepting the plan's current post-MVP fallback. These three choices
are now explicit Understanding Debt in Product Alignment and PRD §16.

## Third pass: session-aware candidate v3

After the Product Owner closed those three choices, the repository added only
documents with a distinct authority or evidence job: Intent Amendment 0002,
three ADRs, source-backed session/pilot research and the new challenge/
adjudication receipt. None became a cold-start product summary. README remains
the human explanation, the LLM index remains navigation and `continue.md`
remains current state.

The frozen 20-file candidate had aggregate SHA-256
`028b4d879dbb71725fa45601c6977d303099a882cafab940d00a36c54495909f`.
Exact Opus 5 challenged it through delegation
`db087d72-efc3-424a-8ed8-f9ba5a460a00` in 772.6 seconds, read-only, with no
web, fan-out, subagents or file writes. Sol independently adjudicated all
twelve findings: ten were accepted directly and two only after narrowing the
proposed authority/receipt change. The complete receipt lives in the
[candidate-v3 challenge record](session-aware-candidate-v3-opus-challenge-2026-08-09.md).

The accepted changes did not add a new framework. They closed concrete
interpretation gaps:

- legacy imports now start `unassigned/closure_missing` instead of receiving
  invented Workstream meaning;
- recorded knowledge and unknown raw content are separate in delete preview;
- archive never hides a live job and deletion operations have unambiguous
  names;
- `AuthorityVacant` is a read-only recovery state, not a second orchestrator;
- H00–S02 have an explicit external bootstrap gate before the Rust kernel
  exists;
- H00 result storage has bounded data/cleanup requirements;
- UI-toolkit failure returns a Product Decision instead of silently cutting an
  H1 promise;
- one narrow Battleship task may contain two predeclared comparison arms, while
  an unsafe/unapproved pair terminates as `defer` without a generality claim.

The review exposed two genuine product consequences rather than hiding them as
adapter details: raw transcript ownership after archive and required lifecycle
depth for Hermes/Pi/Claude. They remain visible Understanding Debt and block
holistic candidate-v3 recognition.

After adjudicated edits, the canonical Markdown corpus contains **78 files and
1,138,365 bytes**, excluding generated `artifacts/`, `graphify-out/`,
`node_modules/` and `dist/`. Mechanical checks found zero broken relative
Markdown links, zero duplicate heading groups and zero exact normalized long-
paragraph duplicates. Eight-word shingle containment peaked at 6.2% between
the ADR index and the technical specification; Intent Amendment 0002 versus
Product Alignment was 5.9%. These are low, localized traceability overlaps, not
competing copies.

No new document should be merged merely to restore the earlier file count. The
next bundles should preserve a small entry Core Pack and put the new immutable
decision/evidence records only in the Full Evidence Pack.

## Why the three large specifications remain separate

Product Alignment answers **“is this the product the owner recognizes?”** The
PRD answers **“what must the product promise and how will value be observed?”**
The technical specification answers **“which exact system contracts preserve
those promises?”** The executable plan answers **“in what bounded order can
agents prove them?”**

Combining these views would create one extremely large artifact that every
reader has to load and that no single reader needs in full. Their overlap is
traceability, not waste. When a statement differs materially, the authority
order in `LLM-INDEX.md` prevents silent synthesis.

## Ongoing hygiene rule

Before adding a new documentation file, name its reader, post-read action,
authority and retirement condition. If an existing owner can absorb the
content without changing its job, update that owner. If the new document is
evidence or an immutable decision record, keep it separate but do not add it to
the cold-start route.

A future audit should trigger when one of these signals appears, not merely on
a calendar date:

- two entry documents answer the same reader question differently;
- the cold-start/Core route exceeds its context budget;
- a normative statement lacks one clear owner;
- more than one summary must be edited for the same product change;
- a fresh reader cannot identify planned versus implemented behavior;
- full-archive retrieval repeatedly loads irrelevant evidence.
