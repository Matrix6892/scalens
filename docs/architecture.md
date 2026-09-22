# Scalens: архитектура экономного делегирования

Уточнение 2026-09-20: [единицы опыта и SQLite](architecture-experience.md) фиксируют направленные цепочки участников, первый ограниченный срез и границы использования знаний.

Статус: целевая архитектура, уточнена 2026-09-20. [Адаптивное направление](architecture-adaptive.md) фиксирует последние ответы владельца. Разрешены сегодняшнее восстановление Opus и полезные ограниченные пробы; полный переход остаётся планом.
Читатель: владелец продукта и исполнитель следующего ограниченного изменения.
После чтения исполнитель должен выбрать этап из [плана](architecture-plan.md), найти контракт и проверки, не проектируя всю систему заново.

## 1. Назначение и границы

Scalens помогает сильной модели поручать подходящую работу другим моделям и принимать проверенный результат. Польза архитектуры — меньший контекст для каждого изменения, меньше ошибок передачи задания, меньше повторной работы Root и объяснимое распределение нагрузки.

Владелец продукта 2026-09-20 выбрал:

- сначала сохранять лимит Астры при сохранении качества, расходы Flash ограничивать бюджетом;
- управлять пресетами «беречь Астру / использовать Opus / экономить деньги» и лимитами;
- первая версия предназначена для личной работы в Codex, с конфигом и небольшой панелью;
- дешёвый критик другого производителя — включаемая опция; её пользу и возможность прямого общения с исполнителем исследуем по данным;
- изменение пресета действует только на новые задания, текущие сохраняют прежние правила;
- использовать reverse brief для выявления причин непонимания и адаптивно выбирать следующий шаг; не обещать приёмку всегда с первого раза;
- полезные ограниченные измерения на реальных задачах разрешены сейчас; числовые постоянные бюджеты определить по результатам.

Актуальные решения находятся в [реестре](architecture-decisions.md). Сегодня разрешены ограниченный ремонт Opus и полезные пробы Opus/Flash. Это не активация всей будущей архитектуры. Старые Product Alignment/ADRs действуют в части, не изменённой явными ответами владельца; historical receipts не переписываются.

Ближайший сценарий: выбрать пресет → получить объяснение выбора исполнителя → подготовить одно задание → проверить понимание при необходимости → исполнить → проверить → принять/вернуть → сохранить стоимость и полезный опыт. GUI редактирует и показывает этот же сценарий. Нет отдельного «визуального» движка правил.

## 2. Что существует сейчас

Основание: локальное дерево на HEAD `a553502c126879ddbefaa96fd44689b75b956df3` с уже существующими незакоммиченными изменениями. Это не аудит одного чистого коммита. Источники, внешние исследования и ограничения проверки перечислены в [evidence](architecture-evidence.md).

| Ответственность | Код и реальный потребитель | Состояние / наблюдение |
|---|---|---|
| Выбрать исполнителя | [routing.rs](../apps/session-command-center-preview/src/routing.rs), `select`; потребитель `cli::command_route` | `WorkClass` задаётся вызывающим кодом. `substantive` закреплён за Opus/high, consequential — Opus/xhigh, `simple_checked` — дешёвая ветка. Это исполняемая статическая policy, не прогноз успеха |
| Идентичность и допуск маршрута | [profiles.rs](../apps/session-command-center-preview/src/profiles.rs), [manifest](../plugins/scalens/assets/capability-profiles.json), `brief::route_identity`, `worker::deepseek::dispatch_admission` | Каталог и код совместно ограничивают допустимые сочетания. Дешёвый старый beta Flash выключен; новый OpenRouter Flash не является его заменой по имени |
| Задание и понимание | [brief.rs](../apps/session-command-center-preview/src/brief.rs): `validate_packet`, `compile_brief_for_role`, `validate_understanding` | Один файл совмещает wire-проверки, загрузку маршрута, skills, компиляцию prompt и receipts. Проверяет структуру; смысл и достаточность примеров оценивает Root |
| Подготовка и settlement | [learning/cycle.rs](../apps/session-command-center-preview/src/learning/cycle.rs): `LearningCycle::prepare`, `settle`, `PreparedDelegation` | Сильная связка packet/route/skills/источник/receipt через digests. Публичный тип пока оборачивает `serde_json::Value` |
| Уроки и доказательства | [learning/mod.rs](../apps/session-command-center-preview/src/learning/mod.rs), [confidence.rs](../apps/session-command-center-preview/src/learning/confidence.rs), [store.rs](../apps/session-command-center-preview/src/learning/store.rs) | Активные подходящие уроки выбираются по точной области. Превышение лимита/4096 bytes блокирует подготовку. `active` означает trial, не доказанную полезность. Routing recommendations оставляют решение Root |
| Исполнение Opus | [opus/mod.rs](../apps/session-command-center-preview/src/opus/mod.rs), [prepared.rs](../apps/session-command-center-preview/src/opus/prepared.rs), [claude.rs](../apps/session-command-center-preview/src/opus/claude.rs) | Подписка, preflight, prepared-фазы, session/worktree, права и наблюдаемая модель. Не смешивать с транспортом OpenRouter |
| Долговечные задания | [opus/jobs.rs](../apps/session-command-center-preview/src/opus/jobs.rs), [jobs/state.rs](../apps/session-command-center-preview/src/opus/jobs/state.rs) | Один `request_key` защищает повторную отправку. Lease определяет потерю владельца. `completed` — завершение provider job, не приёмка результата |
| Другие исполнители | [worker/luna.rs](../apps/session-command-center-preview/src/worker/luna.rs), [deepseek.rs](../apps/session-command-center-preview/src/worker/deepseek.rs), [opencode.rs](../apps/session-command-center-preview/src/worker/opencode.rs), [process.rs](../apps/session-command-center-preview/src/worker/process.rs) | Разные request/receipt/error contracts. OpenCode умеет один запуск и восстановление нового ответа из durable DB, проверяет pinned model; это ещё не квалификация Flash через OpenRouter |
| Session Preview | [lib.rs](../apps/session-command-center-preview/src/lib.rs), [registry.rs](../apps/session-command-center-preview/src/registry.rs), [ui.rs](../apps/session-command-center-preview/src/ui.rs) | eframe/egui, SQLite registry и snapshots. `SessionSourceAdapter` занимается чтением/действиями с сессиями. `DurableJobAdapter` — узкий recovery seam, не универсальный исполнитель |
| Локальная доставка P00 | [p00.rs](../apps/session-command-center-preview/src/p00.rs), [trusted_git.rs](../apps/session-command-center-preview/src/trusted_git.rs) | Ограниченный доказанный путь до локального commit. Не prerequisite для read-only router preview, не remote delivery |

Стек сохраняется: один Rust package/binary, serde, fs2, rusqlite, thiserror/anyhow, синхронные bounded process adapters; eframe для существующего Preview. TypeScript/Effect t3code не становятся вторым backend. Web frontend потребует отдельно согласовать узкое исключение из текущей проверки «нет JS/TS product runtime».

### Сохранить удачные решения

1. Единственный владелец финальной приёмки; Worker не принимает собственную работу.
2. `PreparedDelegation` и неизменяемые binding/digest; новый config не переписывает старый attempt.
3. Чистые функции policy и FSM. `opus::policy` не вызывает сеть или процессы; `jobs::state` владеет переходами.
4. Unknown не превращается в zero, success, permission или verified model.
5. Отдельные execution/preservation state, исходные transcript bytes, независимые потребительские проверки.
6. Idempotent request key, сохранённые отказы и расходы, real containment, source и oracle вне writable поверхности Worker.
7. Урок, правило безопасности и инженерная инструкция — разные сущности; память не может ослабить ограничения.

## 3. Целевые модули и направление зависимостей

Это логические ответственности внутри модульного монолита, не требование сразу создать семь crates или сервисов.

```mermaid
flowchart TB
  U["Codex / CLI / небольшая панель"] --> C["Сценарий задания"]
  C --> R["Выбор маршрута и ресурсов"]
  R --> A["Каталог и наблюдения доступности"]
  C --> B["Подготовка задания и понимание"]
  B --> L["Выбор применимых уроков"]
  C --> X["Исполнение через адаптер"]
  X --> H["Claude Code / OpenCode / Codex / DSH"]
  C --> V["Проверка и решение Root"]
  X --> E["Факты попытки и стоимость"]
  V --> E
  E --> L
  C --> P["Представление состояния для UI"]
  E --> P
```

Схема иллюстрирует ответственность, не доказывает работающие соединения.

| Модуль | Небольшой интерфейс и владелец | Что скрыто внутри |
|---|---|---|
| Catalog / Availability | Получить exact route и наблюдение с `observed_at`, expiry, provenance, `available/unavailable/unknown` | Provider/harness/version, capabilities, read/write proof, endpoint, наблюдения тарифа/квоты. Catalog хранит факт допуска; availability владеет свежестью наблюдений |
| Routing | Чистый `decide(task, preset_revision, catalog_snapshot, resource_snapshot) → decision or blocked` | Фильтры, выбор среди разрешённых кандидатов, причины отказа, fallback policy. Не разбирает HTTP provider payload и не запускает модель |
| Task preparation | Существующий `prepare` и принятие understanding; владелец packet/контракта — Root | Применимые lessons, bounded context, версия prompt, public checks и private gate handles. Компилятор задания не выбирает произвольный новый маршрут |
| Execution | `start(prepared, request_key)`, `inspect(handle)`; дополнительные операции только при proven capability | Provider-specific CLI/session/result decoding, liveness, cancellation/recovery. Адаптер не принимает код и не меняет routing policy |
| Acceptance | Зафиксированные criteria + evidence → Root verdict | Cheap critic findings являются входом; success команды, согласие моделей или JSON receipt не являются автоматической приёмкой |
| Evidence / Learning | Записать наблюдение идемпотентно; выбрать применимые lessons; оценить trial | Стоимость всех попыток, причины ошибок, сравнимые cohorts. Raw receipts сохраняются; нормализованная read model производна |
| Presentation | Получить snapshot/revision и объяснение; отправить валидируемую команду | CLI и GUI не пишут JSON ledger/SQLite прямо и не воспроизводят routing if/else |

Session registry, snapshots и storage lifecycle остаются владельцами собственных данных. Их не переносить в общий execution store только ради одинаковых слов `session` и `state`. P00 остаётся optional consumer принятого результата. Старые CLI/MCP entry points сохраняются и постепенно вызывают те же операции сценария.

## 4. Роли, модели и пресеты

Роль — обязанность: planner, builder, critic, acceptance owner. Модель — конкретный исполнитель. Harness — программа, которая ведёт tool loop, контекст и сессию. Различать производителя модели (DeepSeek/OpenAI/Anthropic), gateway (например OpenRouter) и serving provider внутри gateway. Смена endpoint не делает две модели разными производителями. Capability — проверенная возможность этого сочетания. Ни роль, ни название модели сами не дают filesystem authority.

Пользователь назначает модели на роли свободно среди технически исполнимых сочетаний. Опыт эффективности — отдельный слой рекомендаций, а не разрешение первой пробы. Review policy выбирает direct acceptance, cheap peer review либо peer + Opus перед финальным принимающим. Когда включён cross-manufacturer review, производитель критика отличается от исполнителя. Критик передаёт findings исполнителю; исправления внутри frozen scope не требуют промежуточного хода Астры. Новый scope, спор о контракте и исчерпание ресурсов возвращаются ответственному координатору. Детальные сигналы выбора и метрики — в адаптивном направлении.

`meta-orchestrator` в первой версии — функция выбора policy/preset у текущего Root и чистого routing-модуля. Вторую постоянно думающую LLM над Root не создавать. Анализ и постановку можно позже делегировать, но Root остаётся владельцем принятого задания. Иначе добавляется полный дополнительный круг контекста до доказательства его пользы.

Минимальный будущий preset: `id`, `revision`, objective, предпочтения маршрутов по роли/классу, разрешённые exact routes, ресурсные резервы, денежный бюджет, concurrency limit и review policy. Секреты в preset не хранятся. Формат versioned JSON расширяет существующий manifest; произвольный DSL и исполняемые плагины не нужны.

Приоритет правил:

1. Обязательства задания, разрешённые операции и техническая совместимость. Первая ограниченная проба может иметь неизвестную эффективность; накопленная репутация модели не является техническим допуском.
2. Доступность и обязательные резерв/бюджет, проверяемые снова перед запуском.
3. Требования задания: неоднозначность, связь с другими модулями, проверяемость, цена ошибки.
4. Предпочтение пользователя и измеренный опыт среди оставшихся кандидатов.
5. Если подходящих нет — объяснимый `blocked`, предложение упростить/отложить/изменить ресурсный план. Нельзя молча понижать quality floor.

Дешёвый маршрут не должен быть ограничен только коротким кодом: большой механический пакет с хорошей проверкой может подойти ему. Маленькое изменение финансовой семантики может не подойти. Новый класс не объявлять подходящим по самооценке модели.

Слайдер «больше Opus» изменяет preference между допустимыми назначениями. Это не обещание точного процента токенов, не переключатель security/effort и не способ тратить неизвестную квоту. UI показывает «Opus предпочтителен, но сейчас недоступен: quota observation unknown».

Принятая политика применения пресета: только к новым заданиям; ранее подготовленные/запущенные packets сохраняют frozen revision, уже составленная очередь не переписывается молча. Смена исполнителя после начала требует отдельного handoff с проверенными артефактами, новым подготовленным заданием и доказанным завершением/остановкой предыдущего writer.

## 5. Контракты, упрощающие работу менее сильной модели

### Decision record

Предлагаемый schema-v1 record содержит: task/packet ID, input digests, preset revision, exact requested route, work classification с источником, причины допуска/отказа кандидатов, срок годности availability, budget reservation handle и статус `selected/blocked`. Отдельно хранится observed identity после исполнения. `selected` не означает, что запуск уже произошёл.

### Prepared task

Сохранить действующий Work Packet и wire formats. Новые типизированные внутренние представления не сериализовать поверх исторических bytes. В typed compiler переходить по одной операции с golden tests текущих digests, ошибок и receipts. Нельзя исправлять исторические `sol_*`, `orch-worker`, model IDs или переписывать evidence задним числом.

Задание исполнителю содержит: пользовательский результат, scope, реальный producer/consumer, исходные факты, допустимую свободу реализации, happy/negative/boundary examples, public check commands, именованный запрос недостающего факта. Не загружать все рекомендации или весь evidence register.

Reverse brief используется для проверки неоднозначности, а не пересказа. Пример: «settled=1000, reserve=300, pending=200; сколько доступно и что читает consumer после replay?» Ожидание берётся из контракта до ответа Worker. В новом обучающем пилоте reverse brief обязателен для delegated builder: это наблюдение того, что он понял, до кода. В legacy runtime skip определяется `understanding_policy`/`effective_understanding_policy`; supplied boundary требует understanding. Для сегодняшней проверки Flash использован отдельный RB перед review; будущая глубина и число уточнений выбираются адаптивно. Действующий legacy validator не считается уже заменённым.

Текущая грамматика `verification_plan` запрещает даже точку с запятой в свободном пояснении. Предлагается структурированный mapping во внутреннем типе/новой версии: deliverable index, oracle index, relation, observation text. Никакое observation text не исполняется. Старый parser и schema остаются совместимыми. Конкретная версия и round-trip находятся в этапе P4.

### Adapter result

Общий нормализованный результат содержит requested/observed route, attempt/job/session handles, состояние исполнения, artifact handles, observed usage, uncertainty и typed error. Provider-native JSON и неизвестные поля сохраняются как raw evidence. Типы `Delivered` и `Accepted` не объединяются.

Ошибка на seam содержит `code`, безопасное сообщение, stage, retry classification, `effect_state` (`none_proven/present/unknown`), evidence handle и next action. Различаются auth, quota exhausted, quota observation unavailable, identity mismatch, malformed output, containment failure, provider timeout и settlement failure. Текст «повторите login» не должен быть единственной реакцией на новое поле схемы quota.

## 6. Владение состоянием и восстановление

Не переписывать действующие FSM. Следующая таблица задаёт семантику будущего сценария поверх jobs, не новый enum, который нужно вставить во все legacy records.

| Состояние + событие | Условие | Новое состояние / эффект | Ошибка и восстановление |
|---|---|---|---|
| Draft + prepare | Контракт и route valid | Prepared, связанные inputs | Blocked с причиной, provider не вызывается |
| Prepared + understanding | Policy requires | Understanding pending | Нет editing authority |
| Understanding + Root accept | Receipt соответствует frozen inputs | Ready to execute | needs_context/conflict остаются непринятыми, ограниченный rebrief |
| Ready + start | Свежий допуск, budget reservation, writer lease | Launch recorded → running | Неизвестный исход запуска требует reconcile; не повторять provider call вслепую |
| Running + disconnect | Job handle существует | То же задание, inspect/recover | Потеря соединения не означает отмену |
| Running + result | Identity/containment подтверждены | Delivered → review pending | Неверная identity/receipt — rejected attempt с расходами |
| Review + findings | Остался correction budget | Исправление в допустимой сессии | Новый scope/route требует нового packet |
| Review + accept/reject | Root oracle/rubric исполнен | Verdict persisted → settlement pending | Ошибка записи учёта не требует повторно генерировать artifact |
| Settlement pending + retry | Тот же verdict/evidence ID | Settled идемпотентно | Сохранить неполный учёт и unknown cost |
| Running + cancel request | Adapter умеет отменять | Cancel requested | Cancelled только после подтверждения; текущая версия не обещает общий cancel |

Новая durable orchestration record допустима только если связывает уже существующие handles и закрывает доказанный crash gap. Не копировать всю историю model sessions. Локальный writer/transaction владеет записью; UI получает read projection. Для нового multi-file commit сначала выбрать единый durable owner или атомарную транзакцию, а не считать последовательность rename общей транзакцией.

Особые испытания: crash между записью job и key-index, после launch до регистрации ответа, после provider success до settlement; поздний результат после замены worker; duplicate command; stale UI revision. Existing `jobs::get` правильно не считает heartbeat silence доказательством смерти. Это сохраняется.

## 7. OpenRouter и расширяемость

Рекомендация для исследования первой новой связки: `Scalens → OpenCode → OpenRouter → exact Flash`. OpenCode уже предоставляет tool loop; модель по API сама по себе не читает файлы и не запускает тесты. Потребуется квалификация именно сочетания версии harness, настроек инструментов, endpoint, model и прав.

Варианты и цена:

- OpenCode: документированное подключение OpenRouter и существующий адаптер Scalens. Нужно проверить создание/возобновление session, upstream attribution, расходы, stop/budget, sandbox; нынешний recovery connector не объявлять готовым end-to-end Worker.
- DSH: сохраняет знакомый harness, но Scalens сейчас проверяет direct endpoint, domain и старую beta identity. Простая замена base URL несовместима с этими контрактами; нужен новый route и квалификация.
- Native Codex child: удобен контекстом host, но имеющийся набор инструментов этой задачи Flash не предлагает. Catalog/прокси не доказывают live route. Не менять подписанный bundle и root provider ради эксперимента.
- Прямой OpenRouter HTTP: малый путь для ограниченной текстовой оценки; для coding Worker пришлось бы поддерживать собственные tools, session/recovery, containment и бюджет. Сейчас не строить новый harness.

OpenRouter может выбирать upstream и делать fallback. Сегодня логируем известные provider/model/upstream и расходы; нового обязательного процесса публичности данных или фиксации поставщика не вводим. Для последующих точных сравнений изменение upstream учитывается как фактор. Неизвестный serving provider обозначается явно, не выдумывается. `max` разных harness не считать одинаковым reasoning без доказательства; запрошенный и подтверждённый режим различать. Ключ хранится локально, не в документе или чате.

Plugin в первой версии означает зарегистрированный адаптер с проверенным контрактом и декларативный preset. Динамическая загрузка чужого кода, marketplace, arbitrary graph execution и универсальная межъязыковая plugin ABI отложены.

## 8. Обучение, качество и стоимость

Learning loop: observed failure → Root attribution → scope/cause → дешёвое предотвращение → проверка на новом/отложенном случае → bounded trial → retain/narrow/retire. Причины `Worker/brief/source/oracle/harness/environment/Root` не смешиваются. Хорошая задача не компенсирует любой недостаток способности модели; routing иногда должен оставить решение сильной модели.

Если ошибка детерминирована, полезнее добавить проверку у владельца контракта, чем постоянный абзац в prompt. Если это поведенческая особенность, выбирать короткую инструкцию по задаче и exact identity, сохраняя стоимость. Изолированные истории не становятся универсальным рейтингом модели. Более широкое обобщение допустимо только как новая проверяемая гипотеза; нынешние namespaces не ослаблять для ускорения накопления статистики.

Раздельно учитывать: Root tokens/cache, Worker tokens/cache, observed API charges, list-price estimates, account quota observations, время, human interventions, corrections, rejected attempts, escaped defects. Нельзя складывать cached input второй раз. Разница account quota до/после не измеряет задачу при параллельной работе. Token proxy полезен, но не обещает точную экономию лимита Астры.

Денежный admission будущей автоматизации учитывает понимание, builder, выбранный review path, исправления и приёмку. Расход и предполагаемая цена различаются; unknown не означает 0. Сегодня владелец разрешил полезные пробы без отдельного согласования долларового потолка: ограничиваем число ходов, токены и время, сохраняем фактические наблюдения. Это не обещание реализованного hard dollar cap. Атомарные reservations и строгое внешнее enforcement остаются отдельным этапом, когда потребуется автономная серия.

Проверка гипотезы: сначала улучшить постановку на реальных задачах, затем сравнить варианты на новых задачах с одинаковыми исходниками и требованиями. A — Astra alone; B — выбранный delegated path; C — B с одним изменением: effort, краткий пример, новый RB или peer review. Вариант без критика теперь разрешён для сравнения: прежнее требование обязательной критики отменено. Наблюдение одной удачной задачи — начало опыта, а не доказательство универсальной экономии. Методика прогнозов, их проверки и увеличения размера задач — в адаптивном направлении.

Отдельные метрики: understanding first-pass; builder artifact first-pass до critic; first presentation accepted by Astra после critic; все repair turns и Root rescue; дефекты после acceptance. Цель «Астра принимает с первого раза» не означает «Worker сделал без исправлений». Стоимость разработки улучшенного brief учитывается отдельно от его последующего применения: точка окупаемости N = дополнительные затраты настройки / экономия на новой принятой задаче, только если экономия положительна и единицы сопоставимы. Не сводить доллар и quota proxy в выдуманную общую валюту. Ориентир 30% снижения Root tokens — кандидат для согласования, не прогноз и не уже принятая планка.

## 9. Панель и доказательства

Первая панель: preset/revision, точный route, роль, состояние, причина назначения/блокировки, свежесть quota, reserved/spent/unknown budget, результат gate и отдельный Root verdict. Конфиг и панель используют один validator и одну routing decision.

GUI является последним проверяемым звеном: в подтверждённой схеме стрелки выдаются renderer только после успешных тестовых транзакций для exact config/dependency revision. Изменение значимой зависимости инвалидирует затронутое свидетельство; непроверенные назначения видны в отдельном pending/error списке. Для всей схемы нужен также сквозной проверочный сценарий. Контракт ConnectionProof и правила повторной проверки описаны в адаптивном направлении.

Сначала read-only projection и выбор из небольшого числа проверенных presets. Drag-and-drop — позднее представление ограниченных допустимых композиций. Произвольные циклы агентов добавляют проблемы termination, budget, authority и correlated review. Их не включать в первый продукт.

## 10. Применимость рекомендаций

| Рекомендация | Решение здесь | Проверка / этап |
|---|---|---|
| Глобальный AGENTS: артефакт → сценарий → эффект | Документы ведут к сравнению принятых задач, а не к числу модулей | P0, P7; карточки решений |
| architecture.md: локальность, ответственность | Routing не разбирает provider quota; UI не выбирает route; adapter не принимает результат | P1/P2/P3/P6, consumer contracts |
| architecture.md: глубокий модуль / заменяемость | Общий execution seam только вокруг Opus и OpenCode; остальные подключаются после contract suite | P3/P5, одинаковые fixtures и реальные qualification runs |
| runtime.md: минимальная FSM | Сохранить существующие FSM; связать delivery/acceptance/settlement без ложного success | P5, crash/replay cases |
| runtime.md: внешние эффекты и причины | Durable IDs, no blind retry, typed failure stage/effect certainty | P1/P5 |
| verification.md: независимые ожидания | Root oracle, consumer tests, source-bound reverse brief; схема не заменяет тест | P4/P7 |
| environment.md: сохранять стек и рабочие команды | Rust monolith, текущий lockfile/check.sh; выбор web frontend отдельно | Все этапы; P6 decision |
| KNOWLEDGE.md: меньше обязательного контекста | Карта узких reading sets, executable examples, один canonical contract | P0/P4/P7 |

Не применяем без отдельной причины: микросервисы, новый async framework, event sourcing всего приложения, FSM для чистой линейной функции, trait на каждую структуру, property tests без реального инварианта, тотальный перенос кода t3code, переименование legacy fields, универсальная модель «все агенты взаимозаменяемы». Их стоимость сейчас не связана с доказанной пользой. Cheap critic — опция по последнему решению пользователя; полезность его включения и дополнительных уровней review измеряется.
