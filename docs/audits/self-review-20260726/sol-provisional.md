# Frozen Sol provisional view

Do not disclose this candidate view to Opus during the independent review.

## Position before delegation

- The bridge is functionally strong: fail-closed subscription/model guards,
  small MCP surface, isolated worktrees, and broad automated coverage.
- The main maintainability risk is concentration of responsibilities:
  `claude.ts` is 1729 lines, `index.ts` is 1001, and `bridge.test.ts` is 1349.
- A large file is not itself a defect. Splitting is acceptable only around a
  proven cohesive seam and only if it reduces reasoning surface without
  duplicating policy or weakening runtime checks.
- The best outcome may be no production refactor if review finds no
  evidence-backed improvement.

## Uncertainties

- Whether billing/usage parsing and Claude process orchestration have a clean,
  low-risk module boundary.
- Whether MCP handler repetition justifies extraction or is clearer inline.
- Whether tests expose all externally important invariants during a move.

## Frozen acceptance checks

1. Preserve exact `claude-opus-5`, Max-only routing, disabled-credit guard,
   quota reserves, sandbox, and fan-out caps.
2. Preserve the five MCP tools and backward-compatible schemas/events.
3. Add no dependency and no speculative abstraction.
4. Demonstrate a concrete maintainability gain, not merely fewer lines per file.
5. Keep documentation and runtime behavior aligned.
6. The immutable gate must remain GREEN after every proposed change.
7. Sol independently reviews and manually integrates only the accepted diff.
