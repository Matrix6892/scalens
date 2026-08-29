# OpenCode Zen: Muse Spark 1.2 Contributor Free

**Checked:** 2026-08-29
**Verdict:** exact route and `xhigh` work locally, but the route is safe only
for explicitly public, non-sensitive material; its zero price is temporary.

## Exact route

| Property | Verified value |
|---|---|
| OpenCode model target | `opencode/muse-spark-1.2-contributor-free` |
| Provider | OpenCode Zen (`opencode`) |
| Base API | `https://opencode.ai/zen/v1` |
| Model endpoint | `POST https://opencode.ai/zen/v1/responses` |
| Reasoning variants | `minimal`, `low`, `medium`, `high`, `xhigh` |
| Maximum catalog variant | `xhigh` (`max` is not listed for this model) |

OpenCode documents the `opencode/<model-id>` naming rule and lists the exact
Muse endpoint. Its declared Models.dev catalog supplies the model-specific
reasoning values and provider base API.

Sources: [OpenCode Zen endpoints](https://opencode.ai/docs/zen/#endpoints),
[OpenCode source for the Muse endpoint](https://github.com/anomalyco/opencode/blob/dc4449df0d52199704ea4989a5a993ebbc605612/packages/web/src/content/docs/zen.mdx#L125-L129),
[Models.dev provider record](https://github.com/anomalyco/models.dev/blob/d630ca6b89d219c2549afac3b82669df10cf4304/providers/opencode/provider.toml#L1-L12), and
[model record](https://github.com/anomalyco/models.dev/blob/d630ca6b89d219c2549afac3b82669df10cf4304/providers/opencode/models/muse-spark-1.2-contributor-free.toml#L1-L10).

## Current price

OpenCode currently publishes these prices per 1 million tokens:

| Input | Output | Cached read | Cached write |
|---:|---:|---:|---:|
| Free | Free | Free | `-` (not published as a priced capability) |

The same official page says Muse Contributor Free is available only for a
limited time. Therefore `$0` is a dated observation, not a durable routing
promise; qualification should recheck price before a material wave.

Sources: [OpenCode Zen pricing](https://opencode.ai/docs/zen/#pricing) and
[pricing source](https://github.com/anomalyco/opencode/blob/dc4449df0d52199704ea4989a5a993ebbc605612/packages/web/src/content/docs/zen.mdx#L143-L155).

## Data-use consequence

OpenCode explicitly says this Contributor Free route exchanges discounted
pricing for permission to use **prompts and completions to train future Meta
models**. This model is an exception to Zen's general zero-retention and
no-training statement; all Zen models are hosted in the United States.

Source: [OpenCode Zen privacy](https://opencode.ai/docs/zen/#privacy) and
[privacy source](https://github.com/anomalyco/opencode/blob/dc4449df0d52199704ea4989a5a993ebbc605612/packages/web/src/content/docs/zen.mdx#L292-L304).

The safe policy is `public_only`, with fail-closed behavior:

- the packet must explicitly declare public data;
- the isolated context may contain only already-public, non-sensitive inputs;
- unknown, private or confidential classification must select another route;
- credentials, personal or customer data, private code, internal documents,
  unpublished plans and contract-limited material must never enter the packet;
- public repositories still require a secret check before their contents are
  exposed, because public location does not prove every file is safe;
- tool output is part of the submitted prompt, so tools must not expose private
  local state to this worker.

## Local exact evidence

OpenCode CLI `1.18.23` session `ses_fb10be54affesJirRT4wA5kZAa` records
provider `opencode`, model `muse-spark-1.2-contributor-free`, variant `xhigh`,
terminal output, and total cost `0`. The session used reasoning tokens and
cache reads. This proves that the exact route worked on this host; it does not
prove future availability, future price, an availability guarantee, or the
HTTP-level semantics of every reasoning option.

Evidence was read from the local OpenCode SQLite session and message records;
no prompt or credential content is reproduced here.
