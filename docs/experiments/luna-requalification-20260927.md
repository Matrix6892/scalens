# Read-only Luna requalification on Codex CLI 0.157.1

On 2026-09-27 Moscow time, Root ran the selected `codex-luna-max` route through
`scalens worker luna` with explicit `max` reasoning. The purpose was to check a
real dispatch after the Codex host started offering the narrowing `--disable`
options. The route was already `proven`; this run updates its read-only harness
evidence, not its authority.

## Frozen case and admission

The source contract, packet, assigned Worker skill, schema, prompt, private
expected answers and receipts are under
`~/.codex/state/scalens/luna-requal-20260927/`. The synthetic source is a
separate committed `CONTRACT.md` with source epoch
`988274445b7184a793128d389b8c2930b31127c90ed12ea089a19c88671bbaf5`.
The packet's file SHA-256 is
`505c007b392070f8c4fef4fa34b914bc029877aeb0358a2f801236fb41a8ce08`;
the frozen contract's is
`b61cfe7ffffd3ffbeb545defe3f752b23bdcf4e6507acdebcc16b50502c09b17`.
Root fixed the two expected outcomes in `oracle.json` before dispatch:
case A has 700 available and refuses 800; case B has 5 available and permits
5. The task grants no edits, tools, web access or descendants.

Before dispatch, `scalens quota status` showed Codex weekly `ok` at 15% used
with credits available. `scalens models status` resolved `gpt-6-luna`.
`scalens harness status` observed Codex CLI `0.157.1`, native executable
SHA-256 `27ceb5f9b957b43a519efe4eaa3816a0bffb0a531a2c89af18840c0a3c016a7d`,
with the required capabilities present. The runner rechecked those bytes
before spawning. Its receipt records `exec.disable` and nine
`disable-feature.*` capabilities used; authority-widening options offered by
the CLI were refused.

## Dispatch and Root acceptance

| Attempt | Durable rollout SHA-256 | Result |
| --- | --- | --- |
| First, thread `01a0df93-57f5-7272-92c4-58d964b6c476` | `15e4d5d24640b4d360bd483200096d2c9b5ba2e8d1af50a39b837625fee52fc9` | Attested `gpt-6-luna/max`, but `brief validate-understanding` exited 2: `verification_plan[1]` used a semicolon. Root did not accept this receipt. |
| One same-route correction, thread `01a0df95-ac2c-7c23-9951-61d0606f564a` | `d1ae5ffaaaa34fd9551376163064695101a47c59bc23dbc2506384cc8ecb2a92` | Attested; public receipt validation returned `valid: true`, and Root's frozen answer check passed 2/2. |

The correction kept the packet, contract, skill, schema, route and model
unchanged. It named the public validation failure and asked for one observation
without shell separators. Root checked both predictions and downstream
decisions, indexed receipt mappings, packet/context/prompt hashes, the actual
native executable and rollout hashes, available finite credits and the
unchanged read-only workspace. The accepted receipt records
`sandbox: read-only`, `approval_policy: never`, ChatGPT authentication,
`gpt-6-luna/max`, Codex CLI `0.157.1`, and no model drift. The first dispatch
records `first_observation: true`; the correction records `false`, and
`scalens harness status` is now green for `codex-cli`.

Root initially tried a stricter local assertion requiring both cases inside
the boundary mapping itself. That placement was not part of the pre-dispatch
oracle. Both cases and consumer decisions are in the accepted receipt, and
the standard validator accepts the indexed mapping. `root-judgment.json`
records this Root checker correction rather than attributing it to the Worker.

**Scope:** `codex-luna-max` is requalified for read-only dispatch on this
observed harness. `codex-luna-isolated-write` still needs a fresh
release-bound `WriteQualification` and its own accepted write observation;
this run supplies neither. Credits showed the same finite balance at start
and end of both receipts, but no per-run monetary cost was measured.
