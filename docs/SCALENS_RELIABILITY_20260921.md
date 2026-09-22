# Надёжность Scalens: пакет scale21-build-scalens-v1

Дата: 2026-09-21. Исполнитель: `claude-opus-5`, route xhigh, Claude Code 2.1.278,
изолированный worktree. Это черновая поставка: приёмку и интеграцию выполняет Root.
Независимой критики нет: harness запретил subagents, дочерних агентов было 0 из
разрешённых 4, поэтому независимое ревью ждёт Root. Commit, push и запись в primary
checkout не выполнялись.

## Что сделано

| Волна | Результат |
|---|---|
| 1 | 6 новых публичных регрессий в не-Root тестах. Каждая отдельно проверена мутацией в scratch-зеркале |
| 2 | По исходнику не доказан ни один дефект, поэтому `src/` не изменён. Маппер P02 не написан: семантика не закреплена. Вместо него ниже точный контракт и fixture, проверенные настоящим CLI |
| 3 | Аудит jobs: воспроизводимых через публичный API ошибок учёта дубликатов и восстановления нет, три находки оформлены как предложения. Пробел fanout доказан по исходнику, предложение ниже |

Изменённые файлы: `apps/session-command-center-preview/tests/learning_experience.rs`,
`tests/opus_jobs_fsm.rs`, `tests/opus_mcp.rs`, а также этот документ. `Cargo.toml`,
`Cargo.lock`, `src/`, политики, routing, guards, quota, credential, permission и
catalog не менялись.

### Новые регрессии и что они различают

| Тест | Критерий | Неверная реализация, которую он ловит |
|---|---|---|
| `learning_experience::required_exact_card_follows_ordered_setters_worker_role_and_observed_effort` | 1 | required-карточка, отброшенная из-за `direction_mismatch_exact_scope`, считается доставленной. Selector игнорирует направление |
| `learning_experience::same_id_revision_cannot_rewrite_measured_cost_or_fill_unknown_identity` | 2 | при повторе сравнивается только `outcome`, а изменённая стоимость или identity тихо проходит как no-op |
| `learning_experience::experience_outcome_refuses_delivery_settlement_and_feedback_vocabulary` | 3 | `completed` (доставка job) принимается как статус опыта |
| `opus_mcp::feedback_records_only_its_own_reviewed_vocabulary` | 3 | feedback принимает `failed` из словаря опыта или `cause=unknown` |
| `opus_jobs_fsm::a_replayed_key_returns_unknown_effect_and_failed_work_without_dispatching_it_again` | 4 | повтор ключа заменяет interrupted-job новым job |
| `opus_jobs_fsm::a_busy_submission_writes_nothing_and_the_same_key_is_admitted_once_later` | 4 | при занятом `submit.lock` отправка идёт дальше без lock |

Мутации вносились только в зеркало под `$TMPDIR`. После каждой проверки файлы
восстанавливались, и `diff -r` подтвердил совпадение с worktree.

| Мутация | Новый тест | Существующие suites под той же мутацией |
|---|---|---|
| capsule: exact scope без сравнения направления | FAILED | не перепроверялись |
| preparation: omission `direction_mismatch_exact_scope` засчитан как доставка | FAILED | `experience_preparation_root` 14 ok, `pilot_preparation_root` 7 ok, прочие `learning_experience` 11 ok |
| experience insert: при одинаковом `outcome` повтор считается no-op | FAILED | прочие `learning_experience` 11 ok, включая старый replay-тест |
| experience: статус `completed` допустим | FAILED | прочие 11 ok |
| jobs start: interrupted при повторе заменяется новым job | FAILED | `opus_mcp` 9 ok, `opus_failures` 5 ok, прочие `opus_jobs_fsm` 9 ok |
| jobs start: `submit_lock(state).ok()` | FAILED | `opus_mcp` 9 ok, прочие `opus_jobs_fsm` 9 ok |
| mcp feedback: `failed` → Revised | FAILED | прочие `opus_mcp` 9 ok |
| mcp feedback: `FailureCause::parse_any` | FAILED | прочие `opus_mcp` 9 ok |

## Проверки

Все проверки шли в полном зеркале `$TMPDIR/mirror` с `CARGO_TARGET_DIR=$TMPDIR/target`,
флагами `--locked --offline` и зависимостями из существующего CARGO_HOME, без сети.

- Baseline до правок, `cargo test --locked --offline --test <suite>`, все с exit 0:
  `learning_experience` 9, `experience_preparation_root` 14, `experience_capsule_root` 9,
  `opus_jobs_fsm` 8, `opus_failures` 5, `opus_failure_workflow` 9, `opus_mcp` 9,
  `pilot_preparation_root` 7.
- После правок: `learning_experience` 12, `opus_jobs_fsm` 10, `opus_mcp` 10, все с exit 0.
  Точные итоговые счётчики приведены в отчёте исполнителя.
- `cargo fmt --check`: exit 0.
- `cargo clippy --locked --offline --all-targets -- -D warnings`: exit 0.
- Полный `cargo test --locked --offline --no-fail-fast`: exit 101, 492 passed, 2 failed, 1 ignored.
  Оба падения — отказ sandbox ячейки при записи вне задания:
  `deepseek_host::real_host_check_preserves_workspace_and_rejects_control_escape`
  (`~/.dsh/worker-cells/...`, Operation not permitted) и
  `opus_claude::isolated_calls_use_a_honored_private_scratch_across_resume_and_clean_it_up`
  (новая база `~/.scl-*`). Эти тесты и их исходники не менялись, а `src/` совпадает с
  baseline. Нужен gate Root вне ячейки.
- Первый полный прогон упал на `validation::tests::canonical_skills_validate`: зеркало
  было скопировано без `.git`, а корень репозитория ищется по наличию `.git`. Кроме того,
  cargo остановился на первом упавшем бинарнике. Это ошибка подготовки контроллера. В
  зеркало добавлен маркер `.git`, повтор шёл с `--no-fail-fast`.

## P02: контракт «проверенная квитанция → опыт» (ПРЕДЛОЖЕНО)

Кода маппера нет, и CLI не добавлялся. Опора в исходнике такая:

- `jobs/state.rs:15`: completed означает «доставлено», а не «принято». Непроверенная
  доставка в опыт не записывается, а файл job не меняется. Статус `completed`
  отвергается парсером опыта, CLI отвечает exit 2.
- Наблюдаемая identity исполнителя берётся из durable-результата:
  `actual_models` и `requested_effort`/`effective_effort` (`opus/mcp.rs:1251-1254`).
  Запрошенный high — нижняя граница. Отсутствующее или смешанное значение пишется как `unknown`.
- У подписки нет наблюдаемого API-счёта, поэтому `reported_usd=null`. Первая попытка
  получает `prior_experience_id=null`. Ревизия ревью Root — это отдельная запись с новым
  ID и `prior` на попытку. По указанию Root стоимость в ней неизвестна: все четыре поля null.

Ниже иллюстративная выжимка, не исполняемый JSON schema v1: полные объекты акторов
сокращены. Fixture использовал синтетическую identity, отдельное scratch-хранилище, настоящий
`scalens learning experience-record/experience-query`:

```json
{"experience_id":"synthetic-scalens-opus-job:00000000-0000-4000-8000-00000000a001",
 "prior_experience_id":null,
 "direction":{"executor":{"model_requested":"claude-opus-5","model_observed":"claude-opus-5",
   "effort_requested":"high","effort_observed":"xhigh"},"setters":["Astra, observed unknown"]},
 "outcome":{"status":"revised","cause":"brief"},
 "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":58196,"root_review_ms":null}}
{"experience_id":"synthetic-scalens-opus-job:00000000-0000-4000-8000-00000000a001:review-2",
 "prior_experience_id":"synthetic-scalens-opus-job:00000000-0000-4000-8000-00000000a001",
 "outcome":{"status":"revised","cause":"source"},
 "cost":{"reported_usd":null,"estimated_usd":null,"wall_ms":null,"root_review_ms":null},
 "tags":["p02-fixture","synthetic","metadata-revision"]}
```

Полные записи находились в `$TMPDIR/p02/*.json`; scratch-артефакты не включены
в поставку и не являются сохранённым воспроизводимым доказательством. Ниже — отчёт
исполнителя о прогоне, а не независимая проверка этих файлов. Результаты: попытка — inserted true; повтор — inserted false; ревизия —
inserted true; повтор ревизии — inserted false; та же попытка с `wall_ms` 60000 — exit 2,
already exists with a different record; `completed` — exit 2; query возвращает 2 записи,
`wall_ms` 58196 остался на попытке, у ревизии стоит null.

Открытые решения Root (Context Requests):

1. Формат source-qualified ID и суффикс ревизии. В fixture использован вариант
   `<source>:<job_id>` и `:review-<n>`; также есть открытый вопрос 1 в
   `docs/experience-receipt-ingestion-cases.md`.
2. Отображение `rejected` из feedback и `accepted_first_pass`/`accepted_after_rework`
   из AttemptReceipt в enum опыта: accepted, revised, failed или abandoned.
3. Типизированный признак ревизии метаданных. В схеме v1 его нет, теги — не контракт.
   Без признака потребитель, который считает записи вызовами модели, посчитает
   ревизию дважды. Нужна миграция или правило для потребителя.
4. Можно ли `telemetry.total_cost_usd_estimate` (list-price telemetry,
   `opus/mcp.rs:1270-1271`) записывать в `estimated_usd` или там остаётся null. Как
   округлять `duration_ms` (f64) до целого `wall_ms`.
5. Откуда брать наблюдаемые identity setters и reviewers: в job их нет.
6. Синтетическая копия формы существующих metadata-correction записей. Сами записи в
   `~/.codex/state/orch/experience.sqlite3` исключены из ячейки и не читались.

## Fanout: полный видимый ряд против последнего addendum

Доказательство по исходнику. `ClaudeStreamGuard::consume` хранит только событие
`result` (`opus/claude.rs:1652-1654`). Текстовые блоки assistant читаются лишь для
guard-проверок (`1641-1648`, `1679-1751`) и не сохраняются. `call_claude` берёт
`raw.result` (`2449`), `delegate_to_opus` публикует его как `result` (`opus/mcp.rs:1266`),
а `jobs::run` сохраняет этот объект в durable job. Поэтому в job остаётся только текст
финального события. То же видно в наблюдении `docs/archive/2026-09-waves/night-shift-20260921.md:76-80`: у t3 в
`result` оказались только поздние поправки, план пришлось восстанавливать из transcript.

Минимальное предложение (не реализовано: `claude.rs` и `mcp.rs` вне writable-путей,
и меняется публичный контракт):

1. Guard собирает по порядку текстовые блоки верхнего уровня, с ограничением размера.
2. Аддитивное поле результата — полный ряд либо минимум `visible_text_block_count`,
   его SHA-256 и `result_is_last_block_only`. Durable job сохраняет его через `Completed`.
3. Потребитель: при count > 1 Root принимает работу только по полному ряду.
4. Тест: план → Agent → текст субагента → addendum → result=addendum. Ожидается ряд
   [план, addendum] без текста субагента. Реализация «только result» тест не проходит.

Чего не хватает: в исходнике и fixtures нет признака, отличающего текст верхнего уровня
от текста субагента (`parent_tool_use_id` в репозитории не встречается). Нужен реальный
stream-json fixture хода fanout=small из Claude Code 2.1.278, разрешение на `claude.rs`
и `mcp.rs` вместе с MCP description, SKILL и evals, а также решение по размеру и приватности.

## Аудит jobs (волна 3)

- J1, не воспроизведено, предложение. `jobs.rs:599-600`: сначала пишется запись job,
  потом key-индекс. Если процесс упадёт между этими записями, останется queued-запись
  без индекса и без worker, и повтор того же ключа создаст второй job. Внешний эффект
  при этом не удваивается: worker запускается только после индекса (`jobs.rs:601`), а
  provider вызывается только после durable claim (`jobs.rs:656-662`). Но сирота навсегда
  остаётся нетерминальной для storage accounting (`records()`). Варианты — писать индекс
  первым (fail-closed) или сверять под `submit.lock`. Нужно решение Root.
- J2, так задумано. queued-job с погибшим до claim worker автоматически не
  перезапускается. Явный безопасный relaunch возможен: queued означает, что вызова не
  было, а dispatch защищён worker lease. Но это новая команда Root.
- J3, путь сбоя. Если финальная запись после вызова (`jobs.rs:689-699`) не удалась, job
  позже станет interrupted без стоимости в своём файле. Usage при этом остаётся в
  journal делегации: при успехе он дописывается до возврата результата
  (`opus/mcp.rs:1233`). Без внедрения сбоя это не проверить.

## Единицы опыта

1. Суммарно 21 существующий prepare-тест Root (14 + 7) не заметил мутацию «omission по
   направлению засчитан как доставка». Её поймал только новый тест. Для обязательной
   доставки нужно покрывать каждую причину omission. Источник — таблица мутаций выше.
2. Replay-тест, меняющий только `outcome`, пропускает хранилище, которое сравнивает
   только `outcome`. Различает смена стоимости или identity под тем же ID. Источник —
   мутация insert.
3. Ошибка контроллера: `$AID:r` в zsh-heredoc испортил ID fixture
   (`...a001eview-2`), и CLI честно принял его как допустимую строку. Нужно писать
   `${AID}` и сверять ID после генерации. Источник — прогон `$TMPDIR/p02/state`
   (сохранён) и `state2`.
4. Ошибка подготовки: зеркало без `.git` плюс fail-fast оставили непрогнанными 54 из 55
   тестовых бинарников за одним падением. Нужны маркер `.git` и `--no-fail-fast`. Источник —
   `$TMPDIR/logs/full-test.log` и `full-test2.log`.
5. Ошибка парсера `record_opus_feedback` приходит как JSON-RPC -32602 с
   `data.code=invalid_params`, а не как ошибка инструмента. Тест потребителя должен
   читать `error`. Источник — `opus/mcp.rs:390-395` и новый тест.

## Следующие готовые задачи

1. Root решает P02 1-5, после этого чистый маппер в `learning/experience` с этими fixtures.
2. Root даёт stream-json fixture и доступ к `claude.rs`/`mcp.rs`, после этого фиксация видимого ряда fanout.
3. Решение по J1, затем правка `jobs.rs` с тестом на заранее подложенную сироту.
4. Gate Root: `./scripts/check.sh` вне ячейки, включая два отказавших в ячейке suites.

Рецепт интеграции: перенести diff трёх тестовых файлов и этот документ, затем
`./scripts/check.sh`. Изменений в `src/` нет. Usage и стоимость этого хода исполнителю
не видны: unknown.
