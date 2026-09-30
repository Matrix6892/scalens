# Scalens: основания архитектурного предложения

**Уточнение позднее 2026-09-20:** этот файл сохраняет исходное исследование до
реализации. Затем владелец разрешил полезные пробы и ремонт Opus. Блокировка
Opus устранена, выполнены реальные вызовы Opus/high и Flash/max; новые проверки,
расходы и границы — в [пилоте](archive/2026-09-waves/architecture-pilot-20260920.md). Последние
продуктовые решения находятся в [адаптивном направлении](architecture-adaptive.md).
Ниже «код не менялся» и «вызовы не запускались» относятся к первому этапу исследования.

Дата исследования: 2026-09-20. Связанные документы: [архитектура](architecture.md), [план](architecture-plan.md), [продуктовые решения](architecture-decisions.md).

## Область и достоверность

Исследовано локальное дерево `/Users/mshkurat/repos/scalens` на HEAD `a553502c126879ddbefaa96fd44689b75b956df3`, включая уже существующие незакоммиченные изменения. Поэтому ссылки на локальные файлы точнее ссылки только на этот commit. До подготовки документов сохранены SHA-256 255 исходных файлов в рабочем каталоге исследования. Старые изменения не являются результатом этой работы.

Полностью прочитаны запрошенные источники: `/Users/mshkurat/.codex/AGENTS.md`, четыре документа `guidance/architecture.md`, `runtime.md`, `verification.md`, `environment.md` и `/Users/mshkurat/Documents/Codex/2026-09-14/agents-md-skills-https-developers-openai/outputs/KNOWLEDGE.md`. Прочитаны локальные AGENTS/README/LLM-INDEX и актуальный handoff, затем контракты и исходники по затронутым сценариям. Не заявляется построчное чтение всего исторического архива.

Применены skills `codebase-design`, `write-docs`, `openai-docs` и явно указанный `scalens`; изучен внутренний `scalens-worker`. Практическое соответствие рекомендаций решениям и проверкам находится в разделе 10 архитектуры. Личные guidance не копируются в обязательный контекст каждого Worker: необходимые решения закреплены здесь, в репозитории.

## Что подтверждено исходниками Scalens

Пути ниже относительно `apps/session-command-center-preview/`, если не указано иное.

| Наблюдение | Место | Потребитель / проверка | Следствие для плана |
|---|---|---|---|
| Выбор сейчас основан на заданном WorkClass и правилах допуска | `src/routing.rs::select`, строка 220; `src/profiles.rs`; `plugins/scalens/assets/capability-profiles.json` от корня repo | CLI route, `tests/routing.rs`, `tests/scalens_routes.rs` | P2 добавляет объяснимые presets; не называть старый selector обученным predictor |
| Задание и understanding имеют машинные проверки, а смысл принимает Root | `src/brief.rs::validate_packet` (235), `effective_understanding_policy` (510), `compile_brief_for_role` (766), `validate_understanding` (1057) | `tests/scalens_learning.rs`, `tests/opus_prepared_phase.rs` | P4 сохраняет authority, упрощает внутренние типы и grammar |
| Свободное observation проверяется эвристикой shell punctuation | `src/brief.rs::require_observation`, строка 1204 | Understanding validator; исторический случай в `continue.md` | Новый structured mapping с inert prose; old receipts не переписывать |
| Prepare/settle связывают packet, route, skills и evidence | `src/learning/cycle.rs::LearningCycle::prepare` (100), `settle` (250) | `tests/learning_cycle.rs` | Сохранить digest chain; scenario координирует существующие операции |
| Память ошибок уже есть | `src/learning/mod.rs`, `confidence.rs`, `store.rs` | `tests/scalens_learning.rs`, `scalens_improvement.rs`, `learning_cycle.rs` | Не строить вторую память; измерять применимость и эффект выбранных lessons |
| Существуют лимиты числа/размера lessons и Root-owned рекомендации | Те же модули; MAX 3 instruction lessons и budget 4096 bytes | Scoped selection и confidence checks | Не делать бесконечный prompt или автоматическую promotion по одному сбою |
| Opus policy отделена от I/O, job FSM типизирована | `src/opus/policy.rs`, `src/opus/jobs/state.rs` | `tests/opus_policy_profile.rs`, `opus_jobs_fsm.rs`, `opus_failures.rs` | Сохранить чистые policy/FSM; новый lifecycle не размазывать по UI |
| Submission имеет request-key binding, job и key-index — отдельные записи | `src/opus/jobs.rs::start`; owner loss определяется lease в `get` | `tests/opus_jobs_fsm.rs`, `opus_mcp.rs` | P5 проверяет конкретные crash windows; silence не даёт права дублировать запуск |
| OpenCode connector запускает одну команду и восстанавливает durable assistant result | `src/worker/opencode.rs::recover`, `build_command` | Unit tests в этом модуле; catalog cases в `tests/scalens_routes.rs` | Это заготовка интеграции, не доказанный Flash coding route; P3 добавляет реальную qualification |
| Session reading и execution — разные границы | `src/lib.rs::SessionSourceAdapter`, `src/job_seam.rs::DurableJobAdapter` | `tests/adapter_contract.rs`, `job_adapter_seam.rs`, `source_adapters.rs` | Не превращать session adapter в универсальный orchestration interface |
| Preservation и execution имеют разные состояния | `src/registry/preservation.rs`, `src/opus/jobs/state.rs` | `tests/preservation_fsm.rs`, `opus_jobs_fsm.rs` | Сохранить владельцев; общий UI показывает их явно |
| Preview — существующее egui приложение для sessions | `src/ui.rs`, `src/registry.rs`, `Cargo.toml` | `tests/ui_contract.rs`, `refresh_contract.rs`, `novice_journey.rs` | Маленькая routing panel — новый consumer, не уже готовая возможность |
| P00 ограничен локальным delivery | `src/p00/`, `src/trusted_git.rs` | `tests/p00_entry.rs`, `p00_review_closure.rs`, `trusted_git_contract.rs` | Не превращать этот план в remote Git/H1 rollout |

Основные пользовательские сценарии проверены чтением producer/consumer и соответствующих tests: выбрать route, подготовить packet, подтвердить понимание, запустить/восстановить job, принять и записать исход, выбрать lesson, прочитать session и показать статус. Требования новой панели, нового Flash и бюджетного controller явно обозначены как будущие.

## Сравнение с astra-flash-orchestrator

Изучен [ethanplusai/astra-flash-orchestrator](https://github.com/ethanplusai/astra-flash-orchestrator) на commit `c751f6fcc3c59054de7e0ab51c44d326f1a5a9d5`.

Фактический механизм выбора описан в [SKILL.md](https://github.com/ethanplusai/astra-flash-orchestrator/blob/c751f6fcc3c59054de7e0ab51c44d326f1a5a9d5/skill/astra-flash-orchestrator/SKILL.md): Root оставляет trivial/direct работу себе, а substantial build поручает закреплённому Flash. Astra владеет архитектурой, критериями приёмки и существенными рисками; Flash получает discovery внутри scope, реализацию, tests/debugging и обычную UI QA. Решение принимает сама Root-модель по инструкции. Это не программный оценщик вероятности ошибки и не learned router.

[Routing reference](https://github.com/ethanplusai/astra-flash-orchestrator/blob/c751f6fcc3c59054de7e0ab51c44d326f1a5a9d5/skill/astra-flash-orchestrator/references/routing.md) отдельно закрепляет модель в custom agent и описывает проверку identity через host/router metadata. Наличие записи в каталоге само по себе не доказывает inference или tools. В исследованном workflow нет сопоставимого со Scalens scoped learning/lesson trial механизма.

Полезно заимствовать: минимальный Root context; одно цельное задание вместо дробления по функциям; меньше дублирующего исследования; одно консолидированное review и исправление; явное различие completion и acceptance. Это организационные правила, которые можно применить поверх существующих receipts Scalens.

[Benchmark](https://github.com/ethanplusai/astra-flash-orchestrator/blob/c751f6fcc3c59054de7e0ab51c44d326f1a5a9d5/docs/BENCHMARK.md) сообщает 98.9% сокращения Astra input на 1000 строк и 97.0–97.7% снижения API-equivalent стоимости. Сам источник указывает разные наборы задач, включение в Astra-only исследований/браузера/deployment, неполную финальную приёмку части thin-phase packets и отсутствие публичного Astra API SKU. Поэтому эти числа не доказывают равное качество, экономию подписочного лимита или ожидаемый результат на задачах пользователя.

**Решение:** развивать упрощённый Scalens, заимствуя thin-root дисциплину. Переход на другой проект потеряет существующие контракты, memory, resource guards и recovery; их пришлось бы создавать снова ради выбранных пользователем целей. Для одноразового простого делегирования чужой skill существенно дешевле в освоении, но выбранная продуктовая цель шире.

## Что взять у t3code

Репозиторий: [pingdotgg/t3code](https://github.com/pingdotgg/t3code). Исследованный main: `4a560b4e4ebb37efb7f57805ba79e37f5500bdca`. V2 находится в [PR #2829](https://github.com/pingdotgg/t3code/pull/2829), на момент повторной проверки 2026-09-20 **OPEN**, `mergedAt=null`; в исследованном main каталога `orchestration-v2` нет.

Основное чтение выполнено на `7ec43faddc733671d7a31328b39925f8234bc94e`. Во время исследования PR продвинулся до `7f32e0f7305d2e4d9ef33426ea1a7882290b9cb1`; дополнительный fetch и diff каталога `apps/server/src/orchestration-v2` не показали изменений между этими двумя snapshots. Ссылки ниже закреплены на прочитанном commit; это развивающийся PR, не обещание стабильного API.

| Источник v2 | Что взять / адаптировать | Проверка в Scalens |
|---|---|---|
| [ProviderAdapterDriver](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/ProviderAdapterDriver.ts), [ProviderAdapter](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/ProviderAdapter.ts) | Разделить создание adapter, capabilities и операции. Сначала только реально общие операции двух исполнителей | P3: contract tests и отдельная live qualification |
| [ProviderSessionTransitionPolicy](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/ProviderSessionTransitionPolicy.ts) | Чистое решение reuse / switch / restart-resume / handoff / reject по совместимости; не считать все session handles переносимыми | P3/P5: incompatible model, workspace и continuation fixtures |
| [RuntimePolicy](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/RuntimePolicy.ts) | Явная policy отдельно от provider transport. Это не готовый экономический model router | P2: deterministic decision по frozen input snapshots |
| [CommandReceiptStore](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/CommandReceiptStore.ts), [EffectOutbox](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/EffectOutbox.ts) | Различать durable command и внешний effect; некоторые effects replay-safe, provider turn нельзя повторять вслепую | P5: crash до/после launch, duplicate key и unknown effect |
| [ProviderSessionManager](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/ProviderSessionManager.ts) | Явное владение живыми ресурсами; durable recovery отдельно | P5: release/owner-loss, поздний result, отсутствие двух writers |
| [ProjectionStore](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/ProjectionStore.ts) | UI читает производное состояние из того же источника событий/фактов | P6: snapshot → label, reconnect, stale revision |
| [ReplayRecovery tests](https://github.com/pingdotgg/t3code/blob/7ec43faddc733671d7a31328b39925f8234bc94e/apps/server/src/orchestration-v2/testkit/OrchestratorReplayRecovery.integration.test.ts) | Дешёвые recorded-protocol и fault-injection проверки восстановления | P5: regression без платного inference; отдельно проверять живой provider |

Не переносить целиком Effect/TypeScript stack, полный event sourcing и большой Orchestrator. У Scalens уже есть полезные владельцы состояния. Borrowed pattern должен закрыть конкретный воспроизведённый сбой или упростить текущего consumer. Код t3code не копировался; при будущем копировании существенных фрагментов сохранить MIT attribution. Тесты t3code не запускались; исследование статическое.

### Повторная проверка 2026-09-24

PR #2829 всё ещё **OPEN**, head `692ad0a8fd0fa56fe95ba257ad08a078606a32ab` (ветка `t3code/codex-turn-mapping`). С 2026-09-21 добавились ожидание с таймаутом без отмены (`t3_thread_wait`, `delegate_task mode:"wait"`, #11574), возобновление после сброса лимита (`UsageLimitRecoveryWorker`, #12686/#12687), продолжение прогона после рестарта сервера (`RestartContinuation`), повтор открытия сессии провайдера (#13113), редакция секретов в тексте ошибок провайдера (`ProviderFailure`).

Взято в Scalens (commit ниже, gate зелёный):

- `scalens cycle wait` и `scalens opus job-wait`: одна блокирующая проверка вместо многократного опроса Root; таймаут ничего не отменяет (Opus-воркер).
- `scalens opus open-jobs`: список незавершённых и нечитаемых job только на чтение; неопределённость называется, а не разрешается (пункт ADOPT 1 разбора 2026-09-21; ledger-эксперимент GPT-6 Sol).

Вторая волна 2026-09-24 (gate зелёный, 794 теста, 124 eval): пункты 1, 2, 3 и 5 ниже перенесены.

- 1 → `scalens cycle continue`: один раз, только по команде Root, в той же сессии и worktree, с контекстом `CONTINUATION`; прежняя попытка остаётся в `execution_attempts` (Opus/xhigh через `scalens cycle`).
- 2 → `opus::redact`: редакция при записи упавшего job, в stderr Claude Code, cargo и git и в журнале отказов (Sol/xhigh).
- 3 → `details.retry_after` (RFC3339 UTC, округление вверх) у квоты, паузы и 429; `cycle status` его показывает, `resume`/`continue` до него отказывают, автоповтора нет (Sol/xhigh).
- 5 → `tests/fixtures/transcripts/<family>/<release>/`, индекс `plugins/scalens/assets/recorded-transcripts.json`, replay через `ClaudeStreamGuard` и `replay_exec_events`; `harness status` пишет `no recorded transcript for this release` (Sol/xhigh).

Исходный список кандидатов до второй волны (исторический снимок):

Пункты 1, 2, 3 и 5 реализованы в указанной выше второй волне. Формулировки
«сейчас нет» ниже описывают состояние до неё. Пункт 4 не следует считать
полностью закрытым по аналогии: текущая капсула объясняет пропуски, а полный
учёт отказов допуска требует отдельной сверки. Актуальные обязательства — в
[аудите сессий](audits/scalens-session-reconciliation-20260930.md).

1. Продолжение `interrupted`-исполнения в том же `session_id` и worktree по явной команде Root (аналог `RestartContinuation`: один раз, только при сильной ссылке на сессию, без автоповтора). Закрывает открытый пробел «`cycle` считает `interrupted` финальным». R2.
2. Redaction URL/токенов/`Bearer` в тексте ошибок провайдера до записи в job и опыт (`ProviderFailure.redactProviderFailureText`). Сейчас в Scalens redaction нет. R1.
3. `resets_at` у отказа по квоте в `cycle status` («повторить после …»), без автоповтора (overnight-автоматизация выключена). R1.
4. Durable учёт отказов допуска и `omitted_ids` в капсуле опыта (пункты 2–3 разбора 2026-09-21), без изменений.
5. Replay-фикстуры реального вывода `claude -p --output-format stream-json` и `codex exec --json` на каждый наблюдённый релиз harness: сейчас новый релиз проверяется только по `--help`, не по формату вывода.

Не переносить: граф ExecutionNode, event sourcing, MCP-инъекцию в воркеров (воркер не должен порождать задачи), steering активного хода (противоречит запечатанному конверту).

## OpenRouter и harness

Первичные источники:

- [OpenCode: OpenRouter provider](https://opencode.ai/docs/providers/#openrouter): документированы подключение и выбор модели; интеграция gateway уже существует.
- [OpenRouter provider routing](https://openrouter.ai/docs/guides/routing/provider-selection): upstream balancing/fallback, `order`, `only`, `allow_fallbacks`, `require_parameters` и ограничения цены/данных.
- [OpenRouter limits](https://openrouter.ai/docs/api_reference/limits): ограничения ключа и account; они не доказывают локальное per-task enforcement внутри произвольного harness.
- [Публичный model catalog](https://openrouter.ai/api/v1/models): 2026-09-20 присутствовал `deepseek/deepseek-v4.1-flash`, context 1,048,576; snapshot ставок $0.15–0.30/M input, $0.60–1.20/M output, $0.003–0.006/M cache read с time-based pricing. Это каталог, не расход нашего запуска и не неизменный будущий тариф.

Рекомендация — квалифицировать OpenCode/OpenRouter, используя существующий connector Scalens. API модели даёт inference; harness предоставляет tools, workspace/session и цикл исполнения. Новый собственный harness не нужен для проверки этой гипотезы. Текущий native Codex tool catalog этой задачи не предлагает Flash; возможность другого настроенного host требует отдельного подтверждения.

Пока неизвестны для нового exact route: реальная identity/upstream attribution, поддержка нужных tools/reasoning, продолжение одной сессии после understanding, containment записи, полнота usage/cost, поведение timeout и enforceable budget. Эти неизвестные — критерии P3, а не основание объявлять integration ready. Credentials не читались и не менялись; платные model calls не запускались.

## Наблюдённые ограничения

**Opus.** Read-only `opus_status` вернул `subscription_usage_unknown`: `Claude subscription usage did not include a valid seven_day_breakdown utilization`. Skill требует `Stop on … unknown usage`, поэтому Opus/high не запускался. Код `src/opus/claude.rs::parse_subscription_usage` пытается разобрать все ненулевые `seven_day_*` как utilization window. Возможное появление вложенного breakdown — гипотеза schema drift, не подтверждённая фактическим redacted payload. P1 сначала требует fixture; нельзя обходить guard или объявлять авторизацию сломанной только по этому сообщению.

**Codex sidebar.** Текущая задача осталась projectless: callable tools не предоставляют изменение её project association; handoff имеет другую семантику. Попытка `cua.getApp('com.openai.codex')` отклонена сообщением `Computer Use is not allowed to use the app 'com.openai.codex' for safety reasons`. Обход через внутреннюю БД не выполнялся. Запись документов в repo не означает перенос задачи в sidebar.

**Skills menu.** У внутреннего Worker `agents/openai.yaml` задаёт `allow_implicit_invocation: false`. Это не доказывает скрытие из меню или причину сортировки. Пользовательский вход — `scalens`, worker contract нужен исполнителю и staging. Каталог в этой работе не менялся.

## Проверки документов и репозитория

До изменений выполнен `./scripts/check.sh`: exit 0; 434 passed, 1 ignored; fmt, doctor, Rust tests, Clippy, release, validators, activation check и 92 уникальных XML eval definitions. Проверка определений не является запуском 92 model evaluations.

После подготовки документов `./scripts/check.sh` выполнен повторно: **exit 0, 434 passed, 0 failed, 1 ignored**, все 92 уникальных XML eval definitions прошли проверку. Один host-only containment test штатно ignored; это не основание обещать qualification нового OpenRouter route. Полный log: `/Users/mshkurat/Documents/Codex/2026-09-20/yfc/work/scalens-final-check.log`.

Отдельно проверены существование локальных Markdown links, согласованность P0–P7 и ссылок D01–D18, парность fenced blocks и `git diff --check`. Сопоставление с исходными SHA-256 подтвердило: среди 255 существовавших файлов изменены только `LLM-INDEX.md` и `continue.md`. Добавлены четыре `docs/architecture*.md`; runtime, tests, skills, зависимости и конфигурация провайдеров в этой работе не менялись. Изменения этих файлов, уже присутствовавшие до исследования, сохранены.

Проверки текущего runtime не подтверждают экономию, новый provider route или будущую архитектуру. Независимый Opus review не выполнен из-за описанного guard. Документы прошли собственную сверку с кодом; это не выдаётся за независимую модельную экспертизу.
