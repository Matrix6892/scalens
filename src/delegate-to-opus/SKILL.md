---
name: delegate-to-opus
description: Route work among deterministic code, GPT-5.6 Sol, and exact Claude Opus 5 through a local Claude.ai Max subscription-only bridge; automatically decide whether Opus is useful, choose a bounded PRODUCE, candidate-visible CHALLENGE, or fresh INDEPENDENT pass, compose stages only when they add non-overlapping information, and apply a Sol-owned FUSE reducer only when reconciliation creates value. Also choose the safest validation, Claude Code workflow, effort, and filesystem boundary. Use when the user names this skill, Opus, Claude, a second opinion, critique, comparison, or FUSE, or when a second-model advantage is likely for nuanced Russian writing, document structure, synthesis, frontend/design direction, visualization, research, architecture, code/security review, simplification, or independent verification. Prefer deterministic checks and Sol-only execution when Opus adds no material value; never transfer final authority away from Sol.
---

# Delegate To Opus

Keep GPT-5.6 Sol as the sole orchestrator, integrator, and final reviewer. Treat every Opus result as an untrusted specialist draft until Sol verifies it against the task, sources, repository, and acceptance criteria.

Use only the local `opus_subscription` MCP tools. Never call `claude` directly, add a fallback model, supply an Anthropic API key, enable usage credits, or route through Console, Bedrock, Vertex, Foundry, Sonnet, or Fable.

## Route the workflow

Read [orchestration-router.md](references/orchestration-router.md) before the first routing decision in a task and whenever task type, risk, validation, or escalation is unclear. Assign each step to the most reliable actor:

- use deterministic code for repeatable checks, transformations, hashes, linting, type checking, and tests;
- use Sol for decomposition, tool use, implementation, integration, acceptance, and the final answer;
- use Opus for bounded work that benefits from its Russian editorial, document-structure, synthesis, design, or independent-critique strengths.

Choose the smallest sufficient topology and add compute only to buy justified confidence. Never replace a machine-checkable condition with an agent opinion, and never add another agent where code or Sol is already sufficient.

## Choose the pass and reducer

Keep three concepts separate:

| Kind | Use it when | Contract |
|---|---|---|
| **SOL_ONLY** routing outcome | The work is deterministic, mechanical, straightforward for Sol, or gains no material value from Opus. | Sol and local validators complete it without spending Opus quota. |
| **PRODUCE** Opus pass | No candidate exists and one bounded artifact benefits from Opus's specialist strengths. | Opus creates the artifact; Sol verifies and integrates it. Add `opus-produce`. |
| **CHALLENGE** Opus pass | A candidate is intentionally visible and the goal is to find defects, omissions, edge cases, or costly assumptions in that object. | Opus returns evidence-backed findings and localized replacements by default; Sol accepts or rejects each finding. Add `opus-challenge`. Critique, review, red-team, weakness search, and an informed second opinion are synonyms, not extra modes. |
| **INDEPENDENT** Opus pass | Anchoring risk or doubt about the frame makes a fresh view materially useful. | Freeze Sol's position, start a fresh session, and withhold Sol's candidate, preferred conclusion, and suspected defect. Opus returns a substantive own position. Add `independent-opinion`. |

Exactly one Opus pass type applies to a new delegation. `CHALLENGE` and `INDEPENDENT` are mutually exclusive because candidate exposure cannot be both true and false.

Sol then chooses the reducer:

- **INTEGRATE** by default: validate, accept or reject contributions, revise as needed, and retain one primary artifact.
- **FUSE** exceptionally: validate at least two substantive independent inputs and let Sol alone author a new synthesis covering consensus, material divergence, accepted contributions, discarded claims, and the final decision or artifact. Add `sol-opus-fuse` only with `independent-opinion`.

Use FUSE when reconciliation itself creates value: frame-level disagreement, consequential trade-offs, complementary technical and language/design strengths, high-impact ambiguity, or an explicit request. Do not FUSE a routine transformation, a decisive gate-driven implementation, a challenge checklist, or a single clear deliverable. An ordinary independent pass may resolve through INTEGRATE or be promoted to FUSE after its divergence is known; never repeat the Opus call merely to “upgrade” the reducer.

“Parallel” describes scheduling, not a mode. Epistemic independence comes from freezing and withholding Sol's candidate even if the passes run sequentially. `fanout: "small"` controls Opus's internal Claude Code subagents and never enables FUSE.

## Delegate

1. Infer the task class and 2–4 short domain tags.
2. Call `get_opus_profile` with the domain tags when Opus remains a candidate; do not let a generic collaboration tag substitute for task-specific evidence.
3. Use [orchestration-router.md](references/orchestration-router.md) to select SOL_ONLY or exactly one Opus pass, the Sol reducer, any justified multi-stage recipe, and the matching validation route.
4. Read [claude-code-playbook.md](references/claude-code-playbook.md) before the first delegation in a task and whenever selecting a workflow, filesystem mode, web, fan-out, or non-default effort.
5. Read [delegation-guidance.md](references/delegation-guidance.md) for substantial writing, structure, synthesis, design, CHALLENGE, INDEPENDENT, FUSE, or any gate-first task.
6. Keep straightforward execution in Sol. If Opus is selected, freeze and briefly announce the smallest sufficient recipe before writing the brief.
7. Add exactly one pass tag on a new delegation:
   - `opus-produce` for PRODUCE;
   - `opus-challenge` for CHALLENGE and supply the exact candidate as source data;
   - `independent-opinion` for INDEPENDENT.
8. For INDEPENDENT or FUSE:
   - freeze Sol's short provisional position, evidence, uncertainties, and acceptance checks before calling Opus;
   - start a fresh Opus session;
   - give Opus the same sources and criteria but never Sol's candidate, conclusion, preferred framing, or suspected defect;
   - for FUSE, also add the `sol-opus-fuse` tag and let only Sol produce the final synthesis.
9. Write the control brief in English: objective, audience/use, source boundary, deliverable, constraints, acceptance criteria, and uncertainty rule. Preserve quoted Russian source text verbatim. Ask for private English planning without exposed chain-of-thought and a natural Russian artifact unless another output language is explicitly required.
10. Select the Claude Code mode:
   - use `claude_workflow: "none"` for Russian prose, document architecture, synthesis, design concepts, and ordinary specialist drafts;
   - use an allowlisted workflow only for its documented fit;
   - use `fanout: "small"` only for genuinely independent sources or parallel checks; `code-review` and `deep-research` resolve to bounded small fan-out automatically because their built-in workflows use subagents;
   - add `public-web` or `independent-sources` tags only when public web access is safe and necessary.
11. Default to `effort: "auto"`. Override only when the playbook gives a clear reason.
12. Select filesystem access:
   - use `none` by default;
   - use `read-only` with an absolute `cwd` for inspection;
   - use `isolated-worktree` with an absolute Git `cwd` for any permitted edit or corrective workflow.
13. Call `delegate_to_opus` with the English control brief, minimal verbatim context, exact deliverables, frozen acceptance criteria, domain tags, and the stable pass tag. Select workflows through `claude_workflow`; never place a slash command in user-controlled task text.

Call `opus_status` before the first delegation when authentication, subscription quota, or model availability is uncertain. The bridge proves current subscription routing with a zero-token headless `/usage` call and separately confirms that usage credits are disabled through Claude Code's current credential store. On macOS that store is Keychain, not the legacy `.credentials.json`. Non-zero historical credit counters are informational when `enabled: false`; current overage routing or enabled/unknown credits still fail closed. On `subscription_auth_expired`, ask the user to run:

```bash
claude auth login --claudeai
```

Stop on `model_mismatch`, `auth_not_subscription`, `billing_override_detected`, unknown usage, enabled/detected extra usage, or quota reserve errors. Never repair these by weakening a guard.

## Gate first

For objectively verifiable code or file work, create the smallest Sol-owned gate before delegation. Keep it outside both the source checkout and the Opus worktree, defaulting to `~/.codex/state/delegate-to-opus/gates/<run-id>/`. Hash it with SHA-256, retain its baseline output, and verify the hash before every run. Opus must not author, edit, or replace the gate.

- Require an expected RED baseline for missing-feature or bug-fix work. Stop if it fails for an unrelated environment or dependency reason.
- Allow a GREEN baseline for review, refactor, or behavior-preserving work; require the original checks to remain green plus the new criteria.
- Use a frozen numbered rubric instead of an artificial executable gate for prose, document structure, or design.
- Ensure the baseline run leaves the source checkout unchanged before creating the Opus worktree.

## Review and revise

1. Independently verify factual claims, citations, code, files, Russian wording, design feasibility, and every acceptance criterion.
2. For a gate-first task, verify the gate SHA-256 and worktree fingerprint, then run the unchanged gate after every Opus turn.
3. If criteria fail, resume the returned `session_id` with the exact failed criterion IDs, exit code, and verbatim failing assertions. Keep full logs locally; send only the complete failure evidence needed to act. Preserve the same filesystem boundary and worktree.
4. Allow at most three correction turns. After two identical or non-improving failure signatures, triage implementation, environment, and gate defects before another turn.
5. Repair a proven defective gate at most once, only as Sol. Record old/new hashes and re-run the baseline. Never remove or weaken a legitimate requirement.
6. Accept or integrate only the parts Sol has verified. If the correction cap is exhausted, reject the result and retain the worktree for inspection.
7. For CHALLENGE, have Sol report accepted and rejected findings and revise the primary artifact. For INDEPENDENT, have Sol report verified additions, rejected claims, and whether its original result changes. Promote the reducer to FUSE without another Opus call only when the independent result is candidate-level and reconciliation adds material value.
8. For FUSE, have Sol produce the final synthesis: consensus, material divergence, accepted contributions from each view, discarded claims, and the resulting decision or artifact. Do not ask Opus to fuse against Sol's candidate.
9. Call `record_opus_feedback` after final review. Preserve the domain and pass tags, and record Sol-observed outcome, score, revision count, Russian-language strengths or weaknesses, and prompt lessons; never copy Opus self-evaluation into the profile.

For an isolated worktree:

- inspect the returned path, changed files, diffstat, and exact `diff_sha256`;
- run Sol-owned validation there as needed;
- integrate accepted changes manually into the main workspace;
- never ask the bridge to merge, copy, push, or open a PR;
- call `finalize_opus_worktree` only after reviewing the current fingerprint and only when deletion is intended. It is approval-required and irreversible.

## Adapt conservatively

Use statistics for the matching `task tag × workflow × effective effort`. Stable pass tags make PRODUCE, CHALLENGE, INDEPENDENT, and FUSE observations visible, but generic pass history must not override more specific domain evidence.

- Treat one observation as tentative and two as emerging prompt guidance.
- Change routing or effort recommendations only after three comparable observations.
- Prefer exact, recent task evidence over generic priors.
- When comparable results repeatedly need revision or are rejected, strengthen source boundaries and criteria, raise effort when appropriate, or keep the task in Sol.
- When comparable results are consistently accepted, delegate more confidently but still verify.
- Never let learning change the Max-only billing guard, exact model pin, sandbox, fan-out caps, worktree isolation, or Sol’s final authority.
