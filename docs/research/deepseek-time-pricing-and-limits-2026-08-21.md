# DeepSeek API: time pricing and published limits

**Checked:** 2026-08-21  
**Scope:** official DeepSeek public documentation only; no authenticated API
calls or spend  
**Scheduling consequence:** prefer DeepSeek waves during Moscow off-peak
windows; the public contract is concurrency-based, not an RPM/RPD allowance

## Price windows

DeepSeek says the V4 prices below took effect at **16:00 UTC on 2026-08-16**.
Off-peak costs half the peak price. Peak hours are **01:00–04:00 UTC** and
**06:00–10:00 UTC**; every other hour is off-peak.

Moscow is UTC+3 on 2026-08-21, so the recurring schedule is:

| Price band | UTC | Moscow (MSK) |
|---|---|---|
| Peak | 01:00–04:00; 06:00–10:00 | 04:00–07:00; 09:00–13:00 |
| Off-peak | all other hours | 00:00–04:00; 07:00–09:00; 13:00–24:00 |

The intervals above use half-open scheduling boundaries: a job should not be
placed exactly on a price transition. DeepSeek does not publish whether a
long request is priced by submission, inference start, token-generation time
or completion, so an Orch scheduler needs a guard band and observed billing
evidence rather than assuming that crossing a boundary is harmless.

Sources: [Models & Pricing](https://api-docs.deepseek.com/quick_start/pricing)
and the [V4-Pro GA pricing announcement](https://api-docs.deepseek.com/news/news260813).

## Current model prices

All prices are USD per 1 million tokens.

| Model | Band | Input, cache hit | Input, cache miss | Output |
|---|---|---:|---:|---:|
| `deepseek-v4-flash` | Off-peak | $0.007 | $0.22 | $0.66 |
| `deepseek-v4-flash` | Peak | $0.014 | $0.44 | $1.32 |
| `deepseek-v4-pro` | Off-peak | $0.022 | $0.66 | $1.98 |
| `deepseek-v4-pro` | Peak | $0.044 | $1.32 | $3.96 |
| `deepseek-v4-flash-vision-exp` | Off-peak | $0.007 | $0.22 | $0.66 |
| `deepseek-v4-flash-vision-exp` | Peak | $0.014 | $0.44 | $1.32 |

The official page currently maps these IDs to
`DeepSeek-V4-Flash-0731`, `DeepSeek-V4-Pro-0813` and
`DeepSeek-V4-Flash-Vision-Exp`. DeepSeek reserves the right to change prices,
so the pricing page must be rechecked before a large wave. Billing is actual
input/output tokens, and granted balance is consumed before topped-up balance.

Thinking is enabled by default at `high`. Both Pro and Flash accept
`low | high | max`; requests for `medium` or `xhigh` are mapped to `high`.
DeepSeek publishes token prices, not a separate reasoning-effort multiplier,
so the economic effect of `max` is the actual token/latency/result evidence it
produces.

Sources: [Models & Pricing](https://api-docs.deepseek.com/quick_start/pricing),
[Thinking Mode](https://api-docs.deepseek.com/guides/thinking_mode), and
[Token & Token Usage](https://api-docs.deepseek.com/quick_start/token_usage).

## Cache facts relevant to waves

Context caching is enabled by default. Repeated, fully matching prefix units
can receive the cache-hit input price, and responses report
`prompt_cache_hit_tokens` and `prompt_cache_miss_tokens`. Therefore a wave can
reuse a stable frozen prefix, but cache savings are evidence, not an oracle:

- matching is based on complete persisted prefix units;
- construction takes seconds;
- hits are best-effort and not guaranteed;
- unused cache is normally cleared within hours to days;
- `user_id` isolates KV cache, so changing it can prevent intended reuse.

Source: [Context Caching](https://api-docs.deepseek.com/guides/kv_cache).

## Published capacity and failure semantics

DeepSeek publishes **concurrent-connection limits per account**, not a public
requests-per-minute, requests-per-hour, requests-per-day or tokens-per-minute
quota:

| Model | Published concurrent requests per account |
|---|---:|
| `deepseek-v4-pro` | 500 |
| `deepseek-v4-flash` | 2,500 |
| `deepseek-v4-flash-vision-exp` | 2,500 |

A request occupies one slot from send until the response completes. The limit
is shared by all API keys on the account. Regular-account `user_id` values do
not create additional capacity. Exceeding concurrency returns HTTP `429`.
DeepSeek says capacity expansion can be requested without an extra expansion
fee, but it does not promise approval or timing.

The error guide also describes `429` as requests being sent too quickly and
advises pacing; it publishes no numeric RPM/RPH/RPD threshold and no official
retry/reset header contract. `503` means server overload and should not be
misclassified as an account quota. While waiting, non-streaming calls can emit
empty lines and streaming calls SSE keep-alive comments. If inference has not
started within 10 minutes, the server closes the connection.

Sources: [Rate Limit & Isolation](https://api-docs.deepseek.com/quick_start/rate_limit)
and [Error Codes](https://api-docs.deepseek.com/quick_start/error_codes).

## What is not published

- No DeepSeek RPM, RPH, RPD or tokens-per-minute/day allowance.
- No documented hourly or daily spend cap.
- No promise that the published concurrency is a latency or availability SLA.
- No public rule assigning a long boundary-crossing call to peak/off-peak.
- No guaranteed cache-hit rate or fixed cache lifetime.
- No documented `429` reset time or `Retry-After` guarantee.

The [official status dashboard](https://status.deepseek.com/) is an incident
signal, not a quota contract. It was unreachable from this research runner due
to TLS connection timeouts, so this note makes no claim about live service
health on 2026-08-21.

## Minimal routing rule for Orch

Schedule discretionary Pro/Flash work inside the MSK off-peak windows and
prefer another qualified route during peak when it preserves the same quality
and costs less. Keep the route decision reversible: record request start/end,
model and effort, input/output/cache-hit tokens, cost, `429`/`503`, retries and
accepted outcome. Start at low concurrency and raise it only from observed
evidence; the large published concurrency ceilings are not a reason to fan out.

