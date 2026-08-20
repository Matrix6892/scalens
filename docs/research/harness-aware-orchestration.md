# Harness-aware orchestration: Hermes, Pi, OpenCode и Codex

**Статус:** planning evidence, не compatibility proof
**Срез:** 2026-08-08
**Решение:** [ADR-0023](../adr/0023-optimize-the-model-harness-combination.md)

## 1. Вопрос

Достаточно ли Sol улучшать prompt для Luna или Flash, либо он должен также
выбирать и эволюционно улучшать способ использования самого agent harness:
commands/workflows, skills, tools, subagents, reasoning, sessions, resume,
compaction, context, sandbox и observability? И стоит ли считать Hermes
предпочтительным Flash harness или Pi/OpenCode лучше подходят для Rust-owned
Worker Orchestration?

## 2. Вывод

Harness — отдельная ось эффективности, а не разновидность prompt engineering.
Prompt выбирает слова внутри доступного пространства действий; harness задаёт
само пространство, жизненный цикл и доказательства. Поэтому Sol должен
компилировать один typed Harness Invocation Plan и учиться на outcome точной
комбинации `model × provider route × harness × release × adapter × policy`.

При этом не нужен один универсальный победитель. Текущие факты делают **Pi
равноправным ранним кандидатом для Flash**, а не запасным вариантом после
Hermes: Pi 0.83.0 уже содержит provider `opencode-go`, модель
`deepseek-v4-flash`, reasoning `max`, строгий JSONL RPC и небольшой core.
Hermes даёт намного больше готовых agent-level механизмов, но вместе с ними —
намного большую policy и safety surface. Native OpenCode остаётся третьей
сильной точкой сравнения. Для Luna первым кандидатом остаётся native Codex;
другой harness получает этот route только после отдельного subscription proof.

## 3. Два разных вида знания

| Артефакт | Вопрос | Владелец | Может эволюционировать |
| --- | --- | --- | --- |
| **Harness Capability Manifest** | Что этот exact release действительно умеет и может доказать? | Rust + deterministic probes | Только через новый probe evidence |
| **Harness Invocation Plan** | Какие доказанные native operations нужны этому run? | Sol; Rust валидирует | На каждом run, но только в пределах manifest/authority |
| **Harness Usage Policy** | Когда feature повышает accepted value per total cost? | Sol | Через comparable evidence и promotion gate |
| **Effective Invocation Evidence** | Что реально исполнилось, понизилось или было проигнорировано? | Host Adapter сообщает; Rust фиксирует | Append-only observation |

Нельзя оптимизировать Capability Manifest через GEPA или верить self-report
модели. GEPA позже может предлагать только текст Harness Usage Policy. Нельзя
также максимизировать «процент использования native features»: неиспользованный
workflow может быть лучшим решением для простой задачи.

## 4. Candidate matrix

Оценка ниже различает локально наблюдаемое, документированное и ещё не
проверенное. Звёзды GitHub не используются как критерий.

| Критерий | Hermes Agent 0.20.0 | Pi coding-agent 0.83.0 | OpenCode 1.18.15 | Codex CLI 0.147.0 |
| --- | --- | --- | --- | --- |
| **Structured headless control** | TUI Gateway JSON-RPC, ACP и HTTP/SSE runs; богатый event stream | Строгий stdin/stdout JSONL RPC, JSON events и TypeScript SDK | `run --format json`, headless server и ACP | `exec --json`, output schema; app-server JSON-RPC и MCP server |
| **Commands/workflows** | Catalog/resolve/dispatch для slash commands, background, goal, delegation и других native flows | Commands, prompt templates и extension commands; намеренно нет встроенного plan mode | `--command`, custom commands и agents | CLI/app commands, review, skills/plugins; app-server exposes typed review/turn operations |
| **Skills** | Native skills, preload, quarantine/audit mechanisms; также mutable skill management | Native Agent Skills, exact `--skill`, disable/discovery flags | Native Agent Skills и permissions | Native skills, plugins и per-agent skill config |
| **Subagents** | Built-in `delegate_task`, isolated child context, separate budgets | Намеренно отсутствуют в core; можно добавить extension или оставить Rust scheduler | Native agents/subagents | Native subagents/custom agents with model, effort and sandbox inheritance |
| **Session/resume/compaction** | Persistent sessions, branch/resume, manual and automatic compression, lineage | Persistent JSONL sessions, resume/fork/tree/compact | Persistent sessions, continue/fork and compaction | Resume/fork, durable threads, app-server compact/steer/interrupt |
| **Observability/receipts** | Streaming tool/session/delegation events и capability endpoint | JSON/RPC lifecycle events; library observability is evolving | JSON events and server session/tool surfaces | JSONL items include commands, file changes, MCP, plan and usage; app-server events are richest |
| **Tool/safety authority** | Approval layers and write guards exist, but fallback, auxiliary LLM decisions and mutable mechanisms require outer enforcement | README explicitly says no built-in permission boundary; process inherits launcher authority | Permission system exists, but local user config can be broad and `--auto` is dangerous | Native sandbox/approval modes are explicit; exact properties still require hostile local probes |
| **Flash/OpenCode Go** | Installed OpenCode provider plugin exists; exact live route is not yet proven | Source contains `opencode-go/deepseek-v4-flash` and tests `off/high/max`; auth/billing is unproven locally | Local catalog advertises `opencode-go/deepseek-v4-flash` and `--variant max`; execution is unproven | Not the intended Flash route |
| **Luna/OpenAI subscription** | Local config points to `openai-codex`, Luna and Codex backend, but also contains fallback providers; clean no-fallback execution remains unproven | Source supports OpenAI Codex OAuth and Luna, but not locally installed/proven | Local catalog also advertises Luna, but user explicitly rejects Luna through OpenCode Go | Preferred first candidate; exact subscription/model/sandbox still needs E0 proof |
| **Integration cost** | Lowest time to first rich prototype because installed; highest surface to constrain | Smallest leaf harness and clean RPC; requires install, Rust adapter and outer sandbox | Installed and direct; broader server/config behavior to isolate | Installed, documented programmatic surfaces; model-specific native behavior and config need pinning |
| **Current recommendation** | First-class Flash experiment when native skills/delegation/session features are part of the hypothesis | First-class minimal Flash experiment and likely clean baseline | First-class direct baseline for Flash | First Luna experiment; do not generalize its evidence to another harness |

## 5. What each candidate teaches the product

### Hermes: maximum native leverage, maximum policy surface

Hermes exposes exactly the kind of typed control Sol needs: its gateway lists
commands, resolves and dispatches them, controls sessions, compression,
interrupt, branching, delegation and approvals, and streams tool/lifecycle
events. This is much better than inserting `/command` into Worker prose.

The same richness is the main risk. The agent loop documents provider fallback,
auxiliary models, independent subagent budgets, automatic compression, memory,
mutable skills and agent-level tools. Hermes safety includes useful guards, but
some decisions are heuristic or auxiliary-model-based and therefore are not an
OS boundary. A Worker adapter must disable fallback and policy mutation, pin
the exact toolset, bound every child budget, report compression/session lineage,
and run under the Rust-selected outer sandbox.

Hermes should win only when a specific native mechanism measurably saves Sol
work or improves accepted output. «Больше встроенных возможностей» само по себе
не является выигрышем.

### Pi: deliberately small leaf harness

Pi documents RPC/SDK/JSON modes, exact tool allowlisting, skills, prompt
templates, persistent sessions, resume/fork/tree, and compaction. Its design
principles deliberately omit built-in MCP, subagents, permission popups, plan
mode, todos and background bash. In this product those omissions can reduce
competing orchestration because Rust and Sol already own scheduling, planning,
authority and durable evidence.

Pi is not safe by minimality: its README explicitly states that it runs with
the launcher's filesystem, process, network and credential permissions unless
containerized or sandboxed. Extensions are executable code. The adapter must
therefore load only exact approved resources and place Pi inside the same
Safety Envelope as every other Worker.

The source snapshot already knows OpenCode Go and DeepSeek V4 Flash Max. That
is compatibility evidence worth an early spike, not proof that the user's
current OpenCode Go subscription/auth works through Pi.

### Native OpenCode: direct baseline rather than hidden dependency

The installed CLI exposes `run --format json`, server, ACP, sessions, agents,
commands, model/variant selection, and the exact advertised Flash route. It can
therefore serve as a direct baseline: if Hermes or Pi adds latency and policy
surface without improving accepted value, the extra layer should not win.

The current user-level agent configuration is broad, so a product run cannot
inherit it accidentally. The Host Adapter needs a clean run-owned configuration
and must prove the effective permission/tool/plugin set. `--auto` is never a
substitute for an outer sandbox.

### Native Codex: first Luna harness, not a universal precedent

Current Codex documents non-interactive JSONL events, JSON Schema final output,
explicit sandbox and approval settings, ephemeral or resumable sessions,
skills/plugins, subagents, and a richer app-server protocol. Those are useful
native operations for Luna: for example, a typed output schema is stronger than
asking for JSON in prose, and a fresh/resume choice should be made explicitly.

Codex also permits API-key automation, danger-full-access, user config, rules,
MCP and subagents. The Luna adapter must prove the intended ChatGPT-managed
subscription route, strip paid/fallback paths, pin the effective model and
reasoning, and treat sandbox labels as claims until conformance probes pass.
Evidence from native Codex does not transfer to Pi or OpenCode merely because
the model name is the same.

## 6. Minimal Harness Invocation Plan

MVP needs a typed field inside Worker Brief, not a universal workflow language:

```text
harness_identity
provider_route + exact_model + reasoning
native_operation: plain | allowlisted command/workflow
tool_allowlist + Skill Capsule activation
session_mode: fresh | resume(run-owned lineage) | fork(run-owned lineage)
context_inputs + compaction_mode
subagent_budget
safety_envelope + timeout/liveness policy
required_events_and_receipts
```

The adapter returns the effective values plus `unsupported`, `refused`,
`fallback_attempted`, `silently_degraded`, `compacted`, and lineage events. An
unmappable field fails before model spend; read-only cannot be approximated by
a writable mode. Command IDs come from a Rust allowlist bound to the manifest,
never from model or repository text.

## 7. Early compatibility/economics gate

### Flash comparison

Run the same small frozen corpus through native OpenCode, Pi and Hermes with:

1. the same exact `opencode-go/deepseek-v4-flash` identity and `max` reasoning;
2. the same OpenCode Go account class and a receipt proving no API/fallback
   route;
3. the same Worker Brief, Skill Capsule, repository baseline and outer sandbox;
4. one plain baseline invocation, then only capability-specific paired
   variants whose mechanism is observable;
5. repeated same-configuration runs first, so outcome noise is known;
6. raw events, requested/effective plan, quality, defects, Sol review time,
   latency, quota pressure, machine use and total maintenance cost.

Adopt no global winner. A candidate may be accepted for a task family or native
operation class. A release or adapter change stales the relevant evidence and
re-runs capability probes before a small confirming corpus.

### Luna comparison

Start with native Codex because it is installed and exposes the intended
OpenAI subscription-oriented surface. Pi can become a comparator only if it
independently proves the same approved OpenAI subscription route, exact Luna,
reasoning and sandbox. OpenCode Go is excluded from Luna routing by product
decision even if a catalog advertises Luna.

## 8. Sources and inspected snapshots

- [Pi README and permission boundary](https://github.com/earendil-works/pi/blob/main/README.md), [usage/design principles](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/usage.md), [RPC](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/rpc.md), [skills](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/skills.md), and [sessions](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/sessions.md); inspected at `0524d6897f171d63a79e00946df8ce7f53c605fe`, coding-agent `0.83.0`.
- [Pi OpenCode Go provider](https://github.com/earendil-works/pi/blob/main/packages/ai/src/providers/opencode-go.ts) and [reasoning-level tests](https://github.com/earendil-works/pi/blob/main/packages/ai/test/supports-xhigh.test.ts).
- [Hermes Agent](https://github.com/NousResearch/hermes-agent), especially [programmatic integration](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/developer-guide/programmatic-integration.md), [agent loop](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/developer-guide/agent-loop.md), and [security](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/user-guide/security.md); local version `0.20.0` inspected on 2026-08-08.
- [OpenCode CLI](https://opencode.ai/docs/cli/), [server](https://opencode.ai/docs/server/), [agents](https://opencode.ai/docs/agents/), [skills](https://opencode.ai/docs/skills/), and [permissions](https://opencode.ai/docs/permissions/); local CLI `1.18.15` and local model catalog inspected on 2026-08-08.
- OpenAI Codex manual: [non-interactive mode](https://learn.chatgpt.com/docs/non-interactive-mode.md), [subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents.md), [skills](https://learn.chatgpt.com/docs/build-skills), and [app server](https://learn.chatgpt.com/docs/app-server); local CLI `0.147.0` inspected on 2026-08-08.

Remote source and local catalog inspection establish candidates, not billing,
subscription, sandbox, or real model compatibility. Those remain E0/E1
executable proofs; comparative utility remains E6.

The local Hermes checkout also contains one pre-existing user-owned change in
`plugins/model-providers/opencode-zen/__init__.py`. It was not modified or used
as clean upstream evidence. This is another reason the eventual Flash probe
must attest the effective provider route rather than infer it from installed
source.
