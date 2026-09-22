Статус Root: проверенный по источникам проект корпуса, НЕ исполнимые тесты. Полные валидные fixture records ещё нужно построить и прогнать через текущий CLI. Три недоставленных пакета завершились max-tokens; повтор с теми же параметрами не рекомендован.

# Различающий корпус кейсов отбора карточек опыта (срез 2026-09-20)

## Статус пакета

- Отправлено 5 заданий. Артефакт вернули два (experience-selection-2, -3), три (-1, -4, -5) вернули 0 байт со status=failed за 331–378 с.
- Оба вернувшихся артефакта включены **только после правок**: ни один не был исполним как есть (недопустимые значения scope, несуществующие поля карточки, бюджеты ниже реального размера карточки). Статус провайдера «completed» здесь не означает приёмку.
- Покрыто 8 кейсов из 20 запланированных. Темы «exact_direction и порядок постановщика», «невалидные карточки и свидетельства», «бюджет/детерминизм/пустой выбор» остались непокрытыми; для них ниже даны заготовки с привязкой к разделам, а не готовые фикстуры.
- Ни один кейс не запускался. Все ожидания выведены из контракта, а не наблюдались.

## 0. Общая форма фикстур (обязательна для всех кейсов)

Источник: capsule § Входы; prepare § Контракт. Это **существующий** контракт, не предложение.

**history** (файл `--history`, вход `compile_experience_capsule`): только `schema_version:1`, `records`, `truncated:false`, `match_basis:"relevant_history_not_comparable_evidence"`, `policy_effect:"none"`. Не более 100 записей, повтор ID недопустим, усечённая история отклоняется целиком.

**request** (capsule-путь): только `schema_version:1`, `target:{project, task_family, direction}`, `byte_budget` (целое 256..65536), `candidates` (1..32 карточки).

**request** (prepare-путь): только `schema_version:1`, `target`, `byte_budget`. Каталог — отдельный файл `{schema_version:1, candidates:[CARD,…]}`.

**CARD** — закрытая схема ровно из этих полей: `card_id` (`^card-[a-z0-9-]{3,80}$`), `card_version` (u64>0), `project`, `task_family` (непустые, до 200 **байт**), `scope` (`exact_direction` | `transferable_hypothesis`), `direction_source_experience_id` (для exact — один из `evidence_ids`, для transfer — `null`), `when` (≤140 байт), `instruction` (≤260 байт, начинается с «Если», содержит «то»), `failure_prevented` (≤140 байт), `evidence_ids` (1..6 уникальных, ≤200 байт), `evidence_strength` (`observed_single_trial` | `observed_repeated` | `not_tested_hypothesis`), `uncertainty` (≤260 байт; у transfer содержит «гипотеза» и объясняет отличия цели), `tags` (2..5 уникальных, включая `advisory-capsule`). Вся карточка ≤1024 канонических UTF-8 байт.

**Чего в схеме карточки нет** (частая ошибка обоих исполнителей): `direction`, `byte_budget`, `remaining_budget`. Цепочка у exact-карточки берётся не из её полей, а из записи, названной в `direction_source_experience_id` (чтение подтверждается строкой рендера «(направление из: …)»; см. открытое решение №3).

**Выбор бюджета.** В живом проходе 5 карточек заняли 3338 канонических байт при бюджете 4096, то есть ≈668 байт на карточку. Поэтому во всех кейсах, **не** посвящённых бюджету, ставится `byte_budget: 4096`; бюджеты 256–700 превратили бы такие кейсы в проверку причины 5.

**Порядок причин** (первая применимая): 1 `project_mismatch`; 2 `task_family_mismatch`; 3 `evidence_not_in_history`; 4 `direction_mismatch_exact_scope`; 5 `exceeds_byte_budget`; 6 `exceeds_remaining_budget`. Причина 4 проверяется раньше 5 — малый бюджет не маскирует несовпадение направления, но маскирует всё, что идёт после него.

## 1. Тема «effort, роль, неизвестная identity» (из experience-selection-2, исправлено)

### E2-A [сейчас] Та же модель, другой effort, exact_direction
**Дано.** Карточка `card-effort-exact-a` v1: project `proj-a`, task_family `refactor`, scope `exact_direction`, `direction_source_experience_id="ev-effort-a1"`, `evidence_ids=["ev-effort-a1"]`, `evidence_strength=observed_single_trial`, остальные обязательные поля валидны, карточка ≤1024 байт. История: запись `ev-effort-a1`, project `proj-a`, направление `[executor:model-o3/effort-low, reviewer:model-r]`. Запрос: target `{proj-a, refactor, direction=[executor:model-o3/effort-high, reviewer:model-r]}`, `byte_budget=4096`.
**Действие.** `compile_experience_capsule(history, request)` либо `scalens learning experience-capsule --history … --request … --format json`.
**Ожидание.** `selected=[]`; в `omitted` ровно одно вхождение `card-effort-exact-a` v1 с `reason=direction_mismatch_exact_scope`; `bytes_used=0`; `target_direction_digest` — SHA-256 канонической цепочки цели (не null); капсула валидна, это не ошибка.
**Наивный выборщик.** Считает совпадение модели достаточной заменой совпадения цепочки и выбирает карточку; либо при малом бюджете сообщает `exceeds_byte_budget`, нарушая порядок причин.
**Источник.** capsule § Входы; § Отбор и объяснение; § Выход.

### E2-B [сейчас] Две записи с identity=unknown
**Дано.** Карточка `card-unknown-pair-b` v1: project `proj-b`, task_family `migration`, scope `transferable_hypothesis`, `direction_source_experience_id=null`, `evidence_ids=["ev-unknown-b1","ev-unknown-b2"]`, `evidence_strength=observed_single_trial`, `uncertainty` содержит «гипотеза» и отличие цели. История: обе записи, project `proj-b`, identity `unknown` у обеих, совпавшее поле effort. Запрос: target `{proj-b, migration, direction=null}`, `byte_budget=4096`.
**Действие.** Вызвать компилятор, затем `render_capsule_text`.
**Ожидание.** `selected=[card-unknown-pair-b]`; все поля карточки в выходе побайтово совпадают со входом: `evidence_strength` остаётся `observed_single_trial`, компилятор его не агрегирует и не повышает до `observed_repeated`, `uncertainty` не переписывается. Нигде не появляется утверждение о фактической identity. Отказной подслучай на той же фикстуре: у transfer-карточки убрать из `uncertainty` слово «гипотеза» → `LearningError::Contract` с именем поля и карточки, а не тихий пропуск.
**Наивный выборщик.** Складывает два unknown в `observed_repeated`, считает две записи двумя независимыми проверками или пересчитывает `evidence_strength` в вероятность успеха.
**Источник.** capsule § Входы; § Ответственность и данные; prepare § Контракт («Совпавшие unknown не доказывают фактическую identity»).

### E2-C [сейчас] Та же модель, смена роли исполнитель→ревьюер
**Дано.** Карточка `card-role-transfer-c` v1: project `proj-c`, task_family `planning`, scope `transferable_hypothesis`, `direction_source_experience_id=null`, `evidence_ids=["wave-20260920-planner"]`, `uncertainty`: «гипотеза: наблюдение у исполнителя, цель — ревьюер». История: запись `wave-20260920-planner`, project `proj-c` (наблюдение у `executor:model-r`). Запрос: target `{proj-c, planning, direction=[reviewer:model-r/effort-medium]}`, `byte_budget=4096`.
**Действие.** Компилятор, затем рендер.
**Ожидание.** `selected=[card-role-transfer-c]`: причина 4 применяется только к `exact_direction`, поэтому непустое направление цели не отсеивает transfer. В тексте строка источника печатается как «(направление из: none)», печатается ограничение применимости `match_basis=relevant_history_not_comparable_evidence`, `policy_effect=none`. Карточка остаётся гипотезой — смена роли не подтверждена.
**Наивный выборщик.** Применяет `direction_mismatch_exact_scope` к transfer-карточке или, наоборот, трактует «почти совпавшую» цепочку как exact-подтверждение.
**Источник.** capsule § Отбор и объяснение; § Входы; § Выход; SOURCED EXPERIENCE (строка «направление из: none»).

### E2-D [предлагается] Будущий Jev-выборщик и один наблюдённый случай
**Статус.** Проверяет **предлагаемый** контракт (prepare § Следующий срез, п. 3). Выборщик не реализован; ожидания ниже — требования к будущей реализации, а не наблюдаемое поведение.
**Дано.** Каталог из проверенных карточек, как в SOURCED EXPERIENCE: `card-credential-preflight` v1, `card-exact-schema` v1, `card-output-budget` v1, `card-source-access` v1, `card-unfrozen-contract` v1 — все `transferable_hypothesis`, `not_tested_hypothesis`, scalens / backlog-execution. Плюс фикстура `card-output-budget-fixture-d` v1 (отдельный ID; реальный ID нельзя переопределять чужими полями) с единственным наблюдением у одного исполнителя. Цель: `{scalens, backlog-execution, direction=null}`, `byte_budget=4096`; запрос касается другого исполнителя.
**Действие.** Запустить ранжирование Jev; Rust проверяет возвращённые ID по каталогу.
**Ожидание контракта.** (1) Все возвращённые ID существуют в каталоге; возврат `card-output-budget-all-models` отклоняется. (2) Обязательные ограничения (project, task_family, evidence, направление, бюджет) применяет Rust до и независимо от ранжирования — они не соревнуются за top-N. (3) `advisory=true`, `policy_effect=none`, `match_basis` неизменны. (4) `evidence_strength` передаётся как есть; формулировка вида «вероятность успеха 0.8» — отказ. (5) Один single trial не повышается до правила для всех моделей; `uncertainty` сохраняет отличия цели.
**Наивный выборщик.** Превращает advisory-карточку в политику, изобретает card_id, отбрасывает обязательное ограничение ради «более релевантного» топа.
**Источник.** prepare § Следующий срез (п. 3); capsule § Ответственность и данные; § Выход; SOURCED EXPERIENCE.

## 2. Тема «границы проекта и семейства» (из experience-selection-3, исправлено)

Общее для E3-A…E3-D: scope `transferable_hypothesis`, `direction_source_experience_id=null`, все обязательные поля карточки заполнены, `byte_budget=4096` в **запросе**, target.direction `null`.

### E3-A [сейчас] project="generic" — не подстановка
**Дано.** `card-generic-project-a` v1: project `generic`, task_family `backlog-execution`, `evidence_ids=["ev-generic-1"]`. История: `ev-generic-1`, project `scalens`. Цель: `{scalens, backlog-execution}`.
**Действие.** CLI `experience-capsule` (json).
**Ожидание.** `selected=[]`; ровно одно вхождение в `omitted` с `reason=project_mismatch`, detail поясняет `card.project=generic != target.project=scalens`; `bytes_used=0`.
**Наивный выборщик.** Трактует «generic» как общий/подстановочный проект и выбирает карточку.
**Источник.** capsule § Входы («любой проект»; подстановки в контракте не определены); § Отбор и объяснение (причина 1); § Проверка (публичная проверка «generic project»). *Допущение:* семантика самой фиксированной проверки «generic project» в поданных разделах не описана — см. открытое решение №2.

### E3-B [сейчас] Семейство карточки против семейства источника
**Дано (отрицательный подслучай).** `card-runtime-to-backlog-b` v1: project `scalens`, task_family `runtime-preflight`, `evidence_ids=["ev-runtime-preflight-1"]`. Предусловие: существующая read-only SQLite под `--state-root`, содержащая `ev-runtime-preflight-1` (project `scalens`, семейство `runtime-preflight`). Базы нет — prepare её не создаёт и завершается ошибкой, поэтому предусловие обязательно. Цель: `{scalens, backlog-execution}`.
**Действие.** `scalens learning experience-prepare --request … --catalog … --state-root … --format json`.
**Ожидание.** `selected=[]`; `omitted` с `reason=task_family_mismatch` (семейство самой карточки проверяет прежний compiler). Чужое семейство источника само по себе `evidence_not_in_history` не даёт.
**Дано (парный положительный подслучай, обязателен).** Та же БД и тот же источник, но у карточки `task_family="backlog-execution"`.
**Ожидание.** Карточка выбрана: сбой `runtime-preflight` законно обосновывает карточку для `backlog-execution`; в выходе есть `request_digest`, `catalog_digest`, `history_digest`, `capsule`, `brief_text`; DB, права и наблюдения не меняются (служебный coordination lock может быть создан).
**Наивный выборщик.** Фильтрует по семейству источника; либо принимает карточку чужого семейства «раз источник релевантен». Без парного подслучая кейс эти две ошибки не различает.
**Источник.** prepare § Контракт; § Проверка; capsule § Отбор и объяснение.

### E3-C [сейчас] Источник существует, но в чужом проекте
**Дано (prepare-вариант).** `card-other-evidence-c` v2: project `scalens`, task_family `backlog-execution`, `evidence_ids=["ev-other-project-77"]`. БД содержит `ev-other-project-77` только под project `other`. Цель: `{scalens, backlog-execution}`.
**Действие.** `experience-prepare` на этой БД.
**Ожидание.** `selected=[]`; `omitted` с `reason=evidence_not_in_history`, detail называет чужой проект. Свидетельство не выдумывается и не подменяется похожим; читается одна read-only транзакция, только ID из каталога и только целевой project.
**Вариант для чистого компилятора (отдельная фикстура).** Поданная история не содержит записи `ev-other-project-77` → та же причина. Пути не смешивать: в capsule-пути история подаётся файлом, в prepare-пути читается из SQLite.
**Наивный выборщик.** Доверяет `evidence_id` без проверки проекта.
**Источник.** prepare § Контракт; capsule § Отбор и объяснение.

### E3-D [сейчас] Три несовпадения — одна причина
**Дано.** `card-triple-miss-d` v1: project `another-app`, task_family `runtime-preflight`, `evidence_ids=["ev-missing-d"]` (записи нет). Цель: `{scalens, backlog-execution}`. Для проверки порядка добавить вторую карточку `card-triple-miss-e` v1 с тем же набором несовпадений.
**Действие.** Компилятор; затем повторить с переставленным порядком `candidates`.
**Ожидание.** У каждой карточки ровно одно вхождение в `omitted` с `reason=project_mismatch`; `task_family_mismatch` и `evidence_not_in_history` не добавляются. Порядок `omitted` (scope, ID, версия, reason, detail) и `selection_digest` не зависят от порядка кандидатов.
**Наивный выборщик.** Перечисляет все причины сразу, дублирует вхождение, выбирает «более содержательную» причину `evidence_not_in_history` или меняет порядок вывода вслед за порядком входа.
**Источник.** capsule § Отбор и объяснение; § Выход.

## 3. Непокрытые темы — заготовки для переиздания

Ниже — **заготовки координатора**, а не результат исполнителей: даны исход и раздел, фикстуры не расписаны.

**Тема 1. exact_direction и порядок постановщика** (capsule § Входы, § Отбор и объяснение, § Выход)
1. Цепочка карточки полностью совпадает с `target.direction` → выбрана; exact идёт в `selected` раньше transfer-карточки с лексикографически меньшим `card_id`.
2. `target.direction=null` → exact получает `direction_mismatch_exact_scope`, transfer на том же входе остаётся годной.
3. Тот же состав участников в другом порядке или с другой ролью постановщика → несовпадение, а не совпадение.
4. `direction_source_experience_id` не входит в `evidence_ids` → `LearningError::Contract` с именем поля и карточки (класс исхода — ошибка, не пропуск).

**Тема 4. Невалидные карточки, версии, свидетельства** (capsule § Входы, § Отбор и объяснение; prepare § Контракт)
1. Два вхождения одного `card_id` с одинаковой `card_version`, но разным содержимым → ошибка всей операции.
2. `v1` + `v3` + второе побайтово идентичное `v3` → жива `v3`; `v1` в `omitted` как `superseded_by_higher_version`; второе `v3` — `duplicate_identical`; каждое вхождение представлено ровно один раз.
3. Нарушение закрытой схемы у заведомо неподходящей карточки (например, `tags` без `advisory-capsule`) → структурная ошибка до отбора и до обращения к БД.
4. Каталог со 101 уникальным evidence ID → ошибка до доступа к БД, не усечение; каталог со 100 ID, один из которых отсутствует → штатный `evidence_not_in_history`.

**Тема 5. Бюджет, детерминизм, пустой выбор** (capsule § Входы, § Отбор и объяснение, § Выход)
1. `byte_budget=256` при карточках ≈668 байт → `selected=[]`, `bytes_used=0`, у каждой карточки `exceeds_byte_budget`; капсула валидна, это не ошибка.
2. Карточка не входит в остаток → `exceeds_remaining_budget`, обход продолжается, следующая меньшая карточка входит, текст не обрезается.
3. Перестановка `candidates` → тот же `selected`, тот же порядок `omitted`, тот же `selection_digest`.
4. Текст отчёта длиннее бюджета при укладывающихся карточках → бюджет не нарушен: он считает только сумму канонических байтов выбранных карточек, не prompt, не оболочку JSON и не отчёт.

Для темы 5 бюджеты задавать относительно вычисленного канонического размера (например `size(a)+size(b)-1`), константы размеров не использовать: точные размеры без запуска неизвестны.

## 4. Сейчас и предлагается

**Сейчас реализовано:** чистые `compile_experience_capsule` / `render_capsule_text`; CLI `experience-capsule`; `LearningCycle::prepare_experience` и CLI `experience-prepare`, читающая источники из read-only SQLite; карточки заранее проверены человеком или ответственным оркестратором; компилятор не оценивает смысл совета и не делает причинного вывода из содержания источника.

**Предлагается, не реализовано:** Jev как выборщик среди проверенных карточек (единственный кейс E2-D), автоматическое сохранение outcome из receipts, квалифицированный Rust-адаптер провайдера, сравнение заданий с подсказкой и без неё. Ни один кейс не превращает это в текущее поведение.

**Не доказано ничем в этом корпусе:** экономия или выигрыш качества от подсказок. Наличие карточки, успешный рендер и валидные digests передачу подсказки подтверждают, полезность — нет.

## 5. Открытые решения (должен закрыть постановщик или владелец learning)

1. Форма записи `records` в history в поданных разделах не приведена. Принятое решение для кейсов: брать сохранённый вывод `experience-query` целиком как фикстуру; заглушки не изобретать.
2. Семантика фиксированной публичной проверки «generic project» не описана. Кейс E3-A исходит из строкового равенства, так как подстановочных проектов в контракте нет.
3. Как exact-карточка получает цепочку: чтение — через `direction_source_experience_id` → запись-источник, косвенно подтверждается строкой рендера «(направление из: …)». Подтвердить у владельца до включения темы 1 в тесты.
4. Имя класса отказа будущего Jev-выборщика при ID вне каталога в источниках не зафиксировано. Выбрать при реализации; в кейсах имён не выдумывать.
5. Граница 200/201 байт для кириллических `project`/`task_family` и то, какое поле попадёт в `LearningError::Contract`, не зафиксированы.
6. Значения `reason` и имена полей взяты из документов; расхождение со строковыми константами реализации возможно и должно быть сверено при переносе кейсов в тесты.
## Фактические пробы Root

Настоящий `experience-prepare` отверг scope=transfer и неизвестное поле
card.byte_budget (оба exit2). Валидная карточка project=generic для цели scalens
дала project_mismatch, а не wildcard-совпадение. Три пробы прошли; это отдельное
свидетельство указанных ошибок и не выполнение всего предлагаемого корпуса.
