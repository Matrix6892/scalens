# Admitted WebSearch native permission · 2026-10-03

The owner explicitly asked to unblock `WebSearch` for the Partner independent
Opus research. Its public-web request advertised the native tool, but
`claude_settings` omitted its native permission allow rule. Claude Code 2.1.288
in `dontAsk` print mode therefore denied four WebSearch operations because no
interactive approval surface exists. Job `8bd96a9d-3593-4b16-8415-2c86dc3ce571`
ended with `claude_permission_denied` after a real invocation. Its observed
model was the latest Opus only; output was retained and rejected, not accepted.

The [shared settings builder](../../apps/session-command-center-preview/src/opus/claude.rs)
now grants bare `WebSearch` only when the request admits public web and is not
`edit_only_v1`. This supplies the permission for an already admitted capability.
It does not alter `dontAsk`, sandbox availability, filesystem scope, shell
network restrictions, WebFetch permissions, model identity or billing guards.
The [tool reference](https://code.claude.com/docs/en/tools-reference#websearch-tool-behavior)
documents that native WebSearch permission rules use the bare tool name.

The regression test
`public_web_search_launch_grants_only_the_admitted_native_tool` examines the
actual launch argv and JSON settings together. Before the fix it failed at
the missing allow rule; afterwards it passed for public web, web-off and
edit-only cases. It also checks unchanged noninteractive mode and sandbox
restrictions. This deterministic evidence does not claim a live search yet.

Baseline `./scripts/check.sh` passed. After the change the complete local Mac
gate passed: **980 tests passed, 1 ignored, 154 unique XML evals**, Clippy,
release build, profile/skill/repository checks and activation check. Release
SHA-256: `f10ef22f3c224169936f8703fb44cfe1354bba43a41ccfeec4967ae8b4d489cc`.
Native permissions, MCP description, skill/playbook and an XML eval were updated.

Existing uncommitted Pro admission changes were preserved. The additional
WebSearch delta and backups are retained separately in the Partner's ignored
runtime under `opus-a-production-20261003/websearch-fix/`; they were not committed
as a combined snapshot of another chat's work. Partner's helper verifies the
new release hash and the actually loaded device/inode before each fresh MCP
call. The older Pro attestation is preserved as history; persistent app handles
are not used for this continuation.

The owner-authorized retry must use a new linked durable key after the known
terminal refusal, a fresh neutral model session, unchanged Opus/high and
filesystem-none/fanout-none boundaries, and a fresh guarded admission. Its brief
continues to forbid WebFetch auxiliary model extraction. Successful delivery
still requires the same permission and all-model identity gates; no earlier
failed output is promoted or reused.

## Live verification and distinct identity refusal · 19:30 Moscow

Partner job `1aae1911-2f20-40c2-9e9e-47e19708e317` verified the permission fix:
19 native WebSearch calls returned 19 results, zero tool errors and zero
permission denials. No WebFetch, Bash or extra-agent calls were observed.
All assistant records named Opus5.5, but final modelUsage also named Haiku4.5
with 23 webSearchRequests. The all-model guard correctly rejected the result
as `model_mismatch`; it is not accepted research or frontend delivery.

Avoiding WebFetch alone does not preserve an Opus-only public-web turn. The
exact internal search algorithm was not observed. Keep native permission and
all guards; do not whitelist an auxiliary family or retry an unchanged route.
Full evidence, learning and rejected feedback are retained in the Partner
runtime. Its existing automation is paused for the identity incident, with no
additional model call. The reported USD1.1523064 is list-price arithmetic,
not an observed charge or the task's share of subscription quota.
