# Adaptive Briefing + Nauka pilot receipt — 2026-08-20

## Product outcome

Orch completed its first cross-disciplinary Codex/Sol → DSH Pro → Flash pilot
on a real target project. The accepted Nauka change makes existing page content
visible when browser scripting is disabled. It is one reversible CSS line; no
medical claim, copy, form, personal-data behavior, external service or
publication changed.

Canonical uncommitted patch:

```css
@media (scripting:none){.reveal{opacity:1;transform:none;filter:none}}
```

Target: `/Users/mshkurat/repos/nauka/prototype-1201/styles.css`.

## Runtime and topology evidence

- Harness: exact `dsh-v0.1.0-rc.7`, commit
  `99f6f02fecdb7dff40c3fbc9470f5907c29f74ca`.
- Proven headless modes: native standard-equivalent and code PTC-equivalent.
  Web `minimal` and `cordis/creation` remain `declared_unproven`.
- Models/reasoning: exact `deepseek-v4-pro`/max and
  `deepseek-v4-flash`/max in durable headers.
- Audit: one Pro coordinator plus four parallel Flash lenses: product,
  art-direction, accessibility/performance and medical publishability.
- Critic: fresh Flash/max; the first result was rejected because durable logs
  showed Pro had dropped required child skill invocations. One bounded rework
  invoked Ponytail, orch-worker, code-review and diagnosing-bugs before review
  and returned `pass`.
- Same-Worker continuation across understanding/adjudication is unsupported in
  this connector, so attempts are linked by receipt digest instead.

The full cell, immutable source epoch, Briefs, three validated AttemptReceipts,
cost ledger and four accepted screenshots live at
`/Users/mshkurat/.dsh/worker-cells/nauka-adaptive-pilot-20260820/workspace/_orch/`.

## Acceptance oracles

- `node check.mjs`: exit 0 before implementation, after disposable-cell
  implementation and after canonical integration.
- Host Git diff: exactly one tracked file and one added CSS line.
- Frozen SHA-256: `index.html`, `route.html`,
  `article-protein-glp1.html` and `app.js` unchanged.
- Firefox screenshots: 1440×1000, 768×1024 and 390×844; JavaScript disabled;
  reduced motion. The JS-disabled screenshot renders the hero copy and CTA.
- Keyboard/static accessibility: skip links, native focusable links/buttons
  and global `:focus-visible` remain; reduced-motion CSS remains unchanged.
- Independent Flash Critic: `pass`, product boundary preserved. Residual risk:
  browsers predating `scripting` media support keep the old no-JS failure, but
  no supported path regresses.

## Complete-cost evidence

Across understanding, one rebrief, four audits, implementation, rejected
Critic evidence and accepted Critic rework:

| Evidence | Total |
| --- | ---: |
| Sessions | 12 (6 Pro, 6 Flash; never more than four Flash concurrently) |
| Input tokens | 514,110 |
| Output tokens | 247,587 |
| Reasoning tokens | 176,908 |
| Cache-read tokens | 4,276,480 |
| Sum of root-attempt wall time | 2,167.865 s |

Cache reads were 89.3% of input plus cache-read tokens, so the stable prefix
earned substantial reuse. The wave was nevertheless expensive in reasoning,
output and latency. DSH did not expose an authoritative billed-dollar receipt,
and the Codex host did not expose reliable per-phase Sol/integration timers;
neither value is fabricated.

## Errors converted into leverage

1. The first UnderstandingReceipt found a real nested-sandbox and source-epoch
   evidence gap. The route was narrowed and counter-probed; the gate earned its
   cost for this new medical/business task family.
2. PTC added verification-script rework to a one-line CSS change. This is a
   Candidate Lesson only; compare at least three similar native/PTC attempts
   before changing routing.
3. Pro lost mandatory skills while adapting the first child Critic Brief. Orch
   now validates a Sol-built per-actor AttemptReceipt against durable skill
   calls; self-report, missing child skills and accepted red gates fail. The
   learning ledger still reports `unproven` and `no_change` after one run.
4. The four audit Workers saw a shared curated skill catalogue. Recipient-local
   visibility may reduce context and latency, but needs a comparable holdout
   before changing the connector.

Decision boundary: evaluate the skill receipt after three comparable Critic
holdouts or by 2026-09-20. Remove it if it catches no omissions and increases
full cost at unchanged quality. Keep Ponytail and safety invariants independent
of that lifecycle decision.
