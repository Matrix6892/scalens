# Continue — delegate-to-opus

## Last action

Migrated the verified installed skill into this canonical development
repository, preserved the FUSE/audit evidence, and added reproducible local
bootstrap, validation, and deployment entry points.

## Next action

Run `./scripts/bootstrap.sh`, confirm the migrated baseline is green, then read
the user's next requested change and edit only `src/delegate-to-opus/`.

## Why

The installed `~/.codex/skills/delegate-to-opus` tree remains the live
deployment. This repository is now the source of truth, so a green local
baseline is required before the next change can be attributed correctly.

## Open threads

- Restart `/Applications/ChatGPT.app` after deployment so the persistent MCP
  process loads the new `dist` build.
- `claude.ts`, `index.ts`, and `bridge.test.ts` are large; refactor only around
  a demonstrated cohesive seam with unchanged safety coverage.
- Runtime adaptive evidence remains in `~/.codex/state/delegate-to-opus` and is
  intentionally outside Git.

## Do not

- Do not edit the installed skill as the primary source.
- Do not commit credentials, runtime events/profile data, managed worktrees,
  `node_modules`, or `dist`.
- Do not enable API billing, usage credits, fallback models, direct primary
  workspace writes, Git push, or PR automation.
- Do not treat FUSE as an Opus command or Claude Code fan-out mode.

