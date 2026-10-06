# T3 Code host

Read this when Root runs in T3 Code or a provider's native subagents cannot
call the other provider. T3 hosts Root; the existing Scalens CLI/MCP owns
bounded external Workers. A skill is an instruction, not a new provider route
or a permission grant.

## Select the existing skill

- Claude Code: select `scalens` from the native skill picker. Discovery uses
  the configured Claude home `skills/scalens/SKILL.md` and project
  `.claude/skills`; the normal home is `~/.claude`.
- Codex: the picker may name the plugin skill `scalens:scalens`. T3 obtains
  native `skills/list`; inspect its enabled path rather than assuming a missing
  unqualified name. The normal config is `~/.codex/config.toml`, with a
  configured home taking precedence.
- Keep one canonical skill source and existing native registrations. An
  enabled picker entry does not prove that the live provider loaded it.
  Do not expose internal `orch-worker` globally; packets bind it explicitly.

On the audited host both public registrations already exist. Do not reinstall
them or copy the skill into a T3-specific directory. T3 does not install the
Scalens Codex plugin descriptor as a T3 plugin.

## Cross-provider execution

Freeze the five-point decision frame, normal Work Packet, route, context,
authority and Root-owned checks before either path:

| Root's T3 backend | External Scalens Worker path |
| --- | --- |
| Claude Code | Use the allowed shell and `scalens worker luna` for an exact admitted Codex route. The command name is historical; the manifest determines the model family. Supply its existing packet/context/skills/gate/prompt/schema/digest/receipt arguments. |
| Codex | Use registered MCP `scalens` with `start_claude_job` and `get_claude_job`, or the same Rust bridge through `scalens opus execute --state-dir DIR --request FILE`. |

Consult `scalens help` and the existing route/runner contracts for arguments;
do not invent a generic `run_worker` MCP tool. `scalens route select` only
suggests a route and never qualifies or dispatches it. Root hosting does not
change qualified Worker models, effort, billing, quota, sandbox, frozen paths
or reviewer admission. A T3 provider sign-in is not automatically a valid
native Scalens Worker sign-in. Missing shell/MCP/access requires a named
Context Request, not a different unguarded transport.

For writes, retain the existing managed isolated worktree/cell and its exact
qualification. Preserve request keys and durable receipts across disconnects.
Root independently checks artifacts; `completed` is delivery, not acceptance.
Opus may remain paused even when the T3 picker offers it.

These external jobs appear as shell/tool results. They do not automatically
become T3-owned child threads or sidebar rows. T3's native cross-provider
delegation, where available, is a different runtime and cannot substitute for
Scalens admission or be relabelled a Scalens receipt.

## Check compatibility after changing T3

The [dated audit](../../../../../docs/audits/t3code-cross-provider-compatibility-20261006.md)
separates installed app source, upstream source and tested transport. Do not
infer installed behavior from upstream `main` or a branch name.

1. Read only public skill metadata: name, enabled and canonical path. Check the
   effective provider home when it differs from the ordinary native home.
2. Start a fresh stdio MCP using the registered absolute Rust binary and a
   separate temporary state; `initialize` and `tools/list` need no model.
   `opus_status` is an account probe and is a separate check.
3. Use a public request with `scalens route select`; selection is provider-free.
   Existing E3 fixture jobs can test same-key reconnect without credentials.
   Their simulated result is not live model evidence.
4. Verify live loading separately after a T3/SDK update. In particular, skill
   picker discovery alone cannot prove Claude native settings/custom MCP
   loading. Retain both T3's own MCP and Scalens's registration; a source-level
   option difference is a test hypothesis, not permission to patch the app.

No new provider framework, installer, fallback, auto-wake, Git autopilot or H1
scheduler is needed for the existing external cross-provider path.
