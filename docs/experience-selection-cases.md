# Различающий корпус кейсов отбора карточек опыта (срез 2026-09-20)

**Текущее уточнение, 2026-10-02.** Ожидания `[сейчас]` относятся к действующему
Rust-компилятору; наличие описания кейса само по себе не означает его запуск.
Исполнимые примеры находятся в `tests/experience_capsule_root.rs` и
`tests/experience_preparation_root.rs` под `apps/session-command-center-preview/`.
Четыре дополнительных примера E2-B/C, порядка цепочки и первой причины пропуска
добавлены в первый файл. Root выполнил все 13 его тестов: 13 passed, 0 failed;
журнал `backlog-sweep-20261002/check-integrated-focused-v3.log` хранится вне Git.
Jev (E2-D) не имеет текущего Rust-потребителя и остаётся предложением.

## Статус пакета

- Этот раздел сохраняет результат исходной партии 2026-09-20; он не описывает
  покрытие добавленных позднее Rust-тестов.
- Отправлено 5 заданий. Артефакт вернули два (experience-selection-2, -3), три (-1, -4, -5) вернули 0 байт со status=failed за 331–378 с.
- Оба вернувшихся артефакта включены **только после правок**: ни один не был исполним как есть (недопустимые значения scope, несуществующие поля карточки, бюджеты ниже реального размера карточки). Статус провайдера «completed» здесь не означает приёмку.
- Покрыто 8 кейсов из 20 запланированных. Темы «exact_direction и порядок постановщика», «невалидные карточки и свидетельства», «бюджет/детерминизм/пустой выбор» остались непокрытыми; для них ниже даны заготовки с привязкой к разделам, а не готовые фикстуры.
- Ни один кейс не запускался. Все ожидания выведены из контракта, а не наблюдались.

### Связь с исполнимыми примерами

Имена ниже относятся к тестовым функциям, а не к новым runtime-интерфейсам.
Команда Root для добавленных примеров:
`cargo test --locked --manifest-path apps/session-command-center-preview/Cargo.toml --test experience_capsule_root -j4`.
Результат полного исходного корпуса из этой таблицы не следует.

| Кейс или тема | Пример в текущих тестах |
| --- | --- |
| E2-A: другой effort | `changed_effort_is_not_exact_and_malformed_or_truncated_history_is_refused` |
| E2-B: два unknown, неизменная strength, отказ без «гипотеза» | `unknown_pair_keeps_single_trial_strength_and_transfer_uncertainty` — добавлен 2026-10-02 |
| E2-C: исполнитель → reviewer, transfer против exact | `role_transfer_remains_advisory_while_exact_direction_is_omitted` — добавлен 2026-10-02 |
| Exact раньше transfer; null direction; порядок setters/reviewers; источник вне evidence | `exact_scope_precedes_transfer_and_requires_ordered_setters_and_reviewers` — добавлен 2026-10-02 |
| E3-D: одна первая причина и одинаковый полный результат при перестановке | `multiple_mismatches_have_one_order_independent_omission_per_card` — добавлен 2026-10-02 |
| Версии и одинаковые дубли | `version_duplicates_are_order_independent_and_never_silently_lost` |
| Бюджет UTF-8, целый пропуск и продолжение | `utf8_budget_skips_whole_middle_card_and_keeps_later_small_card` |
| E3-B: источник другого семейства, но того же проекта | `stored_operational_failure_becomes_task_advice_without_caller_history` в `experience_preparation_root.rs`; отрицательную пару по семейству самой карточки не следует считать выполненной этим одним тестом |
| E3-C: чужой проект источника и отсутствие изменений DB | `foreign_project_cannot_supply_evidence_and_store_is_not_mutated` в `experience_preparation_root.rs` |
| Отсутствующий store/пустой каталог | `missing_state_produces_visible_omission_without_creating_it`, `existing_empty_directory_stays_empty` в `experience_preparation_root.rs` |

## 0. Общая форма фикстур (обязательна для всех кейсов)

Источник: capsule § Входы; prepare § Контракт. Это **существующий** контракт, не предложение.

**history** (файл `--history`, вход `compile_experience_capsule`): только `schema_version:1`, `records`, `truncated:false`, `match_basis:"relevant_history_not_comparable_evidence"`, `policy_effect:"none"`. Не более 100 записей, повтор ID недопустим, усечённая история отклоняется целиком.

**request** (capsule-путь): только `schema_version:1`, `target:{project, task_family, direction}`, `byte_budget` (целое 256..65536), `candidates` (1..32 карточки).

**request** (prepare-путь): только `schema_version:1`, `target`, `byte_budget`. Каталог — отдельный файл `{schema_version:1, candidates:[CARD,…]}`. Реализован также каталог schema 2 с явно заявленными `required_cards`; его контракт и отказ при недоставке описаны в [prepare CLI](architecture-experience-prepare-cli.md). Эти требования не могут исчезнуть из-за будущего рейтинга.

**CARD** — закрытая схема ровно из этих полей: `card_id` (`^card-[a-z0-9-]{3,80}$`), `card_version` (u64>0), `project`, `task_family` (непустые, до 200 **байт**), `scope` (`exact_direction` | `transferable_hypothesis`), `direction_source_experience_id` (для exact — один из `evidence_ids`, для transfer — `null`), `when` (≤140 байт), `instruction` (≤260 байт, начинается с «Если», содержит «то»), `failure_prevented` (≤140 байт), `evidence_ids` (1..6 уникальных, ≤200 байт), `evidence_strength` (`observed_single_trial` | `observed_repeated` | `not_tested_hypothesis`), `uncertainty` (≤260 байт; у transfer содержит «гипотеза» и объясняет отличия цели), `tags` (2..5 уникальных, включая `advisory-capsule`). Вся карточка ≤1024 канонических UTF-8 байт.

**Чего в схеме карточки нет** (частая ошибка обоих исполнителей): `direction`, `byte_budget`, `remaining_budget`. Цепочка у exact-карточки берётся из записи, названной в `direction_source_experience_id`: `cap_skip` сравнивает digest полной цепочки источника с digest `target.direction`. Этот ID обязан входить в `evidence_ids`; иначе `cap_card` возвращает структурную ошибку до отбора.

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
**Дано.** Карточка `card-role-transfer-c` v1: project `proj-c`, task_family `planning`, scope `transferable_hypothesis`, `direction_source_experience_id=null`, `evidence_ids=["ev-role-transfer-c"]`, `uncertainty`: «гипотеза: наблюдение у исполнителя, цель — ревьюер». История: синтетическая запись `ev-role-transfer-c`, project `proj-c` (наблюдение у `executor:model-r`). Реальный `wave-20260920-planner` относится к scalens и не переименовывается в другой проект для фикстуры. Запрос: target `{proj-c, planning, direction={setters:[ACTOR], executor:OTHER_ACTOR, reviewers:[model-r/effort-medium]}}`, `byte_budget=4096`: все ACTOR содержат полную закрытую схему. Краткая цепочка из одного reviewer не является валидным direction.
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
**Ожидание.** `selected=[]`; ровно одно вхождение в `omitted` с `reason=project_mismatch`, текущий detail — `project generic is not the target project`; `bytes_used=0`.
**Наивный выборщик.** Трактует «generic» как общий/подстановочный проект и выбирает карточку.
**Источник.** capsule § Входы («любой проект»); § Отбор и объяснение (причина 1); `cap_skip` сравнивает project строковым равенством, wildcard-семантики нет. Проверка с именем `generic_projects_failed_evidence_and_unknown_identity_survive_to_consumer` подтверждает поддержку произвольного совпадающего проекта; отдельный Root CLI-прогон ниже подтверждает несовпадение литерала `generic`.

### E3-B [сейчас] Семейство карточки против семейства источника
**Дано (отрицательный подслучай).** `card-runtime-to-backlog-b` v1: project `scalens`, task_family `runtime-preflight`, `evidence_ids=["ev-runtime-preflight-1"]`. Для парной проверки используется существующая SQLite под `--state-root`, содержащая `ev-runtime-preflight-1` (project `scalens`, семейство `runtime-preflight`); prepare читает её read-only. Цель: `{scalens, backlog-execution}`.
**Действие.** `scalens learning experience-prepare --request … --catalog … --state-root … --format json`.
**Ожидание.** `selected=[]`; `omitted` с `reason=task_family_mismatch` (семейство самой карточки проверяет прежний compiler). Чужое семейство источника само по себе `evidence_not_in_history` не даёт.
**Дано (парный положительный подслучай, обязателен).** Та же БД и тот же источник, но у карточки `task_family="backlog-execution"`.
**Ожидание.** Карточка выбрана: сбой `runtime-preflight` законно обосновывает карточку для `backlog-execution`; в выходе есть `request_digest`, `catalog_digest`, `history_digest`, `capsule`, `brief_text`; DB, права и наблюдения не меняются (служебный coordination lock может быть создан).
**Отдельный случай отсутствующей DB.** Prepare её не создаёт. У подходящей по project/family advisory-карточки получается `evidence_not_in_history`; операция успешна с пустым выбором. Для schema 2 отсутствие evidence явно требуемой карточки вызывает отказ недоставки — это другой контракт, а не поведение всех missing-store запросов.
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

## 3. Дополнительные темы и покрытие

Ниже — исходные **заготовки координатора**, а не результат исполнителей. Их требования существуют в текущем компиляторе; таблица выше указывает конкретные исполнимые примеры. Там, где указан только исход, отдельный вариант корпуса ещё не означает выполненную проверку.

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

**Предлагается, не реализовано:** Jev как выборщик среди проверенных карточек (единственный кейс E2-D), общий автоматический импорт DSH/OpenRouter receipts и сравнение заданий с подсказкой и без неё. Текущий `learning capture` уже переносит факты bridge/Luna/OpenCode и сохранённых отказов допуска cycle вместе с явным вердиктом Root; это не автоматическая приёмка и не общий DSH-маппер (см. [границы импорта](experience-receipt-ingestion-cases.md)). Ни один кейс не включает нового провайдера или H1.

**Не доказано ничем в этом корпусе:** экономия или выигрыш качества от подсказок. Наличие карточки, успешный рендер и валидные digests передачу подсказки подтверждают, полезность — нет.

## 5. Решённые вопросы и оставшийся контракт

Форма history проверяется `cap_history` и прежним `validate_record`: для CLI
подходит полный сохранённый `experience-query`, для изолированных тестов — полные
синтетические записи той же схемы, как в `history()` публичного тестового файла.
Project сравнивается строковым равенством; exact читает direction по source ID;
первая причина задаётся `cap_skip`, а структурные ошибки остаются
`LearningError::Contract`. Для project/task_family предел — 200 UTF-8 байт:
100 букв «я» укладываются, 101 — нет; сообщение называет проверяемое поле.
Это проверенные определения исходника, а не утверждение о запуске каждой
возможной пограничной фикстуры.

Остаётся только контракт будущего потребителя Jev: wire-форма выбора,
версионирование ID, отказ на объект вне переданного каталога и измерение пользы.
Класс отказа выбирает Root при появлении конкретного потребителя. Отдельный
неиспользуемый validator и новый provider-вызов этот корпус не создают.

## Фактические пробы Root

Настоящий `experience-prepare` отверг scope=transfer и неизвестное поле
card.byte_budget (оба exit2). Валидная карточка project=generic для цели scalens
дала project_mismatch, а не wildcard-совпадение. Три пробы прошли; это отдельное
свидетельство указанных ошибок и не выполнение всего предлагаемого корпуса.
