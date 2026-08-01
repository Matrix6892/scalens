# Continue — delegate-to-opus

## Last action

Made this repository the live source as well as the canonical development
source. The stable Codex skill path is a direct symlink to
`src/delegate-to-opus/`; the MCP config keeps using that stable path and
therefore resolves into this repository. Runtime learning history remains
outside Git. The old copied tree plus development-only runtime audits and
stale gates were removed; `events.jsonl`, `profile.json`, and the managed
worktree directory were preserved.

The live activation smoke also passed on 2026-08-01: `opus_status` proved
Claude Code 2.1.220, first-party Claude.ai Max subscription billing, exact
`claude-opus-5`, disabled extra usage, and sufficient quota. A bounded PRODUCE
turn completed with `filesystem:none`, no web or fan-out, effective `high`
effort, Sol-owned deterministic review, and recorded feedback.

## Next action

Read the user's next requested change, edit only `src/delegate-to-opus/`, run
`./scripts/check.sh`, and verify the link with
`./scripts/activate-local.sh --check`.

## Why

There is no copied deployment to drift from Git. A green local baseline plus a
verified active link makes every runtime source change attributable to this
repository; restarting ChatGPT reloads MCP code after a build.

## Open threads

- Restart `/Applications/ChatGPT.app` after MCP source changes so the persistent
  process loads the new `dist` build.
- `claude.ts`, `index.ts`, and `bridge.test.ts` are large; refactor only around
  a demonstrated cohesive seam with unchanged safety coverage.
- Runtime adaptive evidence remains in `~/.codex/state/delegate-to-opus` and is
  intentionally outside Git.

## Do not

- Do not replace the active skill link with a copied tree.
- Do not commit credentials, runtime events/profile data, managed worktrees,
  `node_modules`, or `dist`.
- Do not enable API billing, usage credits, fallback models, direct primary
  workspace writes, Git push, or PR automation.
- Do not treat FUSE as an Opus command or Claude Code fan-out mode.
