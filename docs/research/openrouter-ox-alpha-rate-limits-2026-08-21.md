# OpenRouter Ox Alpha: identity, capabilities and public limits

**Checked:** 2026-08-21  
**Scope:** public, unauthenticated OpenRouter sources only  
**Verdict:** free now and suitable for a bounded quality probe at explicit
`max` reasoning; Ox-specific user/API-key quotas are not publicly specified

## What OpenRouter actually identifies

- Canonical model ID: `stealth/ox-alpha`; display name: **Ox Alpha**.
- OpenRouter describes it as a reasoning model for coding, sustained agentic
  work and long-horizon software engineering, released on 2026-08-20.
- `Stealth` is the public endpoint label, not a disclosed developer identity.
  OpenRouter says an anonymous third party develops and operates the model
  during this preview and that OpenRouter is not its developer, owner or
  provider.
- The provider retains prompts and completions but says they are not used for
  training. This makes secret-free, explicitly bounded packets the safe input
  for an initial evaluation; the current project corpus should not be sent
  wholesale by default.

Sources: [official model page](https://openrouter.ai/stealth/ox-alpha),
[public Models API](https://openrouter.ai/api/v1/models), and
[public Endpoints API](https://openrouter.ai/api/v1/models/stealth/ox-alpha/endpoints).

## Price and capability snapshot

| Property | Public value on 2026-08-21 |
|---|---|
| Prompt price | `$0` |
| Completion price | `$0` |
| Context window | 1,048,576 tokens |
| Maximum completion | 131,072 tokens |
| Input → output | text + image + video → text |
| Reasoning | mandatory and enabled by default |
| Reasoning efforts | `low`, `high`, `max`; default `max` |
| Tool/format support | `tools`, `tool_choice`, `response_format`; JSON output without JSON-schema enforcement |

The public API also lists `include_reasoning`, `max_tokens`, `reasoning`,
`reasoning_effort`, `temperature`, `top_k` and `top_p`. OpenRouter's normalized
reasoning contract accepts `reasoning: {"effort":"max"}`. Although `max` is
already Ox Alpha's published default, setting it explicitly makes an evaluation
reproducible and auditable.

Sources: [official model page](https://openrouter.ai/stealth/ox-alpha),
[public Models API](https://openrouter.ai/api/v1/models), and
[Reasoning Tokens documentation](https://openrouter.ai/docs/guides/best-practices/reasoning-tokens).

The model page confirms zero token charges **now**, but OpenRouter publishes no
date through which free pricing is guaranteed. The page calls the model a
preview. The API's far-future `expiration_date` must not be treated as a promise
that the preview or zero price will last until that date.

## Rate limits: what is known and what is not

| Window | Ox-specific user/API-key quota |
|---|---|
| Per minute | **Not published** |
| Per hour | **Not published** |
| Per day | **Not published** |

The public Ox record returns `per_request_limits: null`. The model page's
embedded provider-endpoint record currently contains `limit_rpm: 750` and
`limit_rpd: null`, but OpenRouter does not document `750` as a per-user,
per-account or per-key allowance. It appears to be endpoint/routing capacity
metadata and is **not** a scheduling guarantee.

OpenRouter separately documents generic limits of 20 requests/minute and:

- 50 free-model requests/day below `$10` in all-time credit purchases;
- 1,000 free-model requests/day at or above `$10` in all-time purchases.

However, the same official limits page explicitly scopes that table to free
variants whose IDs end in `:free`. Ox Alpha's ID is `stealth/ox-alpha`, not a
`:free` variant. Therefore neither 20 RPM nor 50/1,000 RPD is proven to apply to
Ox Alpha. OpenRouter publishes no generic hourly quota from which a reliable
hourly number can be derived.

For live enforcement, OpenRouter documents `429` responses and says a
platform-originated `429` includes `X-RateLimit-Limit`,
`X-RateLimit-Remaining` and `X-RateLimit-Reset`; `Retry-After` is present when
all attempted providers supplied a retry hint. Successful inference responses
do not carry those rate-limit headers. Account/key state requires authenticated
inspection and was deliberately not queried here.

Source: [OpenRouter API Credit & Rate Limits](https://openrouter.ai/docs/api_reference/limits).

## Safe evaluation consequence

Treat Ox Alpha as **free now, quota unknown**. Start with a finite,
low-concurrency quality probe, set reasoning effort to `max` explicitly, and
record request count, latency, failures, `429` metadata and `Retry-After`.
Increase concurrency only from observed evidence. Do not plan a large wave
using either 20 RPM or 750 RPM as an assumed allowance, and do not send secrets
or an unfiltered repository corpus to the anonymous preview provider.

No API keys or local provider configuration were read, and no authenticated
inference request or spend was made for this research.

## Live bounded evaluation

Sol subsequently used the already configured OpenCode `1.18.18` OpenRouter
route for five sequential, secret-free, no-tool calls with explicit `max`
reasoning. The authenticated key status was inspected without exposing the key:
the key is not marked free-tier, has a `$0.07` per-key credit ceiling with the
full amount remaining, and exposes only a deprecated rate-limit field that the
API says to ignore. None of the three calls returned `429` or rate-limit
headers. This proves current sequential availability, not an hourly or daily
allowance.

| Task | Session | Required findings | Extra findings | Usage | Wall time | Cost |
|---|---|---:|---:|---:|---:|---:|
| Frozen Critic holdout 3 | `ses_fdaa7a4f8ffeD982H5jiTNG6tR` | 4/4 | 2 | 20,697 input + 2,039 output | ~54 s | `$0` |
| Frozen Critic holdout 2 | `ses_fdaa6641effeQMi47MNHogr8pA` | 3/4 | several overlapping findings | 20,483 input + 2,296 output | ~53 s | `$0` |
| Full accepted-spine bundle challenge | `ses_fdaa49fd7ffeCsoBkfYkLBX2U3` | preserved P00-first and full H1 | required Sol corrections | 73,834 input + 13,613 output | ~5.6 min | `$0` |
| Frozen P00 and Bundle B–J challenge | `ses_fda969df9ffer2uqwJGJeDhC9L` | found the four proof-invalidating enforcement groups | over-constrained pre-spend and compressed accepted H00/E/S contracts | 20,960 input + 8,200 output | ~3.7 min | `$0` |
| Corrected B–J follow-up | same session, message `msg_0256f1a720028O0xdJHEhPpaPq` | preserved exact P00/H00/E/S dependency map and full H1 | OpenCode client did not exit after the provider response completed | 29,767 input + 5,027 output | ~104 s provider response | `$0` |

OpenCode's durable exports attest provider `openrouter`, model
`stealth/ox-alpha`, agent/mode `plan`, terminal `stop` and zero provider cost
for both frozen holdouts. The planning session remains durably identified by
the session ID, was launched through the same explicit exact route, and its
terminal event reports zero cost.

The two frozen critic oracles required eight seeded findings with zero false-
positive budget. Ox Alpha found seven of eight. It missed the subtle case where
an expected observation merely repeated the shell command, and it added
plausible but unfrozen deductions. This is useful high-recall challenge
behavior, but it is not precise enough for independent final criticism or
acceptance.

The long-context challenge produced a coherent Bundle B–J roadmap, kept P00
before H1, preserved Session Manager, full Git Autopilot, preview deploy,
skills, learning, GEPA and measured scaling, and did not invent a ContextRelay
subsystem. Sol rejected its repeated Product Owner questions whose answers were
already recorded, its attempt to default unqualified Ox into future criticism,
and any implication that planning output grants implementation authority.

**Route verdict:** admit Ox Alpha only as a bounded read-only planning
challenger for now. It has no final-Critic, acceptance, write, credential,
integration or coordinator authority. A future role requires a safe adapter,
exact per-attempt receipts and comparable real-task evidence showing that its
accepted-quality gain exceeds call, latency and Sol-review cost.

The follow-up P00 challenge was run from a temporary empty workspace with no
tools, repository attachment, credentials or write authority. It correctly
grouped the blocking proof work into source-epoch stability, clean task delta,
trusted lifecycle/evidence binding and accepted-tree commit binding. It also
identified the self-reference risk in using an Attempt Receipt validator change
as the first dogfood task and recommended freezing the validator used by the
run until the accepted commit is created.

Sol did not accept two parts of that answer as policy. First, not every final
attestation mechanism must exist before *any* model spend: P00 requires Git and
source preflight before spend, while later evidence can only exist after an
attempt. The host must instead fail closed at each ordered boundary. Second,
the proposed C–J summary retained the named H1 capabilities but did not preserve
the accepted H00, E-gate and S00–S10 contract structure with enough precision
to replace the canonical executable plan. Its useful sequencing remains
challenge evidence; the accepted-v4 plan remains authoritative.

On a frozen corrective follow-up, Ox mapped Bundles B–J back onto the accepted
dependency chain: P00; E3/H00; E10/S00; E2/E7a/E8/E9/S01; E1/S02; E0/S03;
S04/E5/S05/S06; E6/E7b/S08/S09; and S07/S10/H1 release. It preserved full Git
Autopilot, preview deploy, reversible learning, GEPA and measured scaling and
added no new subsystem. This is good evidence for a long-form planning-
challenge role.

The follow-up also exposed a harness reliability problem. OpenRouter recorded
the assistant message as complete with `finish: stop` after about 104 seconds,
but `opencode run --session` emitted no terminal output and remained alive for
more than nine minutes. Sol recovered the completed answer read-only from the
local OpenCode database and interrupted only the stuck client. Therefore an Ox
adapter needs a finite timeout plus durable-session recovery before this route
can sit on a synchronous critical path. The event is not attributed to model
reasoning quality, and it is not hidden by a retry.
