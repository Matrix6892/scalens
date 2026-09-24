# Strong plans, cheap executes: evidence and what it means for Scalens (2026-09-24)

Two research Workers surveyed current orchestrators and the published evidence
on 2026-09-24 (sources inline). Root then set the findings against Scalens's
own data: 202 outcome rows, 299 bridge jobs, and the first reviewer-panel runs
of the same day. Evidence labels: **M** is measured (a benchmark, study or cost
data). **V** is vendor-measured, with no controlled comparison. **C** is a claim
only.

## Our numbers

| Quantity | Value | Evidence |
|---|---|---|
| Opus Worker results accepted as-is / after Root revision / failed | 27% / 65% / 9% (82 rows) | experience store |
| Worker wall time, median | ~4 min | 74 rows |
| Root review and integration time, median | ~25 min | **6 rows only** |
| Bridge jobs failed | 46 of 299 (15%) | job records |
| Of those, permission denials and usage/quota refusals | 19 + 12 | job records |
| Outcome cause `unknown` | 14 of 82 Opus rows, 38 of 67 DeepSeek rows | experience store |
| Claude Code PRs merged without modification on GitHub, for comparison | 54.9% (M, arXiv 2509.14745) | external |

The expensive part is Root's time, and it is barely measured.

## What the evidence supports

1. **Accept by running code, not by model judgment (M).** Weak tests wrongly
   pass 15–31% of patches:
   - UTBoost arXiv 2506.09289;
   - SWE-bench+ 2410.06992;
   - PatchDiff 2503.15223.

   Selecting among candidates with tests adds 18.8 points (CodeT 2207.10397).
   Meta engineers accepted 73% of mutation-guided tests (2501.12862). Scalens's
   hidden oracles and mutants are the best-supported practice we have.
2. **Keep the hard reasoning in the strong model (M).** On SWE-bench Lite
   (2505.20182):

   | Setup | Resolved | Cost |
   |---|---|---|
   | Strong model alone | 33.7% | $46 |
   | Weak model alone | 20.3% | $7 |
   | Strong model does the early stages | 33.0% | $27.7 |
   | Strong model plans, weak model executes | 25.3% | $28.6 |

   A plan alone loses a quarter of the quality. Aider's architect/editor split
   gains only when the planner reasons well but edits badly; o1 + Sonnet gave
   no gain over o1 alone.
3. **Close real specification gaps before execution (M).**
   - MAST (2503.13657) puts about 42% of multi-agent failures on specification
     and design, about 37% on inter-agent misalignment and about 21% on
     verification.
   - Asking about missing information adds up to 74% on underspecified tasks
     (Ambig-SWE 2502.13069), but models are poor at noticing that a task is
     underspecified.
4. **Verify independently, never by self-review (M).**
   - Self-correction without an outside signal is neutral or harmful (Huang,
     2310.01798).
   - Judges favour their own outputs.
   - LLM judges of code are noisy and order-sensitive (CodeJudgeBench,
     2507.10535).
   - A panel of different model families beats one large judge (2404.18796,
     measured on QA only).
5. **Route by a simple rule; learned routers rarely beat it (M).** Savings range
   from 35% to 85% depending on the task mix (RouteLLM). kNN and simple
   baselines match complex routers (2505.12601, LLMRouterBench 2601.07206).
6. **Choose effort per task (M, V).** Accuracy follows an inverted U against
   reasoning length (2604.10739). A vendor reports that Opus 4.5 at medium
   matched the previous best score with 76% fewer tokens.
7. **Keep diffs small (M, V).** Defect finding drops above about 500 LOC per hour
   of review. LLM review comments raised PR closure time by about 42%
   (2412.18531), so reviewer output needs triage.

## Features seen in other orchestrators

The order is by expected value for us.

| Feature | Seen in | Evidence | Our problem it addresses |
|---|---|---|---|
| Deterministic environment preflight before dispatch | Copilot `copilot-setup-steps`, Anthropic `init.sh` | C | Two thirds of our job failures are environment, permission or quota |
| Automatic Root-time logging and a code-survival proxy | OpenHands (code survival AUC 0.69 vs PR merge 0.58) | M | Root time measured on only 6 rows |
| Criterion-ID acceptance contract; the Worker returns schema JSON of evidence per ID | Factory validation contract, Anthropic sprint contract, `codex exec --output-schema` | V | 65% of results revised |
| Clean-context, diff-only review by a different model family | Cognition, Jules critic | V | Root review time |
| Worker cannot finish until its public checks pass (`Stop`/`SubagentStop` exit 2) | Claude Code hooks | C | Gate-detectable revisions |
| Best-of-N with oracle selection, only for cheap checkable packets | OpenHands (60.6% to 66.4% at N=5), Codex `--attempts`, Cursor `/best-of-n` | M | Cheap-route failures |
| Do not grow the orchestration layer | Cursor removed its integrator; Anthropic dropped sprints; BMAD v6 collapsed roles | V | System complexity |

Linear, the user's backlog idea, has a mature agent API: session states
`pending/active/error/awaitingInput/complete/stale`, typed activities, and a
delegate separate from the assignee. It has no acceptance oracles. It is worth
it only as a mirror, and its state vocabulary is worth copying either way.

## Likely cargo cult in Scalens, with the cheapest test

| Practice | Status | Cheap test |
|---|---|---|
| Understanding turn (6–7 min per cycle) | No coding study found | Log each turn as changed-the-brief / caught-a-misread / no-op; keep it only where at least 1 in 10 turns changes something |
| Lint rules accreted from single failures | Unmeasured | Count fires and outcomes; retire rules that never fire in 6 weeks |
| Cheap reviewers | Noisy in general | Precision and Root triage minutes per reviewer; see the panel below |
| Opus xhigh instead of high | Diminishing returns | Alternate on comparable tasks |
| Learning selector over 202 mixed rows | Simple baselines usually win | Shadow mode: log what it would pick |
| Hidden mutants on every task | Strong in general, costly in Root time | Log per risk class whether a mutant caught what tests and reading missed |

## Reviewer panel, first data (2026-09-24)

On two real changes, reviewers saw identical context. Root verified every
finding, and Root's hidden mutants served as ground truth.

| Change | Reviewer | Findings | Confirmed | Notes |
|---|---|---|---|---|
| t3code v3 (redaction, retry, continue) | Luna max (9 min) | 6 | 4 + 1 plausible | found both camelCase and plural-token leaks |
| t3code v3 | DS Flash max (18 min) | 5 | 5 | found the quoted-Bearer leak and the dead retry gate |
| P2 (redispatch, reroute) | Sol xhigh (5 min) | 5 | 5 | the highest recall; the only one to see the check() gap |
| P2 | Luna max (4 min) | 3 | 3 | the only one to find the later retry deadline |
| P2 | DS Flash max (10 min) | 2 | 2 | |
| P2 | GLM Flash max (14 min) | 4 | 4 | found the lost continuation context too; the same variant failed on t3code v3 with a provider 400 on `reasoning_effort` |

- On t3code v3, the two cheap reviewers overlapped on one defect out of 8
  confirmed.
- A context-assembly slip by Root planted a real mutant in the P2 context; all
  four reviewers caught it.
- On P2, with 6 Root-verified defects, recall was Sol 5/6, GLM Flash 4/6,
  Luna 3/6 and DS Flash 2/6. Precision was 100% for all four. Sol with Luna
  covered all 6.
- Reviewers are complementary. A panel beats any single reviewer, so the order
  must come from data.

## Measurement protocol: a one-month verdict on whether delegation saves full cost

1. **Root minutes from session timestamps, never self-reported.** In METR's
   trial, developers were 19% slower but believed they were 20% faster.
2. **Randomise the arm at intake.** For tasks marked delegable, a coin decides
   Delegate or Root-solo, stratified by risk class.
3. **Primary metric:** full cost per accepted task. It includes Root and user
   minutes, failed and environment-aborted attempts, and the quota share. A task
   counts as accepted when it passes the hidden oracle and needs no fix for 14
   days.
4. **Sample size.** About 21 tasks per arm detect a 2× saving; a 30% saving
   needs about 80 per arm. Quality is checked as non-inferiority, with a margin
   of 10–15 points set in advance.
5. **Ritual catch logs, not factorial experiments.** Drop any ritual that costs
   more than 2 Root minutes and changes fewer than 1 in 20 decisions.
