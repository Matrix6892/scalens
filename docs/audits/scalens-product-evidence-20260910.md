# Аудит продуктовых свидетельств Scalens — 10 сентября 2026

Packet `scalens-product-evidence-20260910`. Отчёт написан Worker'ом в
изолированном worktree и **сам себя не принимает**: финальную проверку, полный
gate и приёмку выполняет Root. Ничего не коммитилось и не отправлялось наружу.

**Что было доступно.** Только исходники и тесты этого worktree. Приватный
Root-gate, логи `/tmp/scalens-release-*.log`, runtime state пользователя, живые
провайдеры и Codex Desktop недоступны Worker'у — соответствующие пункты ниже
помечены `incomplete` или `unknown`, а не выведены косвенно.

## 1. Что реально выполнено в этой попытке

Пять целевых credential-free тестовых бинарей, offline, с существующим
lockfile. Профили `dev`/`test` в `Cargo.toml` уже задают `debug = 0` и
`incremental = false`.

```
cd apps/session-command-center-preview
CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  cargo test --offline --locked \
  --test learning_cycle --test preview_audit_regressions \
  --test closure_editor_contract --test opus_worktree_e3 \
  --test opus_failure_workflow
```

| Цель | Результат | Что этим закреплено |
| --- | --- | --- |
| `learning_cycle` | 18 passed, 0 failed, exit 0 | лимиты уроков (§2) |
| `preview_audit_regressions` | 7 passed, exit 0 | поиск, точный source, durable Closure (§3) |
| `closure_editor_contract` | 7 passed, exit 0 | обязательные поля, review, повторное открытие (§3) |
| `opus_worktree_e3` | 5 passed, exit 0 | E3a fixture: разрыв связи, идемпотентность (§4) |
| `opus_failure_workflow` | 9 passed, exit 0 | durable-атрибуция сбоев и review (§5) |

Полный gate, release-сборка и `activate --check` внутри Worker не запускались —
это работа Root.

## 2. Лимиты уроков: текущее правило

Исправлено в `README.md` и в
[статусе локального релиза](../product/scalens-release-status-20260909.md).
Runtime не менялся; правились только документы.

Источник: `apps/session-command-center-preview/src/learning/mod.rs`,
`MAX_SELECTED_LESSONS = 3`, `LESSON_CONTEXT_BUDGET_BYTES = 4096`, функция
`selection_receipt`.

- Каждый применимый активный урок классифицируется: `machine_covered` (правило
  держит проверенный оракул, текст в prompt не едет и бюджет не занимает) или
  `instruction_required`.
- Против лимитов считается **только** `instruction_required`: больше трёх таких
  уроков → `lesson_capacity_conflict`; больше 4096 байт канонического JSON их
  текста → `lesson_context_budget_conflict`.
- Блокировка не внедряет ничего (`candidate_lessons` пуст, `used_bytes` = 0), но
  ни один урок не пропадает: он остаётся в `applicable`, в `coverage` со своим
  состоянием и в счётчиках `blocking`. `prepare` возвращает типизированный
  `PreparationBlocked` без `compiled_brief` и без `attempt_receipt`.

Тесты-оракулы (`tests/learning_cycle.rs`):
`four_applicable_lessons_block_before_brief_or_attempt`,
`a_single_oversized_lesson_blocks_on_the_context_budget` (один урок внутри
счётного лимита, но вне байтового),
`five_applicable_lessons_are_all_covered_without_an_unbounded_prompt` (пять
применимых: три machine-covered, два в prompt, статус `ready`),
`coverage_without_matching_ledger_evidence_never_counts` (недоказанное покрытие
не превращается в machine-covered и блокирует по счёту).

Прежние формулировки — «блокируют четыре и больше *применимых* урока» в README и
«фиксированного лимита „три урока“ нет» в статусе релиза — были неточными. Они помечены как история в обоих файлах; их происхождение
от более раннего алгоритма этой проверкой не установлено.

## 3. Preview: сценарий, источник, сохранение, повторное открытие

Критерии не переписывались. Действует существующий
[UAT-чеклист](../product/session-command-center-preview-uat-checklist.md);
ниже — только разделение «что Root может проверить объективно один» и «что
остаётся наблюдением человека».

**Осмотр исходников и запуск тестов — это автоматическая регрессия, а не UAT.**
Ни одна строка ниже не является наблюдением Product Owner и не является
свидетельством реального Desktop-переподключения.

| Шаг чеклиста | Объективная часть, которую Root запускает без автора | Что остаётся человеку |
| --- | --- | --- |
| Preflight, объём 50–60 сессий | `session-command-center-preview --probe <project-root>` при заданных `SCC_DATA_DIR`, `SCC_CODEX_ROOT`, `SCC_DEEPSEEK_ROOT`: делает синхронный refresh и печатает `imported N sessions`, exit 1 при ошибке (`src/main.rs:10-19`) | Provider mix (минимум одна Codex и одна DeepSeek session) probe не печатает — это наблюдение в GUI |
| 1. Оценить список | — | Полностью GUI: видимость providers, состояний, lineage/attention и partial-source warning |
| 2–3. Найти сессию и раскрыть источник | `preview_audit_regressions`: `fresh_phrase_search_keeps_history_unreviewed_source_exact_and_closure_durable` (поиск по фразе истории отдаёт ровно один hit с точным `RawHistoryHandle::OnDisk`, байты источника не изменились), `project_aliases_discover_same_sessions_without_changing_locator_or_source`, `compressed_history_search_is_bounded_and_reports_partial_coverage` | Кнопка **Reveal source file** и открытие Finder на нужном файле проверяются только в GUI |
| 4. Сохранить reviewed Closure | `closure_editor_contract`: `blank_or_unreviewed_closure_cannot_become_project_memory`, `saving_closure_does_not_modify_provider_bytes`, `draft_for_session_a_blocks_retargeting_to_b` | Понятность формы и осмысленность содержимого Closure |
| 5. Немедленный поиск | `updating_closure_replaces_old_searchable_text` плюс поиск по Closure-фразе в тесте из шага 2–3 | Отличимость «локальная память» и «provider source» на экране |
| 6. Перезапуск | `reviewed_closure_reopens_and_matches_decision_and_unresolved_queries` и повторное `Registry::open` того же файла в тесте из шага 2–3 — это **переоткрытие хранилища, а не рестарт приложения** | Закрытие и повторный запуск GUI с теми же project root и `SCC_DATA_DIR`, повторный поиск и повторный **Reveal source file** |
| Stop rule «нечитаемая Closure» | `corrupt_stored_closure_blocks_editing_instead_of_overwriting` | — |

Оговорки к probe: он **пишет** — создаёт/обновляет `registry.sqlite` внутри
`SCC_DATA_DIR/projects/<id>`; provider-хранилища при этом читаются только на
чтение. Чеклист уже требует отдельный `SCC_DATA_DIR` для UAT, поэтому probe
безопасно запускать до GUI-части и нельзя запускать по рабочему data directory.
В этой попытке probe не запускался: он читает пользовательский runtime, который
Worker'у недоступен, поэтому фактическое число сессий здесь — `unknown`.

Итог по чеклисту: статус UAT остаётся **не выполнен**. Автоматические регрессии
покрывают библиотечные инварианты шагов 2–6, но не заменяют ни одного пункта
evidence sheet.

## 4. Таблица свидетельств: evidence / incomplete / unknown

| Утверждение | Статус | Основание |
| --- | --- | --- |
| Лимит 3 instruction-required урока и 4096 байт, ничего не теряется | evidence | `learning/mod.rs` + 18 тестов `learning_cycle` в этой попытке |
| Поиск, точный source handle, неизменность источника, durable reviewed Closure на уровне библиотеки | evidence | 7 + 7 тестов `preview_audit_regressions`, `closure_editor_contract` |
| Локальные durable-задания Opus: идентичность до запуска, идемпотентный ключ, видимый сбой | evidence | `src/opus/jobs.rs` + 9 тестов `opus_failure_workflow`, 5 тестов `opus_worktree_e3` |
| Preview UAT человеком (шаги 1–6, evidence sheet, verdict) | incomplete | GUI и реальные 50–60 сессий вне доступа Worker |
| Provider mix и фактический объём проекта | unknown | probe не запускался, runtime пользователя недоступен |
| E3b: живой Codex Desktop record с точными app/build/config/rollback digest | incomplete | отдельная авторизация и живое приложение вне доступа Worker |
| Живой disconnect/reconnect через реальный ChatGPT.app | unknown | не наблюдалось ни в одной доступной здесь записи |
| Расходы, токены и латентность живых вызовов | unknown | тестовые субъекты не вызывали провайдер; сама работа Worker — реальный подписочный Opus-вызов с отдельной harness telemetry у Root |
| Свежая GUI-сессия и обновление инструментов | incomplete | живой Desktop исключён из этого пакета; это не утверждение о постоянном запрете пользователя |
| Расследования D и G | открытые | закрываются только review со статусом `verified_prevention`; невоспроизведение причиной не является |
| Полный gate, release, активация | не проверялось Worker'ом | принадлежит Root |

Ранее исправленные дефекты (документационный дрейф, восстановление storage) в
этой таблице не значатся как новые открытые дефекты: они закрыты своими
исправлениями и здесь только перечитаны на соответствие тексту.

## 5. Остаток E3 и H00

Три раздельные колонки: что реализовано локально, какого свидетельства не
хватает, и что остаётся будущим контрактом. Ни один `unknown` не переведён в
«принято».

| Область | Реализовано и проверено локально | Не хватает свидетельства | Будущий контракт H00 |
| --- | --- | --- | --- |
| E3a fixture | `src/opus/e3.rs`: старт с `request_key`, `client_disconnected`, завершение сторонним connection, повторный `start` отдаёт тот же `job_id` и ту же цепочку событий, `request_key_conflict` на другой запрос, `queued`-запись переживает остановку до spawn; `network_used=false`, `credentials_used=false`, `provider_cost_usd=0` | — (детерминированная часть закрыта тестами `opus_worktree_e3`) | — |
| E3b live | — | один отдельно авторизованный живой Codex Desktop record: запуск fixture-задания, разрыв, завершение вне клиента, переподключение и получение того же результата без повторной отправки, с точными app/build/config/rollback digest и вердиктом Root | — |
| Идентичность задания | `jobs.rs:536-604`: identity и admission до spawn, индекс ключа, idempotent-возврат существующего задания, отказ admission происходит до создания файла задания и до провайдера | — | версионированная схема/FSM задания и миграция синхронных записей |
| Видимость аварии | `jobs.rs:606-623`: `running` под worker-lock переводится в `interrupted` с явной ошибкой и **без** автоматического повтора; синтаксически невалидный JSON сообщается вместе с путём (`jobs.rs:54-60`); shape/status/UUID в исходном срезе не валидируются, это отдельное исправление текущей FSM-волны | наблюдение аварии в живом сеансе | детерминированные тесты disconnect/crash/orphan/storage-limit как единый набор |
| Liveness | heartbeat пишется (`jobs.rs:636-641`) | у heartbeat **нет ни одного потребителя** в `src/` — политика неактивности не реализована и не может считаться доказанной | политика неактивности heartbeat и абсолютный бюджет с одним атрибутируемым терминальным состоянием |
| Управление заданием | Production MCP отдаёт `start_claude_job` и `get_claude_job`; `start_opus_job`/`get_opus_job` принадлежат только credential-free fixture | — | cancel-поверхность: в `jobs.rs` и `mcp.rs` её нет |
| Хранение и уборка | admission кэша и учёт байт через общий storage-слой | — | append/replay/reconcile, классификация содержимого, квота байт, целостность, редакция и явная уборка, которая **сохраняет неполученный терминальный результат** |

Порядок зависимостей (из
[executable plan](../architecture/worker-orchestration-executable-plan.md), §5 и §7):

```
E3a (готово) → R04 (живой Desktop record) → Root принимает E3
   → H00 (плюс отдельная scope-авторизация)
   → S00 (нужны H00 и E10) → S01 → S02 → S03
```

Следующие действия и ещё не подтверждённые предпосылки:

1. **Подготовка R04 и отдельное окно живой проверки.** Требуются проверка
   текущих app/build/config/rollback digest, доступности fixture-команды
   `scalens opus e3-complete`, сохранности состояния и разрешённого способа
   разрыва/переподключения клиента. Worker этого не наблюдал; разрешение
   нельзя объявить единственным оставшимся входом. До фактической записи E3
   остаётся `incomplete`.
2. **Приёмка E3 Root'ом** — после того, как появится запись R04 с точными
   digest. Ни синтетический клиент, ни увеличенный synchronous timeout её не
   заменяют.
3. **Отдельная scope-авторизация H00** — она не выводится из того, что локальные
   durable-задания работают.
4. **H00 по остатку из таблицы выше**: cancel, liveness и абсолютный бюджет,
   append/replay/reconcile и миграция, классификация/квота/целостность/редакция,
   уборка, сохраняющая неполученный терминальный результат, и полный набор
   детерминированных тестов. Запись ограничена мостом и его контрактом.
5. **E10 (session adapters)** — независимая предпосылка S00, идёт параллельно
   H00.
6. **S00 → S01 → S02 → S03** — после H00 и E10. S01 дополнительно требует
   E7a, E2, E8 и E9; S02 требует E1; S03 — E0. Граф выше показывает
   основную цепочку, а не заменяет эти зависимости или scope authority.

Широкий H1, Session Manager, автоматизация Git/PR/deploy и GEPA promotion здесь
остаются **только планированием**: этот отчёт не является разрешением на них.

## 6. Петля снижения ошибок на существующих командах

Никакого нового сервиса, хранилища инцидентов и автоматического включения
уроков. Всё ниже — уже существующие команды одного бинаря.

1. **Сбой становится durable-фактом.** Неуспешное задание остаётся в своём
   файле; `scalens opus failures --state-dir DIR` читает эти же задания
   (второго хранилища нет) и выдаёт `request_identity`, безопасную проекцию
   ошибки, `failure_digest` и состояние review. Аргументы, prompt и вывод модели
   наружу не выходят. Наблюдённая стоимость сохраняется как наблюдённая, а
   неизмеренная остаётся `unknown`.
2. **Root атрибутирует причину.**
   `scalens opus review-failure --state-dir DIR --job-id UUID --review FILE`
   принимает ровно одну причину из `worker|brief|source|validator|environment|unknown`.
   Правила, которые нельзя ослабить самостоятельно: `unknown` не закрывает сбой;
   `verified_prevention` требует непустого regression evidence и ссылки на
   контроль или урок; review, привязанный к другому `failure_digest`, считается
   `stale_review`, и запись снова видна в backlog. Это прямо покрывает D и G:
   невоспроизведение не закрывает расследование.
3. **Оракул сначала, урок потом.** Предпочтительная профилактика — превратить
   правило в машинную проверку. Тогда урок становится `machine_covered`, не
   занимает 4096-байтовый бюджет и не вытесняет другие уроки (§2). Ослаблять
   проверку ради помещения в бюджет нельзя; допустимые ходы — машинная проверка,
   сужение области урока или разделение задачи.
4. **Урок остаётся кандидатом.** `scalens learning activate` и `deactivate`
   остаются Root-only, `active` означает лишь допуск к ограниченному trial.
5. **Проверка полезности без анекдотов.**
   `scalens learning evaluate-lessons --request FILE [--state-root DIR] [--now RFC3339]`
   только строит отчёт. Он сравнивает попытки с уроком и без него в
   сопоставимой области, считает различимые identity попыток и выдаёт
   `improvement_evidence` из `unobserved`, `insufficient_comparable_evidence`,
   `positive_observation_needs_holdout`, `counterevidence_observed`.
   Значения «доказано» в этом перечислении нет: даже лучший исход требует
   holdout. Рекомендация ограничена `keep`, `narrow`, `retire`,
   `guard_candidate` и ничего не включает, не выключает и не продлевает;
   смена model/harness/release или истечение срока дают `stale` и `retire`.
6. **Замыкание.** Только Root решает по отчёту; успешная сессия, которой не
   было, не изобретается, а единичный удачный trial не делает урок
   обязательным.

Оракулы этой петли зафиксированы тестами `tests/opus_failure_workflow.rs`
(`an_investigation_stays_visible_and_only_verified_prevention_closes_a_failure`,
`a_closed_failure_reopens_when_its_content_changes_and_keeps_the_old_review`,
`a_changed_private_failure_message_changes_the_failure_identity`,
`a_review_must_bind_the_exact_failure_of_a_failed_job`) и
`tests/learning_cycle.rs` (`evaluate_is_read_only_and_never_promotes_policy`) —
все прошли в этой попытке.

## Ссылки

- [Статус локального релиза](../product/scalens-release-status-20260909.md)
- [UAT-чеклист Preview](../product/session-command-center-preview-uat-checklist.md)
- [Executable plan](../architecture/worker-orchestration-executable-plan.md)
- [Текущий handoff](../../continue.md)

## Проверка Root

Root исправил происхождение прежних формулировок, production/fixture имена,
неполноту старой валидации job, дополнительные зависимости S01/S02 и
непроверенные предпосылки R04. Корректирующий model turn не был создан:
admission остановил его до job/provider по cache budget; эти ограниченные
поправки внесены Root при интеграции. Тесты Worker остаются его свидетельством;
итоговый Root gate записывается в scalens-fsm-acceptance-20260910.md.
