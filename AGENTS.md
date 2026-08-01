# Delegate to Opus — development entry point

This repository is the canonical development source for the local
`delegate-to-opus` skill and its subscription-only MCP bridge.

## Start here

1. Read `continue.md` for the current handoff.
2. Read `src/delegate-to-opus/SKILL.md` for the runtime contract.
3. Read only the directly relevant file under
   `src/delegate-to-opus/references/`; start with
   `orchestration-router.md` for collaboration changes and
   `claude-code-playbook.md` for Claude Code execution changes.
4. Read `docs/DEVELOPMENT.md` before changing architecture, billing guards,
   adaptive learning, deployment, or the MCP surface.
5. Run `git status --short` and `./scripts/check.sh` before editing.

## Source and deployment

- Canonical source: `src/delegate-to-opus/`
- Installed deployment: `/Users/mshkurat/.codex/skills/delegate-to-opus/`
- Runtime state: `/Users/mshkurat/.codex/state/delegate-to-opus/`
- MCP configuration: `/Users/mshkurat/.codex/config.toml`, server name
  `opus_subscription`

Edit only the canonical source. Never treat the installed deployment or
runtime state as source code. Deploy intentionally with
`./scripts/deploy-local.sh --apply`, then restart the canonical
`/Applications/ChatGPT.app` so its existing MCP process reloads the build.

Do not commit runtime telemetry (`events.jsonl`, `profile.json`), credentials,
OAuth material, worktrees, `node_modules`, or generated `dist` files.

## Non-negotiable invariants

- GPT-5.6 Sol remains the sole orchestrator, verifier, integrator, FUSE
  reducer, and final authority.
- Claude access is Claude.ai Max subscription only, exact
  `claude-opus-5`, with no API billing, fallback provider, or usage credits.
- Unknown billing, model, quota, credential, or sandbox state fails closed.
- Opus never edits the primary workspace. Writes require a bridge-owned
  isolated worktree; merge, push, PR creation, and cleanup are never automatic.
- Public web, fan-out, slash workflows, effort, and filesystem access remain
  bounded by the existing allowlists and quota thresholds.
- Learning may improve routing and prompts only after comparable evidence; it
  must never weaken a safety invariant.

## Change discipline

- Preserve backward compatibility unless a concrete enforcement gap requires
  an interface change.
- Keep collaboration semantics separate from validation and Claude execution.
- Update `SKILL.md`, relevant references, MCP descriptions, and evals together
  when behavior changes.
- Add deterministic tests for every enforceable invariant. Do not substitute
  model self-review for tests, hashes, lint, type checks, or source checks.
- Use a frozen Sol-owned rubric for prose/design changes and a gate outside the
  Opus worktree for objective code changes.
- Record live Opus feedback only after Sol independently reviews the result.
- Keep `continue.md` current before handing the repository to another agent.

## Validation

Run:

```bash
./scripts/bootstrap.sh   # first checkout or dependency change
./scripts/check.sh       # normal full gate
./scripts/deploy-local.sh           # dry-run deployment diff
./scripts/deploy-local.sh --apply   # explicit local installation
```

The full gate must finish green before claiming completion.

