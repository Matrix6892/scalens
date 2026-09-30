# Сверка текущих возможностей и документации

Дата: 2026-09-30. Область: действующие настройки, допуски, изоляция,
документация и Git-поставка после maintenance/adaptation и response-only receipts.
Полный платформенный аудит и новые вызовы моделей в эту сверку не входят.

## Исправленный дрейф

| Утверждение до сверки | Проверенный источник и исправление |
| --- | --- |
| Dispatch Codex использует bundled model catalog | `worker/luna.rs::codex_catalog` обновляет `codex debug models`; bundled остаётся для offline diagnosis. Исправлен DEVELOPMENT |
| Default independent-review route уже proven | Manifest и selector выбирают `codex-luna-review-max`, declared_unproven. Proven `codex-luna-max` обслуживает simple_checked. README, AGENTS, skill и DEVELOPMENT различают рекомендацию и допуск |
| Opus auto не учитывает длину задания | `opus/policy.rs::resolve_effort` использует task/context size, hints, критерии, workflow/fanout и profile. Исправлен playbook; exact prepared effort сохранён |
| Исторические точные модели выглядят как текущие | Current README использует семейства и ссылки на qualification evidence; dated Fable ID явно отмечен историческим, текущий запуск использует family alias |
| S04 снова требует уже выполненный ранний отказ | Критерий теперь относится к другим непокрытым отказам; принятый response-only путь не считается всем S04 |
| Внутренний Worker конкурирует с Scalens в `$sca` | Локальная отдельная регистрация включала Worker несмотря на implicit=false. Через `skills/config/write` он отключён; повторный `skills/list` показывает Worker disabled, `scalens:scalens` enabled |

Новая пользовательская точка входа —
[текущие возможности](../product/scalens-current-usage.md). Она связана с README
и LLM-INDEX и объясняет defaults, варианты и ограничения. Старые архитектурные
планы сохраняют датированный статус и собственные критерии.

Отключение Worker — настройка конкретного хоста вне Git. Его canonical source,
stable ID `orch-worker`, неизменные подготовленные снимки и explicit packet
bindings сохраняются. `activate` регистрирует только публичный Scalens.
Список проверен штатным локальным app-server без model turn. Визуальный тест Tab
не выполнен: CUA запрещает управление приложением Codex. Официальные основания:
[отключение локального навыка](https://learn.chatgpt.com/docs/build-skills),
[skills/list и skills/config/write](https://developers.openai.com/codex/app-server).
Локальная резервная копия config и результат проверки находятся в private state
`skill-discovery-20260930/`; они не публикуются.

## Изоляция и эффективность

Изучены `opus/claude.rs`, `opus/worktree.rs`, `worker/luna.rs` и
`worker/opencode.rs`. Worktree и sandbox защищают разные границы: source
изменения отделены, доступ ограничен; ресурсы и подписка хоста общие. Tool
policy OpenCode не объявлена эквивалентной проверенной OS containment.

Подтверждён кандидат на ускорение: `create_provider_scratch` создаёт TempDir
0700, удаляемый после вызова; prepared Opus использует его `target` как
`CARGO_TARGET_DIR`. Кэш между такими вызовами не сохраняется. Сохранение отдельного
кэша controller должно сначала доказать владение, блокировки, корректность
при смене toolchain/source и неизменность защиты исходников. Эффект не измерен.

[DSPy/GEPA research](../research/scalens-optimization-evaluation-20260930.md)
подтвердил первоочерёдность исполняемых независимых проверок. Оптимизаторы не
устанавливались, новые модели не вызывались, route promotion не выполнен.

## Проверка и поставка

Текущие команды, source и manifest сверены без provider dispatch. Полный gate
и итоговая Git-поставка фиксируются в [continue.md](../../continue.md), едином
текущем handoff. XML-сценарии считаются структурно; этот счётчик не является
числом исполненных модельных оценок.

Свежий полный gate: **896 passed, 1 ignored, 140 XML-сценариев**; Clippy,
release, профили, skill, repository и activation зелёные. Шесть route previews
совпали с описанием defaults/кандидатов и сохранили `dispatch_authorized: false`.
Первый smoke имел неверное Root-ожидание именованного route для Opus; fixture
исправлена под существующий executor/model/effort контракт, source не менялся.
Doctor наблюдал новые Codex CLI `0.159.2` и OpenCode CLI `2.0.20` как first
observation, без модельного вызова и без новой write qualification.
