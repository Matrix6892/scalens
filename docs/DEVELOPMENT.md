# Development guide

## Purpose

`delegate-to-opus` lets GPT-5.6 Sol use exact Claude Opus 5 as a bounded
specialist through the user's Claude.ai Max subscription. Sol retains planning,
validation, integration, FUSE, and final authority. The bridge exists to make
that collaboration useful without opening an API billing or workspace escape
path.

## Repository layout

```text
src/delegate-to-opus/                 canonical installable skill
  SKILL.md                            compact runtime contract
  agents/openai.yaml                  Codex UI metadata
  references/                        progressive-disclosure guidance and evals
  scripts/mcp-server/                TypeScript MCP bridge and tests
docs/audits/                          frozen design inputs, FUSE, verification
scripts/                              bootstrap, validation, local activation
continue.md                           current cross-session handoff
```

`~/.codex/skills/delegate-to-opus` is a stable symlink directly to the
canonical source above, not a second source tree. The MCP config can keep using
that stable path while its entry point resolves into this repository. Personal
feedback and lifecycle data stay under `~/.codex/state/delegate-to-opus` and
are deliberately not versioned.

## Runtime flow

1. Sol reads the skill router and selects `SOL_ONLY` or one Opus pass:
   `PRODUCE`, candidate-visible `CHALLENGE`, or blind `INDEPENDENT`.
2. Sol selects validation independently: deterministic gate, frozen rubric, or
   source verification.
3. The bridge proves current Claude.ai Max subscription routing, disabled extra
   usage, quota reserve, and exact model availability.
4. The bridge chooses only allowlisted Claude Code features and enforces the
   filesystem, web, fan-out, model, environment, and timeout boundaries.
5. Sol validates the result. `FUSE` is a Sol reducer over substantive
   independent inputs, never a Claude workflow or fan-out alias.
6. Sol records compact outcome evidence; raw prompts and answers are not stored
   in the adaptive profile.

## Important current decisions

- Stable pass tags are `opus-produce`, `opus-challenge`, and
  `independent-opinion`; `sol-opus-fuse` is valid only with the independent
  pass.
- The MCP schema intentionally has no collaboration enum or typed candidate
  field. Free-form `task/context` prevents those fields from proving
  independence, so stable tags plus runtime contradiction checks provide the
  useful enforcement without false assurance or a compatibility break.
- Generic collaboration and execution tags remain telemetry but are removed
  when selecting domain-specific adaptive prompt notes. This prevents unrelated
  history from contaminating a new task.
- Claude Code may omit inactive quota bars from `/usage`; the official usage
  endpoint remains mandatory, and explicit null utilization normalizes to zero.
  Missing or malformed endpoint evidence still blocks the call.
- Large source files are a known maintainability pressure, not an automatic
  refactor target. Split only around a proven cohesive seam and preserve the
  complete immutable gate.

The design record is in `docs/audits/mode-fuse-20260727/`. Read, in order:

1. `rubric.md`
2. `sol-provisional.md`
3. `opus-independent.md`
4. `fusion.md`
5. `verification.md`

## Development workflow

For a fresh checkout:

```bash
./scripts/bootstrap.sh
```

For every change:

1. Establish a green baseline with `./scripts/check.sh`.
2. Edit `src/delegate-to-opus/`, not the stable symlink path.
3. Keep documentation, runtime descriptions, telemetry, and eval expectations
   aligned.
4. Run `./scripts/check.sh` again.
5. Confirm `./scripts/activate-local.sh --check` reports the canonical source.
6. Restart `/Applications/ChatGPT.app` before a live MCP smoke test whenever
   MCP source or dependencies changed.

`check.sh` runs TypeScript build/tests, `npm audit`, skill validation, and XML
validation. The current migrated baseline is 27 passing tests, 42 unique evals,
and zero npm audit vulnerabilities.

## Live testing

Use only the `opus_subscription` MCP tools. Never call `claude` directly and
never add an Anthropic API key to make a test pass. A live test must show
`billing_mode: claude.ai_subscription`, only `claude-opus-5`, disabled extra
usage, and no unexpected web, subagent, or permission activity.

Read-only Claude can sometimes choose an unnecessary operation outside policy.
Treat `claude_permission_denied` as successful containment: narrow the task or
switch to `filesystem_access: none` with supplied context. Never weaken the
sandbox.

## Activation contract

`activate-local.sh --check` validates the repository and proves that the stable
Codex skill path resolves to the canonical source. With `--apply`, it:

- reruns the full project gate;
- requires the generated MCP entry point to exist;
- creates one direct symlink only when the target path is absent;
- refuses broken links, links to another source, copied directories, and all
  other occupied targets;
- leaves runtime state and managed worktrees untouched.

There is intentionally no file synchronization step. Run `bootstrap.sh` after
a fresh checkout or dependency change, and `check.sh` after every edit. The
skill instructions are visible through the link on the next task; the
persistent MCP process keeps its loaded JavaScript until ChatGPT is restarted.

The existing MCP config points to:

```text
/Users/mshkurat/.codex/skills/delegate-to-opus/scripts/mcp-server/dist/index.js
```

Do not point it at a temporary worktree or generated audit copy.
