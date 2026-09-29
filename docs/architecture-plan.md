# Scalens: поэтапный переход к экономному делегированию

**Как читать 30 сентября 2026.** Ниже сохранён план и объём решений 20 сентября,
а не текущая очередь исполнения. Позднейшие реализованные срезы и оставшиеся
пожелания сверены в [аудите сессий](audits/scalens-session-reconciliation-20260930.md);
текущий следующий шаг — в [continue.md](../continue.md). Не заказывать выполненную
работу повторно по старому слову «план». Полная архитектура и H1 этим аудитом
не включаются.

Уточнение 2026-09-20: [единицы опыта и SQLite](architecture-experience.md) фиксируют направленные цепочки участников, первый ограниченный срез и границы использования знаний.

Статус: план уточнён 2026-09-20. Выполнен узкий ремонт Opus и начаты разрешённые полезные пробы; полная архитектура не реализована. Последние ответы владельца и замена фиксированных правил адаптивными — в [адаптивном направлении](architecture-adaptive.md). Основание — [целевая архитектура](architecture.md), [решения](architecture-decisions.md) и [проверенное состояние](architecture-evidence.md).

## Как выдавать задания

Один этап ниже может состоять из нескольких packets. Не отдавать весь документ одному Worker. Root сначала выбирает конкретный пункт, фиксирует source snapshot и публичное поведение, записывает неизменяемую приёмочную проверку и разрешённые файлы. Worker получает только соответствующие модули, контракты, public tests и примеры. Новая product policy не создаётся Worker по догадке.

Предпочитать небольшое сквозное изменение одному полезному сценарию. Refactor проходит на GREEN baseline; новая возможность получает различающий RED. Не требовать RED для отсутствия документа или для заранее неприменимого окружения. Старые receipts, rejected attempts и unknown costs сохраняются. Владелец отдельно разрешил сегодняшние полезные платные пробы Flash и использование Opus. Это не разрешение неограниченной серии, remote Git, deployment или очистки retained worktrees.

Стоимость ниже — относительный инженерный объём, не срок и не обещанный счёт: S — одна локальная ответственность; M — несколько потребителей; L — новый внешний lifecycle и qualification. После первого packet Root уточняет оценку по фактической работе, не масштабирует её по LOC.

## Последовательность и первый полезный выпуск

```mermaid
flowchart LR
  P0["P0: контракты и контроль"] --> P1["P1: доступность и identity"]
  P1 --> P2["P2: preset preview"]
  P2 --> P3["P3: один OpenRouter Worker"]
  P0 --> P4["P4: понятное задание"]
  P3 --> P5["P5: полный цикл и восстановление"]
  P4 --> P5
  P2 --> P6["P6: панель"]
  P5 --> P6
  P3 --> P7A["P7a: ручной сравнительный пилот"]
  P4 --> P7A
  P7A --> P5
  P5 --> P7["P7b: проверка после автоматизации"]
```

Первый промежуточный результат P0–P2: объяснимый read-only выбор по пресету без новых provider вызовов. Первый полезный delegated pilot: минимальные P3/P4 и ручное сравнение P7a существующими командами. Основная инвестиция в P5 следует после него. Панель P6 не блокирует измерение P7; arbitrary graph editor не входит ни в один обязательный этап. Refactor старых модулей вне текущего consumer path не нужен.

## P0. Зафиксировать сценарий, границы и контрольную выборку — S

**Проблема / рекомендация / польза.** Сейчас состояние, roadmap и исторические решения перемешаны в длинных документах. По KNOWLEDGE и architecture.md исполнителю нужен минимальный актуальный reading set. Польза — меньше неверных допущений и измеримый критерий улучшения.

**Модули и поведение.** `README`, `LLM-INDEX`, `continue`, capability manifest, `routing`, `brief`, `learning/cycle`, тесты пилота. Runtime не менять. Сохранить действующую приёмку, legacy route IDs, исторические evidence и паузу для несогласованной реализации.

**Задания.**

1. После необходимых решений D04–D09 зафиксировать один preset и допустимые операции первой пробной задачи: наблюдаемый builder reverse brief, выбранный путь с критиком другого производителя либо без него, затем назначенный принимающий; смена preset только для новых заданий. Открытые параметры объявить блокерами соответствующего запуска, а не нулевыми defaults.
2. Создать короткую таблицу current/proposed/retired с источником для каждой обещанной возможности. Новый документ становится маршрутом чтения; старую историю не стирать.
3. Выбрать 3–4 реальных семейства задач: локальная проверяемая реализация, связанный consumer change, неоднозначный контракт, небольшая правка. Подготовить одинаковые исходные снимки и независимые acceptance criteria.
4. Зафиксировать формат наблюдения полной стоимости и Root work. Не использовать количество строк как знаменатель качества.

**Примеры / ошибки.** Пройденный unit test runner не означает live provider qualification. `completed` не означает accepted. Проверка XML означает проверку определений, не запуск моделей. Ошибочная постановка Root не является слабостью Worker.

**Готовность.** Другой исполнитель может выбрать один packet, назвать exact route, gate и stop conditions без чтения всего архива. Для каждой метрики есть источник или `unknown`. Имеется контроль Astra alone для будущего сравнения, но он не объявлен выполненным заранее.

**Порядок / rollback.** Только документы/fixtures; сначала подтверждённые продуктовые параметры. Старые read routes остаются доступными. Отменяется новая редакция, не исторические наблюдения.

## P1. Разделить route identity, доступность и причину отказа — M

**Сделанная часть, 2026-09-20:** живой ответ подтвердил, что `seven_day_breakdown` описывает доли клиентов. Исправлены его ошибочный разбор и next action; регрессионный тест воспроизвёл RED, затем GREEN; Opus/high реально выполнил поручение. Остальная availability/preset работа остаётся планом. [Свидетельства](archive/2026-09-waves/architecture-pilot-20260920.md).

**Проблема / рекомендация / польза.** `routing::select`, manifest и worker-specific admission совместно решают разные вопросы. До сегодняшнего исправления Opus возвращал `subscription_usage_unknown` на `seven_day_breakdown`. Глобальное объяснение «перелогиньтесь» не различает schema error и истёкшую авторизацию. По architecture/runtime нужен владелец каждого факта и typed errors. Польза — понятно, почему модель не используется, без ослабления правил.

**Область.** `src/routing.rs`, `src/profiles.rs`, `src/opus/claude.rs`, `src/opus/error.rs`; `tests/routing.rs`, `scalens_routes.rs`, `opus_claude.rs`, `opus_policy_profile.rs`. Legacy MCP JSON codes остаются совместимыми; добавочные сведения не меняют смысл старого кода.

**Задания исполнителю.**

1. Внутри Opus adapter описать typed quota observation: окна, единицы, checked time, источник, состояние freshness, ошибка чтения. Полученная 2026-09-20 безопасная fixture подтверждает client-share breakdown; для следующего изменения схемы сначала получить её новое фактическое представление; не читать и не печатать credentials. По одному имени поля не менять parser.
2. Разобрать известные окна по подтверждённой схеме. До исправления `parse_subscription_usage` пытался `parse_window` для всех `seven_day_*`; теперь исключён наблюдённый client-share breakdown. Сохранять проверку всех настоящих окон. Незнакомые поля сохранять в redacted/raw evidence по policy, но не считать автоматически дополнительными процентами. Все действительно ограничивающие окна учитывать.
3. Отделить аутентификацию, extra-usage setting, quota observation и admission decision. Неизвестное обязательное окно по-прежнему блокирует запуск; сообщение указывает observation/schema failure отдельно от auth failure.
4. Ввести read-only route view из действующего manifest и текущих наблюдений: configured identity, capability proof, availability и причина. Не переносить сетевой запрос в `routing::select`.

**Контрактные примеры.** Валидные пятичасовое/недельное окна плюс новое вложенное поле; отсутствующее обязательное окно; utilization вне диапазона; stale observation; enabled extra usage; model mismatch; valid quota, но expired qualification. Отрицательный исход не запускает модель и не создаёт fictitious accepted attempt.

**Готовность.** Существующие tests GREEN; новые fixtures проходят через реального parser consumer. Invalid billing остаётся блокирующим. UI/CLI explanation различает schema drift и exhausted quota. Live Opus preflight отдельно подтверждает результат, если разрешён и доступен; synthetic test не заменяет его.

**Зависимости / переход.** P0. Новый view пока read-only, старый selector остаётся главным. Диагностику Opus можно выделить в отдельный packet: отсутствие исправления не мешает представить этот route как unknown и продолжить dry-run других маршрутов. Для изменения parser сначала fixture и error mapping, затем consumers. Rollback восстанавливает прежний reader без переписывания evidence. Текущий блок не устранять выключением guard.

## P2. Пресеты и объяснимый dry-run выбора — M

**Проблема / рекомендация / польза.** Пользователь не может выразить «сохранить Астру, использовать доступный Opus» иначе чем инструкциями в чате. По architecture.md policy должна иметь один контракт для CLI и GUI. Польза — управляемое распределение подходящей работы.

**Область.** `routing`, `profiles`, manifest, `cli::command_route`; соответствующие routing/profile tests. Предлагаемый `routing/preset` создаётся только вместе с consumer. Не вводить runtime plugin loader.

**Задания.**

1. Root фиксирует schema-v1 preset: objective, exact role candidate IDs, hard constraints, quota reserve, денежные лимиты, concurrency, настраиваемый critic другого производителя и финального принимающего, revision. Проверить manufacturer identity отдельно от gateway при включённой cross-manufacturer review. Различать разрешённый bounded experiment и autonomous production: отсутствие постоянного долларового лимита не отменяет разрешённую пробу, но не означает unlimited.
2. Реализовать pure decision по входным snapshots. Сначала hard filters, потом preferences. Default `legacy` воспроизводит текущую таблицу `select` и её reasons для совместимых запросов.
3. Выдать `selected/blocked` + причины для каждого рассмотренного кандидата, входные digests и expiry. Dry-run не вызывает provider, не резервирует деньги и не создаёт worktree.
4. Добавить versioned config storage с atomic save и expected revision. Одновременное редактирование конфликтует, а не затирает новое значение. Названия будущих CLI subcommands Root закрепляет перед packet; не считать их существующими сейчас.
5. При изменении config показывать до/после решения на 3 тестовых задачах. «Больше Opus» — preference; effort и authority остаются самостоятельными ограничениями.

**Примеры / ошибки.** Opus preferred, но quota unknown → объяснимый отказ. «Экономить деньги» плюс financial quality floor → дешёвый route не допускается. Маленькая правка → Root, если dispatch overhead не оправдан. Просроченный beta route не воскресает. Unknown model/role/parameter отклоняется до сохранения.

**Готовность.** Перестановка разрешённых preference меняет только допустимые назначения. Одинаковые входы дают одинаковое решение. Legacy fixtures сохраняют наблюдаемое поведение. Нельзя запустить технически неисполнимый маршрут. Недостаток статистики эффективности не блокирует первую ограниченную пробу; он отображается как unknown confidence. Stale config save не меняет persisted bytes. GUI и CLI впоследствии используют этот же результат.

**Зависимости / переход.** P1, решения D04/D06/D07/D09. Сначала shadow/dry-run, затем только отдельный opt-in pilot. Запущенные attempts продолжают по frozen revision. Rollback — legacy preset; нет миграции старых receipts.

## P3. Квалифицировать один Flash через OpenCode/OpenRouter — L

**Проблема / рекомендация / польза.** Новый доступный Flash отсутствует в допущенных маршрутах. DSH зашит под direct endpoint, OpenCode connector пока не доказывает полный coding lifecycle. По environment сохраняем рабочий harness; по architecture проверяем поведенческую заменяемость. Польза — первая реальная дешёвая исполнительная ветка для выбранной цели.

**Область.** `worker/opencode.rs` (включая существующие unit tests `command_requires_unique_allowlisted_route_axes` и `token_normalization_discards_unknown_and_negative_values`), `worker/process.rs`, `profiles`, `routing`, manifest, `tests/scalens_routes.rs` и новый integration target `tests/opencode_runner.rs`. Последний предлагается создать: в текущем дереве его нет. `deepseek_runner.rs` проверяет другой connector. DSH direct route и Opus subscription не менять.

**Задания.**

1. Root выбирает exact OpenCode release и точный model `deepseek/deepseek-v4.1-flash` в OpenRouter. OpenCode CLI identifier с provider prefix устанавливается по фактическому каталогу. Закрепить tool/reasoning parameters, credential reference и конечные ресурсы пробного задания; observed provider/upstream и расход логировать. Новые privacy/upstream governance gates для сегодняшних проб не вводить; ключ в logs не включать.
2. Выделить минимальный execution seam вокруг существующего Opus и OpenCode: начать prepared attempt и получить состояние/результат. Session-source registry не расширять до исполнителя. Fake adapter нужен для contract tests, не как доказательство real qualification.
3. Проверить создание fresh session, execution в bounded workspace, continuation после понимания, новый assistant response вместо старого DB row, requested/observed model, tool calls, cache/usage/cost, timeout и recovery. Версии DB schema OpenCode должны быть явными.
4. Сначала один разрешённый response-only/read-only packet. Затем одна разрешённая изолированная write-задача с Root-owned oracle и sentinel вне writable scope. Только после этого включать соответствующую capability и route.
5. Закрепить provider/credential-side ceiling и finite token/time bounds. Если harness не обеспечивает требуемый предел внутренних вызовов, считать hard task cap недоказанным и остановить переход к autonomous write.

**Примеры / ошибки.** Каталог содержит модель, inference недоступен; tools parameter не поддержан; OpenRouter переключил upstream; DB показывает прежний ответ; output пустой после timeout; usage неизвестен; частичный diff существует при потере процесса. Ничего из этого не должно превращаться в accepted execution или бесплатную попытку.

**Готовность.** Contract tests проходят через два адаптера без имитации неподдержанных операций. Live qualification содержит observed exact identity, реальное tool execution, сохранённый результат после reconnect, корректные failure receipts и actual cost evidence. Запрет внешней записи подтверждён действующим sandbox, а не только текстом prompt. Область доступных данных следует текущему разрешению пользователя, без нового обязательного public-only пилота.

**Зависимости / переход.** P2 + разрешённая область D04/D11 + harness D10. Полезные bounded probes уже разрешены; постоянные числовые бюджеты калибруются по ним. Изменение версии/model/upstream требует пересмотра затронутой qualification. Rollback выключает новый route, сохраняет receipts и возвращает прежние доступные пути; не возрождает beta.

## P4. Уменьшить стоимость постановки и ошибки понимания — M

**Уточнение D09/D17:** цель — выбор следующего полезного действия по причине и прогрессу RB, а не постоянный один rebrief. Начать с read-only decision record: причина непонимания, новая информация, предлагаемые clarify/fresh-session/narrow/switch/execute, ожидаемая польза, ресурсный остаток и фактический исход. После проверки добавить исполнение внутри конечного бюджета. Старый runtime cap сохраняется до этой явной замены; подробные случаи находятся в адаптивном направлении.

**Проблема / рекомендация / польза.** `brief.rs` смешивает несколько обязанностей; свободная речь кодируется индексными строками и отвергается за пунктуацию. Смена исполнителя требует слишком много знания о wire grammar. По architecture и verification нужны typed смысловые контракты и независимые примеры. Польза — меньше бессмысленных rebrief и меньше контекста исполнителя.

**Область.** `brief.rs`, `learning/cycle.rs`, `opus/prepared.rs`, canonical skill/reverse-brief reference, Worker skill; `tests/scalens_learning.rs`, `learning_cycle.rs`, `opus_prepared_phase.rs`. Канонические skill bytes меняются только для новых prepared packets.

**Задания.**

1. Первым packet выделить validation/decoding Work Packet в private typed representation. Публичный `brief` facade и legacy `Value`/bytes сохраняются. Не менять все schemas разом.
2. Вторым packet выделить pure brief compilation и understanding mapping validation по причинам изменения. Не создавать отдельный layer только для перенаправления вызова.
3. Root фиксирует новую versioned structured mapping schema. Observation остаётся inert текстом; indices/type/coverage валидируются отдельно. Legacy version читает прежние строки как прежде. Нет молчаливого преобразования подписанных historical receipts.
4. Для одного семейства задач закрепить обязательный короткий reverse brief с discriminating case. Модель должна дать предсказание и consumer consequence; confidence/self-assent не принимается вместо него. Legacy skip не переносить в новый обучающий preset автоматически.
5. Общий semantic contract не должен зависеть от модели. Небольшие model/harness-specific additions компилируются из qualified capability и selected lessons. Не выдумывать «Flash плохо делает X» без наблюдений.

**Примеры / ошибки.** Пунктуация `;` в explanation v2 не является shell execution. Несуществующий oracle index блокирует. Copy oracle verbatim не доказывает понимание. Правильное число с неверным downstream смыслом требует Root correction. Пример отсутствует по контракту — Worker не изобретает его. При конфликте источника остановка, а не выбор удобного значения.

**Готовность.** Golden fixtures исторических packets, compiled digests и errors проходят без изменений. Новая версия принимает безопасную прозу, отвергает неполное mapping и не исполняет текст. Test consumer включает prepare → accept-understanding → execution admission → settle. Сокращение Root/rebrief overhead измеряется отдельно, не выводится из меньшего числа файлов.

**Зависимости / переход.** P0; schema и oracle freeze до Worker. P4 не требует нового провайдера. Включать новый format opt-in для нового packet; rollback прекращает выпуск новой версии, сохраняя reader для уже созданных records.

## P5. Один управляемый цикл, бюджет и восстановление — L, дробить

**Дополнение D12/D13:** peer review optional. Разрешить critic → builder → correction внутри исходного задания без промежуточного хода Астры; один writer и общий ресурсный счётчик. Проверить ложное finding, повтор без прогресса, выход за scope и передачу спора координатору. Дополнительный Opus перед Астрой — сравниваемая цепочка, не обязательный этап.

**Проблема / рекомендация / польза.** CLI/MCP callers вручную связывают route → prepare → start → review → settle. Provider success и сбой записи результата легко смешать. Пользователь не видит единый статус. По runtime нужны owner, явные эффекты и recovery. Польза — меньше ручной координации и повторных платных вызовов.

**Область.** `learning/cycle`, `opus/jobs`, `jobs/state`, `opus/prepared`, execution seam P3, CLI/MCP consumers; storage admission сохраняется. `registry` не становится владельцем execution. Тесты: `opus_jobs_fsm`, `opus_failures`, `learning_cycle`, `storage_mcp`, adapter contract suite.

**Задания по порядку.**

1. Создать сценарную operation, связывающую существующие handles, frozen decision и prepared object. Сначала провести один fake-backed vertical slice через настоящий consumer; не переписывать storage слои и не объявлять fake provider готовым.
2. Добавить revisioned run record только для недостающей связки, с отдельными execution, acceptance и settlement outcomes. Существующие job statuses не переименовывать. `provider completed` отображается как «ждёт проверки».
3. Выделить atomic budget reservation для параллельных запросов. Денежные целые единицы, валюта, период, цена estimate vs charge и неизвестные списания задаются Root. После timeout не освобождать резерв как нулевой расход без reconcile. Budget store не перезаписывает provider usage.
4. Проверить и закрыть воспроизведённые crash gaps submission/key-index/launch/delivery. Сначала fixture отличает баг от корректного unknown. Для недостающей атомарности выбрать одного durable owner; transactional outbox только для конкретного эффекта, которому это нужно.
5. Settlement повторять по тем же IDs и evidence. Не запускать Worker повторно при сбое записи learning. Восстановленный artifact снова проходит ту же приёмку.
6. Общую cancellation capability добавлять отдельным packet только после доказательства adapter semantics. До этого честно показывать unsupported; просьба отменить и факт остановки различаются.

**Примеры / ошибки.** Два пакета одновременно видят последний доллар; duplicate request с другим body; restart после provider success, но до receipt; late result от заменённого writer; corrupt один job в overview; process потерян без certainty о внешнем effect; quota reset наступил, но старое разрешение не даёт автоматически продолжать платную работу.

**Готовность.** Один CLI/MCP сценарий выдаёт воспроизводимый status и next action. Fault injection/replay не дублирует подтверждённый provider запуск и не теряет usage. Corrupt record виден отдельно и не маскируется успешным агрегатом. Все важные переходы имеют события с run/attempt/command IDs. Неподтверждённый эффект остаётся unknown. Existing containment/storage regressions GREEN.

**Зависимости / переход.** P3/P4 и ручной пилот P7a, решения бюджета и смены preset. Полную автоматизацию начинать, когда пилот показал полезный класс задач либо конкретные потери ручной координации, которые P5 должен устранить. Write path один; dual-write старого и нового independent stores запрещён. Вначале новый run record ссылается на legacy evidence. При rollback остановить новые submissions, закончить или явно recover уже начатые; не запускать второй controller над ними.

## P6. Небольшая панель поверх тех же решений — M, frontend отдельно

**Проблема / рекомендация / польза.** Существующий egui Preview показывает sessions, но не объясняет экономику и выбор очередной задачи. По architecture UI должен быть consumer, по runtime stale data надо обозначать. Польза — управлять нагрузкой без редактирования внутренних policy и читать причину блокировки.

**Область.** Существующий `ui.rs` и read-only presentation module поверх P2/P5; `tests/ui_contract.rs`, `refresh_contract.rs`, `novice_journey.rs`. Web вариант потребует local HTTP surface и отдельного решения D14, а не смены backend.

**Задания.**

1. Root фиксирует один status snapshot contract: revision, observed time, preset, tasks, exact route, availability, budget с provenance, gate и Root verdict. Сначала CLI reader проходит этот контракт.
2. Панель показывает snapshot и freshness. Переключение preset вызывает ту же validate/save operation, что CLI; конфликт ревизии не скрывается. Панель не редактирует runtime ledger напрямую.
3. Подтверждённая схема получает стрелки только из ConnectionProof после успешных тестовых транзакций; отдельно видны pending/error назначения. Смена config/model/effort/контракта инвалидирует затронутые доказательства. Проверить отсутствие стрелки при failed/stale proof, её появление после успешной проверки, а также end-to-end сценарий всей схемы. Renderer не запускает inference и не подменяет проверку.
4. Для web выбрать loopback-only local server, проверяемый same-origin/CSRF доступ, отсутствие secrets в response, snapshot refresh после reconnect. В первом варианте допустим polling с версией; WS вводить только при реальной необходимости.
5. Preset dropdown и поля резервов предшествуют drag-and-drop. Предварительный preview показывает, какие типы задач сменят исполнителя и почему.

**Примеры / ошибки.** Красивый граф без qualification; connection stale; открыты две панели; preset изменился в CLI; delivered, но review ещё не было; токены известны, деньги неизвестны. UI не закрашивает всё зелёным и не превращает unknown в 0.

**Готовность.** Пользователь может выбрать preset и объяснить назначение одной задачи. Reload/reconnect восстанавливает состояние. Renderer не инициирует запуск. Consumer test проверяет backend fact → label/action availability; визуальный smoke отдельно проверяет понятность. Runtime decisions CLI/GUI совпадают.

**Зависимости / переход.** Read-only часть после P2, live progress после P5. D14 определяет egui/web. Не менять session archive/delete behavior. Rollback UI никак не меняет run records.

## P7. Доказать полезность процесса и адресных уроков — M + бюджет вызовов

Этап разделён на P7a и P7b. P7a проводится вручную существующими командами после минимальной квалификации P3 и постановки P4, без GUI и нового controller. Его задача — проверить экономический смысл до основной инвестиции в P5. P7b повторяет сравнение после автоматизации, чтобы проверить, что автоматизация действительно уменьшила overhead. Критерии результата и учёт расходов одинаковы в обоих случаях; выбранная review policy записывается отдельно, ручной пилот не обходит технический admission.

**Проблема / рекомендация / польза.** Существуют пилоты и множество observed mistakes, но нет достаточного контроля полной стоимости. По verification нужна различающая причинная проверка. Польза — решить, какие элементы оставить, а какие отключить.

**Область.** Existing learning/critic/evidence contracts, новые pilot artifacts вне Git для чувствительных runtime данных; в Git — рубрика и обезличенная методика. Не добавлять второй learning store и автоматическую promotion.

**Задания.**

1. Сначала реальные небольшие задачи Shifter, Deep Legal или Scalens: изучить misunderstandings и улучшить постановку. Сохранить контроль Astra alone с начала, но окончательное сравнение проводить на новых held-out задачах после заморозки brief policy. A — Astra alone; B — выбранный delegated path; C — B с одним изменением постановки, усилия reasoning, RB или peer review. Сравнение с критиком и без него разрешено последним решением владельца. Фактически применённые controls каждой попытки сохраняются.
2. Одинаковые frozen snapshots, критерии и полномочия; независимые sessions; порядок маршрутов чередовать. Проверяющий не получает метку желательного победителя. Учитывать провалы, Root rescue, прекращённые attempts и время пользователя.
3. Отдельно оценить выбранного cheap critic: найденные реальные дефекты до Root, ложные findings, пропущенные defects, стоимость и Root review saved. Посчитать first-pass builder до critic и first-presentation acceptance Астры после critic отдельно; промежуточные repairs не исчезают. Другой производитель не является доказательством независимости ошибок.
4. Выбрать один повторяющийся attributed failure. До действия сохранить прогноз изменения качества, Root work, времени и денег с uncertainty; после — фактическое изменение. Считать ошибку прогноза на новых задачах, не подгонять прошлые predictions. Для явной ошибки доступа не требуется многократно воспроизводить дорогой отказ. Проверить deterministic guard либо scoped instruction на отложенном случае. Урок не просто должен быть вставлен: должен уменьшить downstream mistakes с учётом overhead.
5. Решение по каждому механизму: retain, narrow, defer, retire. Посчитать отдельно разовую стоимость настройки постановки и последующую стоимость её применения; определить точку окупаемости только при положительной экономии и сопоставимых единицах. Полезность выбранной review policy пересматривается по данным; всегда обязательная критика отменена владельцем. Малая выборка даёт рабочую гипотезу, не абсолютный рейтинг моделей. Quality regression нельзя компенсировать дешёвой средней ценой.

**Готовность.** Есть наблюдаемые Root tokens и их происхождение, полная стоимость доступных attempts, неизвестные величины показаны явно, результаты по семьям задач. Выпуск выбранного preset разрешается только после соответствующего Root решения. Пользователь видит, какую экономию действительно наблюдали и чего ещё не знаем.

**Зависимости / переход.** P7a: минимальные P3/P4, бюджет D04 и материал D08. P7b: P5. P6 необязателен. Если экономия не подтверждается, оставить простейший работающий B/Root path, остановить усложнение и сохранить данные. Если полезен только один класс, включить только его.

## Сквозная матрица приёмки

| Сценарий | Главное обязательство | Потребитель / проверка |
|---|---|---|
| Выбор preset | Safety/quality/authority важнее preference | pure routing + CLI dry-run fixtures |
| Смена model/provider | Новый exact route и контекст не наследуют чужую qualification | adapter contract, prepared identity tests |
| Недопонимание | Верное предсказание и смысл, не только форма JSON | Root rubric + structured mapping tests |
| Два задания с бюджетом | Общий остаток нельзя потратить дважды | atomic reservation concurrency test |
| Потеря соединения | Retrieve того же job, не повторная генерация | crash/replay через реального consumer |
| Задание завершено | Delivered отдельно от accepted/settled | status projection and learning settlement |
| Память ошибок | Только применимый опыт; cause и authority сохранены | existing namespace/lesson tests + holdout |
| GUI | Отображает один источник фактов | snapshot → labels/actions test, user walkthrough |

## Проверки и дисциплина перехода

Из корня репозитория текущая aggregate command — `./scripts/check.sh`. Она запускает форматирование, doctor, Rust tests, Clippy, release, validators, activation check и XML definitions. Она не доказывает live provider access или экономику. Команды отдельных Rust integration tests выполняются через `cargo test --manifest-path apps/session-command-center-preview/Cargo.toml --test <существующий target>`; перед packet выбрать точный target из `tests/`, не придумывать его.

Перед каждым этапом: source snapshot, status, релевантный GREEN baseline, общие invariants. После изменения: targeted tests; полный gate до объявления этапа завершённым. Schema migration получает old-reader/new-reader fixtures и recovery case. Feature flag нужен только для реального coexistence; у него есть owner и условие удаления.

Полезный первый implementation packet после решений: P1 read-only availability view и честная диагностика unknown; затем P2 preset selector. Исправление quota parser нужно только для восстановления Opus и требует наблюдённой fixture. Не начинать с переносов всех файлов, собственного harness или графического редактора.
