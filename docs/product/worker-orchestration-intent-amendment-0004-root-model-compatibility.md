# Intent Amendment 0004 — Root model compatibility

> Current-scope annotation, 2026-09-09: this amendment preserves Root identity
> and legacy field compatibility. Its September 5 Worker-selection statement
> is historical; [the accepted Scalens wave](scalens-wave-20260909.md) now assigns
> Opus/high or consequential xhigh, with qualified cheap routes for simple work.
> Consult the active manifest and [handoff](../../continue.md) for eligibility.
>
> Current-scope annotation, 2026-09-22 (user decision): the current Root is
> GPT-6 Astra (`gpt-6-astra`) in the Codex host, or Claude Opus 5.5
> (`claude-opus-5-5`) when the user runs Root in Claude Code. Sol below is
> historical. The rest of this contract applies unchanged to Opus 5.5 as Root:
> legacy `sol*` fields stay as written, and an Opus 5.5 Worker is still a
> Worker because the host assignment, not the model, decides who is Root.

**Status:** accepted for the model compatibility scope explicitly requested below.
**Date:** 2026-09-05
**External authority:** Product Owner message in the current repository task:
«Плюс сделать совместим с Астрой как оркестратором».
**Scope:** prospective root-role compatibility; all other accepted v4 product
requirements and current P00/H1 implementation boundaries remain in force.

## Observable result

The user can run Orch from either GPT-5.6 Sol (`gpt-5.6-sol`) or GPT-6 Astra
(`gpt-6-astra`) in the host. The selected model is **Root**, the one root
orchestrator, planner, verifier, integrator, policy owner and final acceptance
authority for that task. Astra can prepare work, review evidence and accept or
reject a result without pretending to be Sol or requesting a second Sol review.
This permission adds no automatic model switch or second final authority.

The host's selected model identifies Root. Record its exact identity in the
task's authority/evidence when preparing a new packet. Delegated Workers and
Critics retain their bounded roles even if they happen to use a supported root
model. A model name inside Worker output is never an authority grant.

## Compatibility contract

- This amendment prospectively supersedes only the Sol-exclusive model binding
  in Product Alignment v4, IA-0001–0003, ADRs and their derived specifications.
  Their authority separation, budgets, quality gates and evidence rules apply
  to Root. Historical Sol decisions, canaries and receipts keep their identity.
- Current instructions use Root for the role. In older contracts, `Sol-owned`,
  `Sol-only` and similar role language mean the selected Root prospectively.
  They never reattribute an old observation to Astra.
- Existing wire/storage identifiers remain unchanged: `sol`, `sol_verdict`,
  `sol_adjudications`, `sol_acceptance`, `sol_review`, `sol_review_s`,
  `sol-opus-fuse`, `SOL_ONLY` and the legacy profile recommendation
  `prefer_sol_unless_independent_view_is_valuable`. These name role slots or
  routing outcomes, not an enforced model identity. Learning `activated_by`,
  `activation_owner`, `routing_owner`, `promotion_owner` and P00 plan `owner`
  keep their schema-required literal `"sol"` as a legacy Root role marker;
  record the actual model/actor separately in task evidence, not in that literal.
  For new P00 review input,
  `sol` holds the actual Root actor ID, distinct from Worker and Critic;
  each finding's `adjudicated_by` must match that ID.
- Existing MCP arguments, five production tools, receipt schemas and stored
  hashes remain compatible. Root's model is selected in the host, not through
  an invented MCP argument. The Opus specialist still uses exact
  `claude-opus-5`, Claude.ai Max and existing sandbox/quota guards.
- Worker selection remains Luna/max, Flash/max and public-only Muse/xhigh.
  Astra root support does not qualify Astra as a Worker route or promote any
  learning, provider, harness or cost evidence.

## Evidence and limits

Deterministic checks exercise the emitted Opus system prompt, production MCP
tool descriptions and P00 adjudication with both root identities, including
rejection of a mismatched adjudicator and Worker/self-acceptance. These checks
prove compatibility of the current host/skill protocol and local contracts.

The current MCP server does not attest the caller's model: authority remains
the documented single-user host/skill boundary. Do not describe this amendment
as cryptographic model authentication, an Astra live-provider qualification or
proof that Astra and Sol have equal quality/cost. Durable H00 jobs, H1,
remote Git/deploy effects and automatic policy promotion gain no authority.

To retire a root model prospectively, amend this policy and the current skills
and prompts together; retain old receipt bytes and their original authorship.
