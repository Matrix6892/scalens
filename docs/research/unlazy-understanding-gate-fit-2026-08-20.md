# unlazy × Orch Understanding Gate: fit assessment

Date: 2026-08-20

Upstream source epoch: [`Leonxlnx/unlazy@ed9e8d2b5919698cf2c54bda270d507e10b69617`](https://github.com/Leonxlnx/unlazy/tree/ed9e8d2b5919698cf2c54bda270d507e10b69617)

Upstream Git tree: [`7e079f63e8fbe09abbe9da83083a4e37bd7b8230`](https://api.github.com/repos/Leonxlnx/unlazy/git/trees/7e079f63e8fbe09abbe9da83083a4e37bd7b8230)

Scope: compare only the strongest `unlazy` mechanisms with the already implemented Orch Understanding Gate. This is not an installation record.

## Decision

Use **adopt ideas only** for the next Wave. Connect the existing
`UnderstandingReceipt` to the strongest `unlazy` idea: every restated outcome
and deliverable must point back to a frozen, observable acceptance oracle, and
every later completion claim must carry independently produced evidence.

Do not install or activate `unlazy` in the normal Orch runtime now. It addresses
execution completeness, not semantic understanding, and its executable path
lets a writable Markdown file supply shell commands. Its optional hard stop is
Claude Code-only. These are poor fits for Orch's Sol-owned acceptance boundary.

The minimal combined flow is:

```text
Sol Work Packet + frozen acceptance oracles
                  |
                  v
Worker UnderstandingReceipt
  - outcome/effect/use in own words
  - every deliverable mapped to an existing oracle
                  |
                  v
Sol: accept | one rebrief | stop
                  |
                  v
separate execution attempt
                  |
                  v
Sol-owned gate execution + evidence + independent Critic
```

This is one chain, not one trust boundary. The Worker may explain how it expects
the frozen oracle to prove the result; it may not author, replace, weaken or
execute its own final acceptance gate.

## What upstream actually is

### License, installation and runtime

- The source is MIT licensed; copied or substantially derived code must retain
  the copyright and permission notice
  ([`LICENSE`, lines 1–20](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/LICENSE#L1-L20)).
- The documented installation is either the floating
  `npx skills add Leonxlnx/unlazy` or a floating `git clone` into an agent's
  skill directory
  ([`README.md`, lines 36–58](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/README.md#L36-L58)).
  Neither command pins the reviewed commit.
- The Markdown discipline is portable, but the scripts require Node 16+; hard
  enforcement through a Stop hook is explicitly Claude Code-only
  ([`README.md`, lines 13–15](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/README.md#L13-L15),
  [`README.md`, lines 170–176](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/README.md#L170-L176)).
- The pinned Git tree contains no `package.json`; the three `.mjs` scripts use
  Node built-ins rather than npm runtime dependencies
  ([immutable tree](https://api.github.com/repos/Leonxlnx/unlazy/git/trees/7e079f63e8fbe09abbe9da83083a4e37bd7b8230),
  [`gate-check.mjs`, lines 14–16](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L14-L16)).
- The reviewed commit is unsigned according to GitHub's immutable commit
  response. A candidate therefore needs an explicit commit/tree pin and local
  file hashes, not trust in a tag or install command
  ([commit record](https://api.github.com/repos/Leonxlnx/unlazy/commits/ed9e8d2b5919698cf2c54bda270d507e10b69617)).

### Exact lifecycle

1. The skill tells the acting agent to create `GATES.md` before substantive
   work, with one checkbox per outcome plus optional `CHECK`, `EXPECT` and
   `EVIDENCE` lines. Manual evidence is written by the agent
   ([`SKILL.md`, lines 17–31](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/SKILL.md#L17-L31)).
2. In orchestrated mode the driver writes `PLAN.md` and leaf/branch gate files,
   dispatches a fresh agent with the contract and its gate file, then is told to
   verify the returned leaf
   ([`orchestration.md`, lines 7–29](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/orchestration.md#L7-L29)).
3. `gate-check.mjs` parses `GATES.md` and `gates/*.md`. Without `--status`, it
   runs every eligible `CHECK` via `spawnSync(..., { shell: true })`, combines
   stdout and stderr, and declares success from an `EXPECT` substring/regex or,
   when no `EXPECT` exists, exit status zero
   ([`gate-check.mjs`, lines 25–46](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L25-L46),
   [`gate-check.mjs`, lines 117–141](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L117-L141)).
4. On a match the checker mutates the gate file: it checks the box and replaces
   `EVIDENCE` with at most the last two non-empty output lines, capped at 200
   characters
   ([`gate-check.mjs`, lines 87–91](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L87-L91),
   [`gate-check.mjs`, lines 128–156](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L128-L156)).
5. A checked gate whose evidence is absent or still `pending` remains unmet.
   This is the strongest useful ledger invariant
   ([`gates.md`, lines 36–44](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/gates.md#L36-L44)).
6. `ABANDON: <id> <reason>` makes a gate resolved for both the checker and the
   hook. The parser even accepts an empty reason and substitutes `(no reason)`
   ([`gates.md`, lines 25–34](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/gates.md#L25-L34),
   [`gate-check.mjs`, lines 44–76](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L44-L76),
   [`gate-check.mjs`, lines 111–118](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L111-L118)).
7. `--status` does **not** re-run commands; it only parses current boxes and
   evidence. Upstream orchestration guidance separately asks the parent to
   spot-rerun `CHECK` commands, so `--status` alone is not independent
   verification
   ([`gate-check.mjs`, lines 18–23](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L18-L23),
   [`gate-check.mjs`, lines 117–119](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L117-L119),
   [`orchestration.md`, lines 20–24](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/orchestration.md#L20-L24)).
8. `install-hooks.mjs` writes an absolute command into project-local, shared or
   global Claude settings
   ([`install-hooks.mjs`, lines 19–29](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/install-hooks.mjs#L19-L29),
   [`install-hooks.mjs`, lines 63–85](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/install-hooks.mjs#L63-L85)).
9. The Stop hook scans gate files and blocks a Claude Code stop while gates are
   unmet. It fails open on missing/unreadable state, treats abandoned gates as
   resolved, and releases after more than six unchanged blocks
   ([`stop-hook.mjs`, lines 26–50](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/stop-hook.mjs#L26-L50),
   [`stop-hook.mjs`, lines 59–107](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/stop-hook.mjs#L59-L107)).

## Existing Orch coverage (historical snapshot, 2026-08-20)

The following records the implementation inspected on 2026-08-20. Historical
source is retained in commit `a9ffdee191061d23b5ddb469f056f2bf75628514` and can
be read with `git show COMMIT:PATH`. The Python compiler and the old skill path
below were subsequently retired. Current counterparts are the
[Rust Brief implementation](../../apps/session-command-center-preview/src/brief.rs)
and the [Scalens skill](../../plugins/scalens/skills/scalens/SKILL.md);
their present behavior must not be attributed to the historical source.

At that snapshot the relevant capability was already executable:

- Work Packets already freeze outcome, deliverables, non-goals, constraints,
  acceptance oracles, authority and stop conditions; provider/model facts are
  excluded from the host-neutral packet
  (`plugins/deepseek-harness-orchestrator/scripts/brief_compiler.py`, lines 23–109 at the commit above).
- `UnderstandingReceipt` already carries `restated_outcome`, deliverables,
  non-goals, constraints, assumptions, conflicts, verification plan and first
  action; the validator rejects unknown shape, numeric scores, false
  `aligned + conflicts`, and non-aligned receipts without a mismatch
  (`plugins/deepseek-harness-orchestrator/scripts/brief_compiler.py`, lines 31–34 and 157–179 at that commit).
- The policy already chooses `required` for material or unproven task classes,
  permits a narrow skip, allows at most one rebrief, and requires a separate
  execution attempt bound to the accepted receipt digest
  (`plugins/deepseek-harness-orchestrator/scripts/brief_compiler.py`, lines 48–52 and 141–179,
  and `plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/SKILL.md`, lines 57–71 at that commit).
- The Worker is already told that the Brief does not grant new authority, that
  understanding is read-only, and that a self-review is not acceptance
  ([`orch-worker/SKILL.md`, lines 8–42](../../src/deepseek-worker-skills/orch-worker/SKILL.md)).
- The current architecture explicitly requires the implementation Worker not
  to author its own GateBundle and final validation to run from a Sol-owned
  workspace outside the Worker workspace
  ([`AGENTS.md`, lines 103–115](../../AGENTS.md)).

Therefore a second receipt, a second gate store, `GATES.md`, a new orchestrator
or an `unlazy` skill dependency would duplicate implemented policy rather than
fill the actual gap.

## Strong mechanisms worth transferring without installation

| Upstream mechanism | Minimal Orch transfer | Why it helps Understanding | Boundary |
|---|---|---|---|
| Outcomes, not activities; prefer observable/runnable gates ([`gates.md`, 46–59](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/gates.md#L46-L59)) | Define `restated_outcome` as the observable effect **and how the result will be used**, not the artifact name | A Worker can reproduce the noun in a task while missing its intended effect | Semantic rule in the existing receipt; no new field |
| Persistent acceptance ledger before work ([`SKILL.md`, 17–29](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/SKILL.md#L17-L29)) | In `verification_plan`, require each restated deliverable to reference an existing `acceptance_oracles[n]`; the Worker may explain the expected observation but may not invent a new oracle | Exposes silently dropped deliverables and oracle mismatch before execution | Sol-authored Work Packet remains source of truth |
| Checked-without-evidence is unmet ([`gates.md`, 36–44](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/gates.md#L36-L44)) | Treat every final claim without a Sol-owned gate receipt as `unverified`, never accepted | Prevents a correct paraphrase from turning into self-acceptance | Applies after execution, not inside understanding judgment |
| Parent re-verifies instead of trusting leaf self-certification ([`orchestration.md`, 39–55](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/references/orchestration.md#L39-L55)) | Sol executes the frozen GateBundle outside the Worker workspace; Worker output is evidence input, not the verdict | Keeps the Worker honest about the oracle it restated | Do not use `--status` as re-execution |
| Re-measure report numbers ([`SKILL.md`, 62–66](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/SKILL.md#L62-L66)) | Any number used in Sol's verdict comes from the GateBundle/usage receipt at report time | Removes memory-based claims from learning records | No extra gate file needed |
| Surface abandoned scope rather than silently delete it ([`SKILL.md`, 29–31](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/SKILL.md#L29-L31)) | Preserve the idea as `blocked/unverified + reason`; route to Sol rebrief/stop | Makes a changed interpretation visible | Unlike upstream, it must **not** count as accepted/resolved |

### Precise Understanding Gate refinement

Keep the existing JSON schema. Change only its documented semantics and the
Sol adjudication rubric:

1. `restated_outcome` names the observable effect and intended use.
2. Each `deliverables[i]` remains recognizable as the same requirement, not a
   new or narrower artifact.
3. Each `verification_plan[i]` uses a compact reference such as
   `deliverables[0] -> acceptance_oracles[1]` and explains the observation.
   It does not contain a shell command proposed by the Worker.
4. Every acceptance oracle is covered or explicitly named as irrelevant with
   a Brief-backed reason. Missing coverage makes the initial receipt
   `needs_context` or causes Sol to rebrief; it cannot be `aligned` by silence.
5. Sol records the initial Worker status separately from its own
   `accept | rebrief | stop` verdict. In learning, especially count false
   alignment: Worker said `aligned`, Sol found rebrief/stop.

This is the useful connection to `unlazy`: acceptance coverage becomes visible
before work, while authority stays where Orch already puts it.

## Trust and security boundary

### Must not be enabled

- **No normal or global skill installation.** The frontmatter can auto-trigger
  on substantial work and its own orchestrated mode introduces a competing
  driver/depth topology
  ([`SKILL.md`, lines 1–8 and 33–51](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/SKILL.md#L1-L8)).
- **No Worker-authored `GATES.md` as acceptance.** It lets the implementation
  actor choose the success criteria and mutate the ledger it later reports.
- **No host-authority `gate-check.mjs` over Worker-writable content.** `CHECK`
  is arbitrary shell syntax executed with `shell: true`; there is no command
  allowlist, environment scrub, read/write-set control or sandbox inside the
  script.
- **No `EXPECT` match as a Sol PASS.** An expected substring or regex overrides
  a non-zero exit status, and stdout/stderr are combined; a Worker-controlled
  program can print the marker while failing
  ([`gate-check.mjs`, lines 120–127](https://github.com/Leonxlnx/unlazy/blob/ed9e8d2b5919698cf2c54bda270d507e10b69617/scripts/gate-check.mjs#L120-L127)).
- **No `ABANDON` as resolved acceptance.** In Orch it is a disclosed
  blocked/unverified outcome requiring Sol action, never a passing gate.
- **No Claude Stop hook.** It does not enforce Codex/DeepSeek Harness, modifies
  local/global Claude settings, and deliberately releases without completion.
- **No Depth Tree adoption.** Orch already owns topology, routing, cost and
  integration authority. A fixed decomposition ritual is unrelated to task
  understanding.

### Candidate-only containment if executable behavior is tested

If the Wave still needs to answer whether the ledger UX catches omissions that
the current GateBundle presentation misses, stage the pinned source under a
local disposable candidate capsule, never under an active skill directory.

Required containment:

1. Verify commit `ed9e8d2...`, tree `7e079f6...`, the MIT notice, and selected
   file SHA-256 hashes before use. For this source epoch:
   - `SKILL.md`: `4a5a82879785f77a5a1b35558ace1f48c21662914abe94167e20a636f6cf25fc`
   - `scripts/gate-check.mjs`: `236afc03c4ee64ba596f2ea658dfe1ae9c85ed7e83c95b804e567de0bc7c5057`
   - `scripts/install-hooks.mjs`: `bfce7572ba7e3869bd98d3837a9b5f873a2da381cb08d8e25c3335d2322d5fe1`
   - `scripts/stop-hook.mjs`: `da0d470cf811375aab3c6eb849030de815b9f019d005ed917c7a2db2c7d0ef25`
2. Do not create an active skill symlink and do not invoke
   `install-hooks.mjs`; prove before and after that no unlazy hook entry was
   installed in project, shared or global Claude settings.
3. Use a disposable no-network, no-credential, least-authority `nono` cell.
   Mount only a synthetic fixture and the pinned candidate source.
4. Gate files and commands are frozen by Sol for the spike. Never execute a
   Worker-authored `CHECK`, even in a later production-looking test.
5. Treat `unlazy` output as diagnostic only. Acceptance and every metric come
   from the external Sol GateBundle, not checked boxes, `EXPECT`, captured tail
   text or `ABANDON`.
6. Remove the candidate capsule after the decision. Do not retain an idle
   installation as future architecture.

## Three spike variants

### A. Adopt ideas only — recommended now

Apply the six semantic rules above to the existing `UnderstandingReceipt` and
Sol verdict. Run the two already planned comparable Pro→Flash holdouts plus the
Luna shadow with the same frozen packet/oracles. Measure:

- initial Worker status × Sol verdict;
- false alignment (`aligned` followed by `rebrief|stop`);
- missing or wrong oracle mappings caught before execution;
- downstream intent mismatch/rework;
- added understanding latency and tokens.

Success means fewer downstream intent mismatches at acceptable added cost. A
checklist-completion count is not a success metric. This option requires no
dependency, hook, new receipt schema or extra store.

### B. Isolated candidate install — only for one unresolved question

Use the containment above for one paired disposable fixture **only if** the
question is specifically whether `unlazy`'s human-readable ledger presentation
finds a missed deliverable beyond the refined receipt. Understanding always
runs first. Compare the same frozen packet and Sol GateBundle with and without
the diagnostic ledger.

Decision:

- `harmful` (unsafe execution pressure, false PASS, confused authority or more
  mismatch) → remove and reject;
- `no-signal` → remove, record reversible `no_change`, revisit only after a new
  concrete omission pattern;
- `promising` → remove the candidate after the spike and authorize two further
  comparable diagnostic holdouts; do not promote it to the default runtime.

### C. Reject — valid immediate decision

Reject installation now if the Wave is about understanding quality rather than
completion-ledger UX. The transferable ideas are small enough to express in the
existing receipt/rubric, while the executable package adds a second
orchestration discipline and a dangerous shell boundary. Record `no_change`
with a revisit trigger: repeated, externally verified completion omissions that
the Sol GateBundle has evidence for but its current presentation fails to keep
visible during a long attempt.

## Recommendation to the Wave plan

Put **A. Adopt ideas only** in the main Wave. Put **B** behind a finite optional
spike trigger, not in bootstrap or activation. Do not put installation,
`GATES.md`, hooks or `gate-check.mjs` on the critical path for Pro→Flash + Luna.

This keeps the strongest `unlazy` result—observable outcomes, complete oracle
coverage and evidence-backed claims—while avoiding its unfitting authority and
runtime assumptions. If the paired fixture produces no unique signal, the
elegant outcome is uninstall plus `no_change`, not another maintained adapter.
