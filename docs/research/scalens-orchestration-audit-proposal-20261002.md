# Аудит оркестрации Scalens и предложения — 2 октября 2026

**Статус: предложение для рассмотрения; изменения поведения не применены.** Создан только этот отчёт. Код, действующие инструкции, конфигурация и установленные skills не изменены. Opus не запускался. Помощники исследования использовали Sol 6.1 / high, без вложенного делегирования; одновременно работали не более трёх. Их выводы проверял Root по источникам; это помощь в исследовании, а не независимое межмодельное ревью.

Проверенная версия Scalens: `169e8e97e2bf1f87ec57456745f73901c52dbd8f`, ветка `codex/backlog-sweep-20261002`. Исходники внешних проектов закреплены коммитами ниже. Тесты в этом аудите **не запускались**; найденные тесты и ранее записанный результат проверки указаны раздельно.

Рекомендация: сначала закрыть два небольших пробела в корректности — конфликт решения при `cycle finish` и одновременное продолжение одной сессии. Из T3 Code полезнее всего взять исключительное владение сессией и подход к воспроизведению событий провайдера в тестах. Сокращение обязательного стартового контекста проверить сравнением, сохранив все ограничения качества и полномочий. Масштабная перестройка оркестратора сейчас не обоснована.

## 1. Что фактически представляет собой Scalens

**Root** — главный агент: ставит задачу, проверяет и принимает результат, объединяет изменения. **Worker** — исполнитель ограниченного задания. **Brief** — задание с результатом, требованиями и разрешёнными файлами. Например, Worker может исправить один модуль, но не менять критерии приёмки или самостоятельно объединять его с основной веткой.

**Адаптер** переводит запрос Scalens в протокол конкретного агента. **Job** — сохраняемый запуск; **cycle** — ограниченная последовательность подготовки, понимания задания, исполнения и решения Root. **Gate** — обязательная проверка результата, например тесты и проверка изменённых путей. **H1** обозначает будущую Worker Orchestration, а **P00** — отдельно ограниченный пилот; реализация P00 не означает включение H1.

### Правила, реализация и свидетельства

| Область | Описанное правило | Реализация и предел | Тестовое свидетельство |
|---|---|---|---|
| Решение о делегировании | Один Root; выбирать минимальный полезный маршрут и масштаб проверки | [AGENTS.md:5](/Users/mshkurat/repos/scalens/AGENTS.md:5), [orchestration-router.md:15](/Users/mshkurat/repos/scalens/plugins/scalens/skills/scalens/references/orchestration-router.md:15). Выбор роли, модели и проверки разделён; нет обязательного заполнения всех слотов | Политики маршрутов проверяются Rust; полезность конкретного разделения остаётся решением Root |
| Результат и зависимости | Конкретный Brief, каждому исполнителю только нужная часть зависимостей | [delegation-guidance.md:23](/Users/mshkurat/repos/scalens/plugins/scalens/skills/scalens/references/delegation-guidance.md:23), [brief.rs:303](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/brief.rs:303). `consumes/provides/changes` описывают смысл границы, но не образуют автоматический планировщик зависимых задач | `understanding_requires_the_frozen_oracle_for_every_boundary`, [opus_prepared_phase.rs:161](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_prepared_phase.rs:161) |
| Контекст и полномочия | Замороженные требования, инструменты, skills, разрешённые пути; исполнитель не расширяет полномочия | [prepared.rs:668](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/prepared.rs:668), [execution.rs:1556](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:1556). Подготовка проверяет контрольные суммы; Opus пишет в отдельный worktree — рабочую копию Git | `produced_changes_must_stay_inside_the_frozen_contract`, [opus_prepared_phase.rs:1342](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_prepared_phase.rs:1342) |
| Актуальность | Смена исходников или замороженного пакета требует перепроверки | [jobs.rs:1045](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:1045), [execution.rs:1092](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:1092). Продолжение использует сохранённый worktree, а не незаметно новую основную ветку | `source_epoch_and_snapshot_baseline_are_independent`, [opus_prepared_phase.rs:894](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_prepared_phase.rs:894); отказ изменённому пакету в [scalens_cycle.rs:1281](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:1281) |
| Владение ресурсами | Не конфликтовать по файлам; не удалять используемые кеши | [storage.rs:248](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/storage.rs:248): общие блокировки исполнения защищают от сборщика кешей. Они допускают несколько исполнителей, поэтому не обеспечивают единственного писателя в одной сессии | [storage_open_jobs.rs:176](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/storage_open_jobs.rs:176) проверяет конфликт со сборщиком, а не двух писателей |
| Доставка и принятие | Ответ Worker — черновик; принимает только Root | [cycle.rs:75](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:75), [cycle.rs:1612](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1612), [mcp.rs:667](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/mcp.rs:667). `completed` означает доставку; `execution_ready` ещё требует проверки и `finish` | P00 проверяет решения по замечаниям, свидетельства и ровно одну разрешённую коррекцию: [p00_review_closure.rs:163](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/p00_review_closure.rs:163), [checkpoint.rs:30](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/checkpoint.rs:30) |
| Независимость ревью | Другой авторский контекст и другой производитель модели; самооценка не принимает результат | [AGENTS.md:35](/Users/mshkurat/repos/scalens/AGENTS.md:35), [model-adaptation.md:72](/Users/mshkurat/repos/scalens/plugins/scalens/skills/scalens/references/model-adaptation.md:72). Свежая сессия той же модели может найти ошибки, но не становится межмодельным независимым ревью | P00 различает назначенных участников, но его старые строки actor сами по себе не доказывают производителя модели |
| Повторы | Повтор команды не должен повторить внешний вызов | [jobs.rs:875](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:875), [jobs.rs:1009](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:1009), [cycle.rs:2059](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:2059): один ключ запроса возвращает тот же job; другое тело под тем же ключом отвергается | [opus_jobs_fsm.rs:410](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_jobs_fsm.rs:410), [opus_recovery.rs:709](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_recovery.rs:709) |
| Ошибки и восстановление | Различать отказ до вызова, прерванное исполнение и отклонённый результат | [cycle.rs:1248](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1248), [cycle.rs:1363](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1363), [cycle.rs:1572](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1572). Одно явное продолжение допустимого прерывания; до трёх повторных отправок после доказанного отказа до модели | [scalens_cycle.rs:2035](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:2035), [scalens_cycle.rs:2773](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:2773). Признак живого процесса не доказывает полезный прогресс |
| Потеря соединения/контекста | Восстанавливаться по сохранённому состоянию | Jobs, cycles, ссылки на артефакты, журнал и SQLite опыта. `opus job-run` явно запускает queued job; [learning-and-recovery.md:668](/Users/mshkurat/repos/scalens/plugins/scalens/skills/scalens/references/learning-and-recovery.md:668). Таймаут ожидания не отменяет работу: [jobs.rs:1107](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:1107) | [opus_recovery.rs:617](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_recovery.rs:617), [opus_job_wait.rs:136](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_job_wait.rs:136) |

Вызовы native Codex из ограниченной ячейки отключают пользовательскую конфигурацию, правила и вложенную multi-agent работу: [luna.rs:1247](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/worker/luna.rs:1247), [luna.rs:1907](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/worker/luna.rs:1907). Claude получает отдельный системный слой и ограничения инструментов: [claude.rs:1550](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/claude.rs:1550), [claude.rs:1627](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/claude.rs:1627). Поэтому конфигурация самого Codex и политика Worker внутри Scalens — разные уровни. Определения ролей находятся в canonical SKILL, Worker SKILL, manifest и коде промптов; отсутствие отдельных agent-файлов не означает отсутствие ролей. В проверенной локальной области `~/.codex/agents` пуст, repo `.codex`/`.agents` отсутствуют, а `.claude` не содержит файлов. Общие руководства также задают выбор глубины проверки и правила передачи ограниченного задания.

Ранее записанный [final-gate.json](/Users/mshkurat/.codex/state/scalens/backlog-sweep-20261002/final-gate.json) относится к текущему коммиту: **975 passed, 1 ignored, 151 XML eval проверено структурно**, Clippy, release и activation зелёные. Это не 151 новый вызов моделей и не доказательство отсутствия найденных ниже сценариев. Для двух пробелов есть исходниковое основание; фактический инцидент в живом запуске и новый воспроизводящий тест в аудите не получены.

### Основные ограничения

1. У `finish` есть конкретная ветка, которая молча принимает ранее сохранённое решение вместо сравнения с новым.
2. Защита работы от удаления кеша и защита одной сессии от двух писателей — разные задачи; второй гарантии в проверенном пути нет.
3. Порядком зависимых задач и интеграцией управляет Root. Общий автоматический планировщик H1 пока не включён.
4. Стартовое чтение смешивает текущее поведение с будущим продуктом. README — 49 234 байта, canonical SKILL — 40 404; AGENTS требует их чтения ([AGENTS.md:14](/Users/mshkurat/repos/scalens/AGENTS.md:14)). Это объём файлов, не измеренные токены или доказанный ущерб.
5. Сравнительная экономическая оценка уже описана, но не все предложения имеют сопоставимые данные о переделках и времени Root. Добавлять ещё один регламент оценки не нужно.

Локальные defaults в `/Users/mshkurat/.codex/config.toml`: Sol / xhigh (`:1–3`), до девяти threads и medium для субагентов (`:425–429`). Проект описывает Root Astra/high и до шести Workers; текущий пользовательский запрос ограничивает их пятью и просит Sol/high. **Defaults не доказывают настройки активного сеанса или нарушение**. Этот аудит явно передавал Sol/high; глобальные defaults не менялись.

## 2. Что дают восемь внешних источников

Все заданные страницы были доступны при проверке 2 октября 2026. Для ETH OpenReview PDF/API вернули 403; полный актуальный текст получен из arXiv v3 по маршруту официального harness. Точная статья OpenAI о GPT-6 Astra получена, другая статья не подставлялась.

| Источник и закреплённое свидетельство | Полезный вывод | Ограничение и решение для Scalens |
|---|---|---|
| [Anbeeld Workflow/Subagents](https://github.com/Anbeeld/AGENTS.md/blob/c2f3faaaa8196bd028ae7e590423ad60c837223a/AGENTS.md#L49-L80) | Дешёвое чтение параллелить инструментами; агентам давать независимые результаты; избегать дублей | Текстовый регламент, не измеренная эффективность. Почти всё уже покрыто router и Brief; не создавать агента только ради занятого слота |
| [Hushh checkpoint](https://github.com/hushh-labs/hushh-research/blob/43c70034dd9984c4a5cf107a2c320e54e66d9eb6/AGENTS.md#L212-L246), [router](https://github.com/hushh-labs/hushh-research/blob/43c70034dd9984c4a5cf107a2c320e54e66d9eb6/.codex/skills/agent-orchestration-governance/scripts/delegation_router.py#L409-L560) | Root продолжает полезную работу; подчинённый собирает свидетельства без полномочий merge/deploy | Скрипт печатает рекомендацию, не запускает и не проверяет независимость. Не переносить обязательный auto-spawn и постоянный high/xhigh |
| [Superpowers SDD](https://github.com/obra/superpowers/blob/8ca22dba9a94f28898bbce59f2537ff4d87c747d/skills/subagent-driven-development/SKILL.md#L354-L443), [task reviewer](https://github.com/obra/superpowers/blob/8ca22dba9a94f28898bbce59f2537ff4d87c747d/skills/subagent-driven-development/task-reviewer-prompt.md) | Устойчивый progress, фиксированные BASE/HEAD для ревью, замечания с критериями, ограниченный diff исправления | Актуальная версия использует одного task reviewer для spec+quality; старые два шаблона отсутствуют. Пять раундов, эскалация модели, parking и completion на лимите не подходят. Запрет параллельных implementers не нужен для независимых Scalens-пакетов |
| [issue-orchestrator completion validation](https://github.com/issue-orchestrator/issue-orchestrator/blob/f34bdde27ba218727fe35563a8119262f47457c9/src/issue_orchestrator/control/completion_record_validation.py#L131-L209), [completion commands](https://github.com/issue-orchestrator/issue-orchestrator/blob/f34bdde27ba218727fe35563a8119262f47457c9/src/issue_orchestrator/entrypoints/cli_tools/coding_done.py#L597-L685) | Сообщение исполнителя отличается от решения контроллера; запись получения предшествует marker; дерево перепроверяется после тестов | Здесь есть код, а не только правило. Scalens уже отделяет delivery от acceptance, P00 связывает результат со свидетельствами. Не переносить GitHub labels и полномочия публикации |
| [Anthropic research system](https://www.anthropic.com/engineering/multi-agent-research-system) | Конкретные цели и границы поиска, ссылки на артефакты, checkpoints и диагностика | 90,2% — внутренняя исследовательская проверка Opus 4 + Sonnet 4 против Opus 4; объём выборки и равенство бюджетов не раскрыты. Около 15× — токены против чатов, не стоимость принятой задачи. Авторы отдельно предупреждают о меньшей параллелизуемости разработки. Числа не переносить |
| [OpenAI: GPT-6 Astra](https://developers.openai.com/blog/rethinking-skills-and-prompts-for-gpt-6-astra) | Точные краткие условия активации, маленький документ выбора маршрута, чтение по задаче, ясная граница завершения | Качественные рекомендации производителя без опубликованного контролируемого измерения. Не разрешают убрать runtime-проверки billing, доступа или приёмки |
| [Anthropic skill-creator](https://github.com/anthropics/skills/blob/8a1541c4a3ffa5a20a5a91de0dcf3f0bab1d1ef4/skills/skill-creator/SKILL.md#L169-L234), [trigger corpus](https://github.com/anthropics/skills/blob/8a1541c4a3ffa5a20a5a91de0dcf3f0bab1d1ef4/skills/skill-creator/SKILL.md#L337-L400) | Сравнение со старой версией, объективные проверки, сложные близкие отрицательные случаи выбора skill | «Pushy» descriptions рассчитаны на Claude undertriggering и расходятся с Astra. `run_eval.py` проверяет временные Claude commands; это не настоящий Codex catalog. `run_loop.py` выбирает победителя по test score, поэтому нужен отдельный финальный набор; пропущенные метрики не превращать в ноль |
| [ETH / Gloaguen et al., arXiv v3](https://arxiv.org/html/2602.11988v3#S4.SS2) | Дополнительные инструкции не гарантируют улучшения; проверять затраты и качество по задачам | 300 SWE-bench Lite / 11 Python repos и 138 CTXBench / 12, четыре пары model/harness, один completion на условие. Изменения успеха LLM/Dev против None в основном статистически незначимы; Dev против LLM значимо. +20/+23% относится к inference cost LLM-контекста в этой выборке. Нет доказательства «короче всегда лучше», оценки security или текущей Scalens/Astra |

## 3. T3 Code: что имеет смысл перенять из V2

Найден репозиторий **[pingdotgg/t3code](https://github.com/pingdotgg/t3code)**. Ветки с буквальным именем `v2orcestration` в публичных heads нет. Новый оркестратор находится в **[t3code/codex-turn-mapping](https://github.com/pingdotgg/t3code/tree/66a91077f9abf6e171aad0ceab2519d7272f3ff3)**, открытый, не объединённый [PR #2829](https://github.com/pingdotgg/t3code/pull/2829), проверенный SHA `66a91077f9abf6e171aad0ceab2519d7272f3ff3`. Выбор этой ветки основан на head самого PR, а не на похожем названии. Документы `docs/orchestration-v2` описывают target architecture; отдельные положения ниже сверены с кодом и тестами. Тесты T3 не запускались.

T3 Code управляет агентскими сеансами и интерфейсом: перепиской, очередью, отменой, переключением провайдера и дочерними агентами. Scalens отвечает за ограниченное делегирование и принятие результата. Эти назначения пересекаются по восстановлению и владению состоянием, но принятие Worker нельзя заменить статусом «агент закончил» из T3.

| Функция V2 | Что проверено | Решение для Scalens |
|---|---|---|
| Один владелец provider session, последовательное исполнение внутри thread | Открытие session сериализуется по её ID: [ProviderSessionManager.ts:1549](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L1549-L1552); команды thread — [Orchestrator.ts:9458](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/Orchestrator.ts#L9458). Есть [тест одновременного open:776](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.test.ts#L776) | **Перенять принцип сейчас:** файловая исключительная блокировка одной продолжаемой сессии. T3 semaphore действует внутри процесса и напрямую не защищает несколько процессов bridge |
| Тесты на записанных событиях провайдера | [testing-strategy.md:11](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/docs/orchestration-v2/testing-strategy.md#L11-L25), настоящий [ProviderReplayHarness.ts:14](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/ProviderReplayHarness.ts#L14-L60), [загрузка записанной последовательности и запуск сценария:94](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/OrchestratorReplayFixtures.integration.test.ts#L94-L131) | **Адаптировать малым экспериментом:** добавить несколько очищенных raw-последовательностей в существующие process fixtures Scalens. Реальные parser, guard, job/capture остаются в тестируемом пути |
| Command receipt + события + projection + durable effects в одной транзакции | Реализовано в [EventSink.ts:493](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/EventSink.ts#L493-L548); [тест rollback:1161](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/FoundationPersistence.test.ts#L1161). Replay guard сверяет thread, а не полный payload ([Orchestrator.ts:9299](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/Orchestrator.ts#L9299-L9309)) | **Уже существенно покрыто и другая архитектура:** Scalens сохраняет intent/job до исполнения и защищает повтор ключом и digest. Полный перевод в event-sourcing — хранение всех изменений как событий — сейчас не окупается доказанным пробелом |
| Snapshot + cursor после переподключения | Сервер сначала подписывается, фиксирует границу и воспроизводит сохранённые события, затем отдаёт новые: [EventSink.ts:715](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/EventSink.ts#L715-L721); [тест границы:676](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/FoundationPersistence.test.ts#L676) | **Отложить до реального потребителя потока:** cursor — номер последнего прочитанного события, позволяющий получать только следующие. Полезен для будущего UI/удалённого наблюдения; текущие get/wait уже сохраняют результат. Нужны данные о лишнем чтении и пропущенных обновлениях |
| Child completion не завершает parent; timeout wait не убивает child | Документированные инварианты, lifecycle-код и fixtures; сообщения ребёнка после завершения parent отдельно проверяются [after_root/output.ts:28](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/fixtures/claude_background_subagent_after_root/output.ts#L28-L48) | **Принцип сохранить; новый wake scheduler не добавлять:** `jobs::wait` уже не отменяет job. Автоматическое пробуждение Root по завершению требует host integration/H1 и самостоятельного контракта полномочий |
| Server-owned queue и steering — сообщение, меняющее выполняемый ход | Есть очередь и capability-зависимые стратегии | **Не переносить как есть:** замороженный Brief нельзя незаметно изменить mid-run. Новый смысл задания должен стать новой версией/попыткой. Кроме того, [no_echo fixture:11](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/fixtures/claude_background_wake_before_queued_prompt_no_echo/output.ts#L11-L35) прямо фиксирует неоднозначность: wake reply показывается под ожидающим prompt при отсутствии echo |
| Capability-driven fork/rollback/provider handoff | Возможности провайдера описаны явно; недостаток native capability ведёт к отдельной стратегии передачи контекста | **Полезно при расширении адаптеров:** не выводить поддержку из названия провайдера. Но Scalens уже имеет capability manifest и проверку route/harness; portable handoff не даёт права fallback на другую модель или расширение доступа |
| Requested/observed model и идентичность app отдельно от provider IDs | В V2 есть app-owned IDs и correlation refs; улучшение model metadata обсуждается в открытом [PR #14108](https://github.com/pingdotgg/t3code/pull/14108) | **Уже покрыто сильнее в admission Scalens:** неизвестная либо чужая модель отвергается; наблюдённую нельзя подменить запрошенной. PR #14108 не считать уже включённой возможностью проверенной ветки |

**Важная оговорка о владении до очистки:** checked V2 удаляет session из map [ProviderSessionManager.ts:720](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L720-L734), затем закрывает scope отдельно; timeout может опубликовать release раньше позднего cleanup [там же:754](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L754-L801). Открытый [PR #11492](https://github.com/pingdotgg/t3code/pull/11492) предлагает удерживать ownership до конца cleanup. Его автор сообщает воспроизведение и тесты, но это не выполненная нами проверка и не гарантия checked branch. В Scalens следует держать защиту до подтверждённого завершения provider и очистки, а неизвестный исход не считать безопасным освобождением сессии.

## 4. Классификация направлений

| Направление | Категория | Что делать |
|---|---|---|
| Ограниченный результат, контекст, полномочия, критерии | Уже покрыто | Использовать Brief/understanding; не добавлять второй шаблон |
| Root tools / один Worker / параллельные независимые Workers | Уже покрыто | Оценивать пользу фактического разделения; не ставить обязательный минимум агентов |
| Предотвращение дублей | Уже покрыто частично | Ключ запроса защищён; конфликты финального решения и разных job в одной session требуют двух адресных усилений |
| Зависимости и владельцы файлов | Уже покрыто для bounded packets | Root назначает порядок. Автоматический граф H1 не выдавать за текущую возможность |
| Текущая версия результата | Уже покрыто частично | Hashes и source epoch работают; свежая квитанция generic acceptance — отдельная гипотеза |
| Минимальный контекст | Стоит адаптировать | Сузить обязательный старт, проверить сравнением; не сокращать на основании числа строк |
| Восстановление по состоянию | Уже покрыто | Jobs/cycles/checkpoints/experience; queued имеет `job-run`, timeout wait не отменяет |
| Независимое ревью | Уже покрыто правилами и частью enforcement | Сохранять candidate-blind подход и проверку author identity; Sol/Luna не считать разными производителями |
| Ограниченные исправления и повторы | Уже покрыто | Не перенимать escalation/completion-at-cap из Superpowers; paid retry требует существующего основания |
| Требования → свидетельства | Уже покрыто | Oracles/understanding/P00. У generic `finish` закрыть конкретный конфликт записи |
| Экспериментальная проверка правил | Стоит адаптировать исполнение существующего протокола | `model-adaptation.md:29–45` уже определяет сравнение и полную стоимость; отдельный framework не нужен |
| T3 replay-последовательности | Стоит адаптировать | Дополнить существующие process fixtures, затем оценить добавочную способность обнаружить ошибки |
| Обязательные reviewers на любую правку, auto-spawn, auto-escalation, completion при исчерпании лимита | Не подходит | Цена и полномочия расходятся с Scalens; корректность не заменяется лимитом этапов |
| Полная T3 event graph, очередь, wake, переключение provider, remote UI | Недостаточно данных / за текущей границей | Сначала конкретный пользовательский сценарий и измерение проблемы; не активировать H1 этим аудитом |

## 5. Четыре приоритетных предложения

### A. `finish` должен сравнивать уже сохранённое решение Root

**Проблема.** В [cycle.rs:1665](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1665) ветка `[one] => (one.clone(), true, None)` использует единственную запись опыта без сравнения новых `verdict/cause/task_family` и остальных смысловых полей. Сценарий: capture уже сохранил `failed`; Root запускает `finish --verdict accepted`; команда закрывает cycle с прежней записью. Это исходниковый вывод, не зарегистрированный live-инцидент. Существующий [тест:1526](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:1526) проверяет только совпадающее `accepted`.

**Предложение и основание.** Разрешать безопасный повтор того же решения после сбоя, а несовпадающее решение явно отвергать с маршрутом исправления истории. Собственный вывод из контракта Scalens; внешний аналог — разделение completion и решения контроллера в issue-orchestrator и сохранённые receipts T3. Полное сравнение смыслового judgment — собственное предложение для Scalens; T3 replay guard проверяет thread, не весь payload.

**Место.** Код `cycle.rs`, блок `finish`; чтение существующего judgment в [learning/experience/capture.rs:139](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/learning/experience/capture.rs:139). Тесты `tests/scalens_cycle.rs`; существующее описание finish в canonical recovery reference. Не добавлять новое хранилище.

**Готовый проект механизма, не применён:**

```text
Сначала построить canonical requested Judgment так же, как для нового capture.
0 записей: существующий capture.
1 запись: прочитать смысловой payload; сравнить canonical judgment.
  Равен → принять сохранённый experience_id без новой записи.
  Различается → judgment_conflict, показать существующее verdict и ID;
    указать существующий learning capture --prior ID;
    cycle и история остаются неизменными.
>1 записей: существующий явный отказ/коррекция.
```

Сравнение должно включать все передаваемые смысловые поля решения, включая lessons, hidden oracle, Root time и commit; служебные ID, автоматически назначенное время и сериализация не должны создавать ложный конфликт. Канонизацию определить по существующему capture payload, а не хешировать произвольный JSON с метаданными.

**Побочные эффекты.** Некоторые прежние молчаливые повторы станут отказами; потребуется явная коррекция. Небольшая добавка чтения сохранённой записи; новых моделей, токенов и автономных действий нет.

**Проверка и отклонение.** Baseline против прототипа: совпадающий replay; другой verdict; другая cause/family; различие остальных значимых полей; неизменность файлов/DB при конфликте; сбой между capture и save. Успех — идентичный replay без второй записи, любой конфликт видим, корректируемая история сохранена. Отклонить механизм, если он ломает идентичный crash replay или меняет запись до отказа.

**Ожидаемый эффект:** высокая ценность для достоверности истории принятия, без заявления о частоте сбоя. **Уверенность:** высокая в ветке кода; влияние на живые случаи пока не измерено.

### B. Один исполняющий владелец на продолжаемую session

**Проблема.** Два разных ключа job с одним `session_id`, либо synchronous вызов вместе с durable job, могут прочитать одну историю и использовать один retained worktree. Вход в [execution.rs:693](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:693) не берёт session-exclusive lock; job lock относится к UUID job. Shared leases [storage.rs:248](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/storage.rs:248) защищают от сборщика кешей. Возможный итог — смешанные изменения и неверная атрибуция. Это риск, поддержанный чтением связанных путей; новый concurrent regression здесь не выполнялся. Finalization отдельно защищён controller-exclusive lease [mcp.rs:369](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/mcp.rs:369), поэтому утверждения о гонке удаления worktree нет.

**Предложение и основание.** До чтения session history разрешать только одно исполнение конкретной session, сохранив параллельность разных session. Собственный вывод из Scalens; T3 даёт пример session/thread ownership, а открытый PR #11492 показывает, почему освобождение до cleanup опасно.

**Место.** `src/opus/execution.rs`, общий для synchronous и durable вход; `src/storage.rs`, стабильные lock-файлы под `<state>/leases/`, вне target; process/concurrency tests в существующей opus test области; canonical lifecycle reference. Не менять collector leases на exclusive: это сериализовало бы независимые jobs.

**Готовый проект механизма, не применён:**

```text
Ключ lock = bridge state + нормализованный session_id.
try_lock_exclusive до find_session_context.
Busy → session_execution_in_progress до вызова task provider.
Guard удерживается через provider, self-check и публикацию результата.
Освободить после подтверждённого завершения provider/cleanup.
Timeout ожидания ответа не означает прекращение работы.
Неизвестный исход cleanup → явный отказ дальнейшему resume,
  существующая диагностика/recovery; никаких автоматических повторов.
```

Точные случаи process loss и дочерних процессов определить по действующему supervisor. Файловая блокировка автоматически снимается при смерти владельца; это само по себе не доказывает завершение потомков. Не давать повторному запуску полномочия только на основании исчезнувшего lock.

**Побочные эффекты.** Одну session нельзя использовать для параллельного редактирования; caller увидит явный busy. Удержание защиты при неизвестном cleanup ограничит resume до восстановления. Есть затраты на lock-файл и ветку ошибок, без новых сервисов и provider calls.

**Проверка и отклонение.** Два процесса с разными keys / одна session, sync+durable, разные session как контроль, ошибка и задержанный cleanup. Использовать управляемую process fixture с барьером: второй task provider не вызывается и worktree не меняется; разные session проходят. Затем crash/recovery: нет автоматического повтора и нельзя потерять защиту над ещё живым писателем. Отклонить реализацию, если она блокирует независимые session, допускает второго писателя или снимает защиту до завершения процесса.

**Ожидаемый эффект:** высокая ценность для целостности параллельной работы. **Уверенность:** высокая в различии существующих leases; необходимость и частота именно этого пересечения не измерены в живых логах.

### C. Сузить обязательный стартовый контекст, сохранив одного владельца правил

**Проблема.** [AGENTS.md:14–16](/Users/mshkurat/repos/scalens/AGENTS.md) требует README и большую skill; README включает текущую реализацию и длинное будущее H1. Чтение по задаче уже объявлено в [LLM-INDEX.md:33](/Users/mshkurat/repos/scalens/LLM-INDEX.md:33), поэтому новое общее правило «читай меньше» дублировало бы существующее. Избыточность загрузки и её цена пока гипотеза, подтверждён только размер документов.

**Предложение и основание.** В существующем entry point указать точные стартовые разделы; остальное читать по маршруту. Повторяющиеся объяснения заменить ссылкой на одного владельца, сохраняя полный контракт безопасности. Основания: OpenAI Astra и критическая проверка из ETH; они не доказывают пользу сокращения в этой системе.

**Место.** `AGENTS.md / Start here`; `README.md / Что уже работает, а что пока спроектировано`; `LLM-INDEX.md / Always read first`; canonical `SKILL.md` только в части структуры выбора references. Начать с entry point, не раскладывать весь corpus заново.

**Готовый Markdown-кандидат для Start here, не применён:**

```markdown
1. Прочитай product promise в начале README и раздел
   «Что уже работает, а что пока спроектировано»; затем continue.md.
   LLM-INDEX выбирает один маршрут для текущей задачи.
2. Для делегирования загрузи обязательные authority/admission/acceptance
   правила canonical SKILL и выбранный workflow/reference.
   Передачу задания, recovery и model adaptation читай при соответствующей задаче.
3. H1 planning-only, полномочия Root, billing/quota/identity/access guards
   и обязательная проверка принятия действуют при любом маршруте чтения.
```

До внедрения выписать точные текущие anchors обязательного ядра; данный текст — проект изменения entry point, не готовый обход целого SKILL. Не менять семантику gates и не добавлять конкурирующую инструкцию в глобальный AGENTS.

**Побочные эффекты.** Более короткий старт может пропустить редкий важный контекст; поддержка anchors и разделение current/planned стоят работы. Разные модели могут реагировать различно; нет основания унифицировать Claude и Astra descriptions. Потенциальная экономия чтения/токенов требует измерения.

**Проверка и отклонение.** По существующему [model-adaptation.md:29](/Users/mshkurat/repos/scalens/plugins/scalens/skills/scalens/references/model-adaptation.md:29): одинаковые задания, исходники, модель/effort, инструменты, бюджет и private oracle Root; изменяется только подача контекста. Начальный набор: небольшое локальное исправление, межмодульная граница, recovery, исследование без кода. Сравнить качество принятия, пропуски ограничений, повторные чтения, токены, общее время и подготовку/проверку/переделки Root. Неизвестные metrics оставить неизвестными. Отдельный финальный набор не использовать для выбора текста. Отклонить при пропуске инварианта либо ухудшении принятого качества; без устойчивой экономии оставить текущий маршрут. Малый набор даёт пилотный сигнал, не квалификацию на все работы.

**Ожидаемый эффект:** потенциально заметное уменьшение лишнего чтения и координации. **Уверенность:** средняя в проблеме структуры, низкая в размере практического выигрыша до эксперимента.

### D. Дополнить существующие process fixtures реалистичными replay-сценариями

**Replay** — воспроизведение сохранённого обмена с провайдером без вызова модели. Например, локальная тестовая программа отдаёт те же события начала, инструментов и завершения, а настоящий Scalens parser и guard должны получить тот же результат.

**Проблема.** У Scalens уже есть process fixture [opus_claude.rs:97](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_claude.rs:97) и guard-тесты [:649](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_claude.rs:649). Начальная fixture выдаёт компактный init/result; часть событий тестов собрана вручную. Гипотеза: реальные формы и порядок stream-json могут выявить ошибки на границе process → guard → receipt, которые ручные блоки обходят. Общее количество зелёных тестов не доказывает этот пробел.

**Предложение и основание.** Взять из T3 форму теста: заменить только транспорт внешней модели, оставить настоящий orchestration путь; проверять исходящие параметры и конечное сохранённое состояние. Расширить существующую fixture, не переносить TypeScript/Effect testkit и не строить новый универсальный framework.

**Место.** `tests/opus_claude.rs` и узкий набор fixtures под существующей тестовой областью; один сквозной случай в `opus_recovery.rs` либо `scalens_cycle.rs`. Production parser [claude.rs:1847](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/claude.rs:1847) менять только при воспроизведённом дефекте. Runtime telemetry в Git не копировать.

**Готовый проект механизма, не применён:**

```text
Fixture metadata: protocol/harness version, дата, сценарий, происхождение.
Очищенные входящие raw stream-json events в исходном порядке.
Ожидаемые исходящие параметры процесса: model, tools, cwd, permissions.
Настоящие call_claude/stream guard и сохранение job/capture.
Проверки: terminal verdict, model identity, запрет/лимит Agent calls,
  сохранение причины и неизвестных затрат, отсутствие нового provider call.
```

Минимальные кандидаты: обычный ход с инструментами; запрещённый Agent/workflow либо превышение разрешённого лимита; поздняя/чужая/отсутствующая identity и отказ/сбой завершения. Для background child событий проверять отказ или явную неоднозначность по контракту Scalens; не импортировать wake-продолжение T3.

**Побочные эффекты.** Fixtures требуют очистки частных данных и обновления при изменении protocol. Излишне точное сравнение текста сделает тесты хрупкими; проверять семантику, важный порядок и framing. Записанный replay не подтверждает текущую работоспособность авторизации, сети и самой модели. Новых живых Opus calls ради корпуса сейчас не нужно; если разрешённой очищенной записи нет, не выдавать синтетическую fixture за реальную.

**Проверка и отклонение.** Сначала один сценарий через текущий fixture-процесс, затем проверка на правдоподобно сломанном варианте guard/parser — например, игнорирование чужой identity. Успех — новый сценарий обнаруживает эту ошибку через настоящий process/receipt путь, сохраняет детерминированность и добавляет ограниченную стоимость gate. Отклонить расширение, если оно повторяет уже равносильную проверку, требует изменения production ради теста или нестабильно зависит от реального времени. Остальные сценарии добавлять только под отдельный инвариант/сбой.

**Ожидаемый эффект:** лучшее обнаружение protocol/lifecycle регрессий и диагностика без затрат подписки. **Уверенность:** высокая в применимости метода, средняя в дополнительной пользе над текущими fixtures.

## 6. Минимальный первый эксперимент и решения пользователя

Первый пакет после рассмотрения — **A, один конфликт `finish`**. В изолированной тестовой области воспроизвести несовпадающее решение: existing `failed` → requested `accepted`; текущий baseline должен показать молчаливое использование старого решения. В прототипе добавить сравнение смыслового judgment и два контроля: одинаковый crash replay и неизменность state при конфликте. Провайдеры не нужны, новые полномочия и services не нужны. При подтверждении исправления пройти затронутые проверки, затем обязательный полный gate проекта перед утверждением реализации.

Следующий отдельный пакет — B с двумя управляемыми процессами и разными sessions как контроль. Первое непосредственное заимствование из T3 для тестирования — D: один очищенный протокольный сценарий через существующий process fixture. C запускать как сравнительный эксперимент; использовать имеющиеся capture/ledger/cost и учитывать всю работу Root, не добавлять новый оценочный сервис.

Открытые вопросы, не блокирующие рассмотрение:

1. Есть ли реальные случаи двух продолжений одной session или несовпадающего capture/finish? Логи определят частоту и приоритет, но не заменят проверку контракта.
2. Какой effective profile должен отображаться в каждом host-сеансе: отдельно requested и observed family/effort/cap? Сначала ограниченная диагностика; глобальные defaults не менять только из-за различий текста.
3. Есть ли разрешённые очищенные raw-записи для replay? Если нет, дождаться обычного разрешённого запуска; Opus пока остаётся выключенным.
4. Нужен ли пользовательский сценарий автоматического wake Root, поток событий или portable handoff? Если да, описать его отдельно по H1 change discipline. Наличие функции в T3 не создаёт полномочий в Scalens.
5. Нужна ли generic acceptance-квитанция с job, проверенным diff и gate evidence? P00 уже делает близкую привязку. Для generic cycle это возможное усиление восстановления, но пока нет данных, что новый документ/схема полезнее текущего ручного Root judgment.

Ни один из пунктов не разрешает автоматическое принятие, merge/push, повышение effort, обход квоты или замену семейства модели. Потенциальный экономический эффект оценивается после принятого результата и учёта всех попыток; численные обещания в этом предложении отсутствуют.
