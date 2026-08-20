# DeepSeek Pro → Flash topology proof

**Date:** 2026-08-15
**Verdict:** topology proven; one safety-profile correction applied; promotion
still requires a post-correction counter-probe and a comparable cost/quality arm

## Product result

A DeepSeek Pro coordinator successfully gave one bounded review to a Pro Worker,
and that Worker successfully gave one mechanical check to Flash. All three ran
inside the same secret-free `nono` cell, kept the requested depth, invoked
Ponytail first and produced useful review evidence. This proves availability
and lineage, not that the more complex topology is cheaper or better.

## Exact live evidence

Cell: `~/.dsh/worker-cells/pro-flash-topology-20260815-r1/`

| Role | Durable id | Parent | Depth | Verified header |
|---|---|---|---:|---|
| coordinator | `session-b29ac235-a6c6-4120-87e6-1887a089352c` | root | 0 | `deepseek-official / deepseek-v4-pro / max` |
| Pro Worker | `acd80872-2ef6-4b0f-9ea5-c7d9ba60a77c` | coordinator | 1 | `deepseek-official / deepseek-v4-pro / max` |
| Flash subworker | `30f4211b-dd5e-4a6b-8923-27267f5039bc` | Pro Worker | 2 | `deepseek-official / deepseek-v4-flash / max` |

There were exactly three session files. External inspection found `skill
{"name":"ponytail"}` as the first tool call in all three sessions. The root
made one `subagent` call, the Pro Worker made one `subagent_flash` call, and the
Flash session made no delegation or write call. Source snapshots matched the
primary plugin, patch and runner byte-for-byte before correction. Both output
artifacts are non-empty; the profile validator passed for Sol, Pro and Flash.

## Complete-cost observation

The root wall time was 575.048 seconds. Durable usage totals were 33 model
steps, 49 tool calls, 77,689 input tokens, 888,576 cache-read tokens, 43,623
output tokens and 31,709 reasoning tokens. Flash itself took 52.445 seconds,
four model steps and seven tool calls.

The large cache-read total shows that the stable Harness/system prefix is being
reused rather than paid as fresh input every step. It does not prove monetary
savings: provider billing is not asserted, and the task had no equal
Pro-only control. The 33 steps and 9.6-minute wall time also show why more
Workers must not be started just because capacity exists.

## Accepted learning

The independent Pro review found that the Flash filter denied the three
subagent tools but still exposed `workflow` and `ralph`, while the comment
claimed all delegation paths were gone. External inspection of the Flash
request header confirmed both tools were visible. Sol accepted the cause and
added exactly those two tool names to the deny list for new sessions.

The review also found `wayfinder: benchmark` in the profile registry while the
full Matt audit had already adjudicated `wayfinder` as `no_change`. Sol restored
`no_change`; the nightly queue now revisits it only if the audit's real
tracker-backed-team trigger appears.

These are versioned corrections, not universal prompt rules. Their falsifier is
a fresh Flash header still exposing either delegation tool, or a Harness epoch
where tool names/semantics change. In either case the profile fails closed and
must be repinned or removed.

## Next oracle

Before using Flash on product work, run one narrow new-session counter-probe:

1. Pro Worker starts exact Flash/max at depth two;
2. Flash request header contains neither `workflow` nor `ralph`, nor any
   subagent tool;
3. a depth-three start is rejected by the runtime ceiling;
4. source and credential isolation remain unchanged.

After that, compare Pro-only and Pro→Flash on the same frozen mechanical packet.
Keep the complex topology only if complete cost falls without quality loss.
