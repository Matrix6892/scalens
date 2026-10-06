# T3 Code → план усиления Scalens — 2 октября 2026

**Статус: предложение для рассмотрения, без применения изменений поведения.** Результат этого шага — исследование и спецификация работ. Код, действующие инструкции, конфигурация и установленные skills не изменены. Opus выключен; пять помощников исследования работали на Sol 6.1 / high, без вложенного делегирования. Root проверил ключевые выводы по исходникам. Это проверка фактов исследования, а не независимое ревью реализации другой моделью или другим производителем.

Рекомендация: сначала усилить целостность выполнения и окончательных решений, затем точность статусов. Из `main` особенно полезна история файлов до/после каждого хода; из V2 — владение сессией, разделение результата и его доставки, проверки поведения через настоящий runtime с подменённым транспортом. Полная перестройка Scalens по образцу T3 не обоснована.

Документ дополняет [предыдущий аудит](/Users/mshkurat/repos/scalens/docs/research/scalens-orchestration-audit-proposal-20261002.md), а не заменяет его. Конфликт `finish`, единственный владелец сессии и расширение протокольных проверок уже были кандидатами. Новые результаты углубления: неоднозначность повторного `result`, ошибки отображения прогресса, исторический diff correction, ограниченная сводка сохранённых cycles, конкретные отрицательные примеры для будущих адаптеров и передачи контекста.

## 1. Область и сила свидетельств

Проверенная версия Scalens: `169e8e97e2bf1f87ec57456745f73901c52dbd8f`, ветка `codex/backlog-sweep-20261002`. Ссылки Scalens ниже ведут в текущий checkout; выводы относятся к этому HEAD.

| Источник | Закреплённая версия | Что означает наличие кода |
| --- | --- | --- |
| T3 `main` | `54084ae1e6c32809db040e4fa571c80fdf2d8ae4` | Реализация в основной ветке; запуск или выпуск конкретной функции здесь не проверялся |
| T3 V2, `t3code/codex-turn-mapping` | `66a91077f9abf6e171aad0ceab2519d7272f3ff3`, [PR #2829](https://github.com/pingdotgg/t3code/pull/2829) открыт и не объединён | Реализация в ветке; её нельзя считать возможностью `main` |
| `split-stack/subagent-work-units` | `e6d856b93e636f2d458f5d1c7cbf15b476e6ad3d`, [PR #1199](https://github.com/pingdotgg/t3code/pull/1199) закрыт без merge | Исторический пример модели единиц работы |
| `t3code/subagent-workflow-sidebar` | `a40376b28f77240ce2c9bedee1d82fb3573950e1` | Веточная идея сводки работы; состояние merge не используется как доказательство |
| `subagent-obs/01-contracts` | `c0a38525eab4be5480a8f40bb0d5faceebab3fc4`, [PR #4779](https://github.com/pingdotgg/t3code/pull/4779) закрыт без merge | Не путать с [PR #4768](https://github.com/pingdotgg/t3code/pull/4768), объединённым **в V2**, с другим SHA |
| `checkpoint-v2/restore-safety` | `02dbeef34d8905bb83f171818deda925e6161c23`, [PR #12338](https://github.com/pingdotgg/t3code/pull/12338) закрыт без merge | Самостоятельная ветка не доказывает поставленное поведение; нужные ограничения отдельно читаются в закреплённом V2 |
| `demo/logfire-orchestrator-do-not-merge` | `5b64ff52f579315fd197a2188bab2ae27d71e95a`, [PR #12014](https://github.com/pingdotgg/t3code/pull/12014) закрыт без merge | Tip отменяет прежнее demo; это не действующая система телеметрии |

Публичного ref с буквальным названием `v2orcestration` в доступных refs не обнаружено. Исследование V2 относится к указанной ветке PR #2829. В `main` есть прежняя `orchestration`, checkpointing, provider compatibility и resource telemetry; `orchestration-v2`, `OrchestratorMcpService` и `NotificationMailbox` проверены в V2.

**Тесты и провайдеры в этом исследовании не запускались.** Ссылка на тест означает, что он найден и прочитан. Для предложенных сценариев Scalens есть основание в исходниках, но нет выполненного здесь воспроизведения или подтверждённого живого инцидента. Прежний [final-gate.json](/Users/mshkurat/.codex/state/scalens/backlog-sweep-20261002/final-gate.json) содержит 975 passed, 1 ignored и 151 структурно проверенный XML eval; это предыдущая проверка текущего HEAD, не проверка предлагаемых изменений.

## 2. Механизмы T3 и их применимость

**Session** — история работы конкретного исполнителя; **job** — один сохраняемый запуск, а **cycle** — подготовка, понимание задания, выполнение и решение Root. Например, два разных jobs могут попытаться продолжить одну session. **Correction** — отдельный ход исправления результата. **Diff** — сравнение файлов двух состояний. **Replay** — локальное воспроизведение событий внешнего CLI без вызова модели.

**Контракт** задаёт обещанное поведение и ошибки модуля. **Контрольная сумма, или digest**, связывает запись с точными байтами: после их изменения сумма станет другой. **H1** — будущая Worker Orchestration, остающаяся planning-only; **P00** — уже отдельный ограниченный пилот, не разрешение включить H1.

| Механизм | Основание T3 | Решение для Scalens |
| --- | --- | --- |
| По одному владельцу на идентичность сессии | V2 [ProviderSessionManager:1549](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L1549), [KeyedSerialExecutor:55](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/KeyedSerialExecutor.ts#L55) | Адаптировать как межпроцессную защиту; P1 |
| Запоздалое завершение относится к своему ходу | Main [ProviderRuntimeIngestion:1817](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/orchestration/Layers/ProviderRuntimeIngestion.ts#L1817-L1857); V2 [RunExecutionService:400](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/RunExecutionService.ts#L400-L455) | Усилить существующий guard итогов; P2b. T3 не доказывает запрет двух разных итогов одной turn |
| Повтор команды возвращает сохранённый результат | V2 [EventSink:493](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/EventSink.ts#L493-L548) | Submission уже защищён в Scalens; сравнить смысл решения в `finish`, P2a |
| Статус выводится из текущей работы и причины отказа | V2 [SubagentProjection:186](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/SubagentProjection.ts#L186-L251) | Исправить неточные сообщения; сводку нескольких cycles проверить пилотом, P3 |
| Точные снимки файлов каждого хода | Main [CheckpointStore:56](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/checkpointing/CheckpointStore.ts#L56), [CheckpointDiffQuery:141](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/checkpointing/CheckpointDiffQuery.ts#L141-L175) | Пилот неизменяемой истории correction без restore, P4 |
| Настоящий runtime, локально заменённый транспорт | V2 [DeterministicRuntime:5](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/DeterministicRuntime.ts#L5-L12), [OrchestratorReplayRecovery:26](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/testkit/OrchestratorReplayRecovery.integration.test.ts#L26-L53) | Расширить имеющиеся process fixtures, P5 |
| Возможности объявлены отдельно от согласованных с провайдером | V2 [AcpAdapterV2:637](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/Adapters/AcpAdapterV2.ts#L637-L669), [runtimePolicy:290](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/packages/contracts/src/orchestrationV2.ts#L290-L327) | Отрицательные проверки будущего E0/E1; текущий adapter не объявлен дефектным |
| Бюджет истории учитывает окончательное кодирование и пропуски | V2 [ContextHandoffBudget:213](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ContextHandoffBudget.ts#L213-L280) | Уточнение будущего S02/E0; не вводить portable fallback |

## 3. Пять пакетов работ

Порядок ниже отражает целостность системы; самый маленький первый эксперимент — P2a. P1–P3 содержат исправления текущего поведения. P3b и P4 сначала должны доказать полезность пилотом. P5 — усиление способа проверки, не новый orchestration runtime.

### P1. Единственный исполнитель продолжаемой сессии

**Предпосылка / проблема.** Два разных request keys с одинаковым `session_id`, либо synchronous вызов и durable job, могут прочитать одну историю и писать в retained worktree одновременно. [execution.rs:693](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:693) читает историю без отдельной session-exclusive защиты. Job lock защищает UUID job; shared leases [storage.rs:248](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/storage.rs:248) исключают сборку кеша, но допускают нескольких исполнителей. Результаты и атрибуция изменений могут смешаться. Пересечение в настоящих запусках не установлено.

**Решение и обоснование.** Перед чтением истории брать отдельную файловую блокировку сессии, общую для обоих входов. Это адаптация keyed ownership T3 к нескольким процессам Rust. Не делать общую controller/worktree lease exclusive: это остановит независимую параллельную работу.

**Спецификация.** Владелец — `ExecutionService`; хранение lock — существующий `storage`, стабильный файл под `<state>/leases/`, вне `target`. Ключ: каноническое bridge state + проверенный session ID; произвольный ID не становится путём файловой системы. Блокировка берётся до `find_session_context`, удерживается через вызов, self-check, публикацию результата и завершение cleanup. Второй вход возвращает `session_execution_in_progress` до task provider. Разные session допускаются параллельно. Ошибка открытия/проверки lock закрывает вход, не понижает защиту до process-local mutex.

```text
resume(session) → проверить идентичность → try exclusive session guard
busy → явный отказ, provider calls = 0 для второго входа
owned → прочитать историю → существующие admission/execution/publication
known process + cleanup completion → освободить guard
unknown owner-loss/cleanup → сохранить неизвестность, запретить unsafe resume
```

Файловая блокировка снимается после смерти владельца; это **не доказательство** остановки потомков. Первый implementation brief должен проверить действующий supervisor и выбрать минимальный устойчивый запрет resume при таком неизвестном исходе, прежде чем утверждать полноту P1. Timeout ожидания ответа не прекращает владение живого исполнения.

**Границы и места.** [execution.rs:693](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:693), [storage.rs:270](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/storage.rs:270), существующие concurrency/recovery tests. Изменение описать у текущего владельца lifecycle reference. Не менять маршруты, лимиты fan-out, collector, Root acceptance или finalization.

**Приёмка.** Управляемые процессы с барьером: same-session/different keys; sync+durable; два процесса Scalens; разные sessions как контроль; ошибка провайдера; timeout ожидания и задержанная cleanup; смерть владельца с ещё живым потомком. Второй писатель не доходит до transport, независимый проходит, неизвестный исход не вызывает повтор. Существующая collector-защита сохраняется. Реализацию отклонить, если защита заканчивается вместе с клиентским ответом или охватывает только один процесс.

**Ожидаемый результат / цена.** Параллельные packets не смешивают историю и файлы одной session. Цена — lock и понятный busy-отказ при конфликте; сложная часть — доказательство остановки после crash. Уверенность высокая в пробеле существующих блокировок, средняя в полноте предлагаемого recovery до эксперимента. Частота и экономия не измерены.

**Оговорка о T3.** Checked V2 удаляет session entry [до cleanup:720](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L720-L734); timeout допускает `released` [до позднего завершения:754](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ProviderSessionManager.ts#L754-L801). [PR #11492](https://github.com/pingdotgg/t3code/pull/11492) открыт и не включён в проверенный SHA. Его предложение нельзя выдавать за уже обеспеченную гарантию T3.

### P2. Сохранённый итог нельзя молча заменить другим

Два отдельных подзадания с общим эффектом: Root видит именно то решение и тот итог попытки, которые сохранены. Они принадлежат разным владельцам и могут проверяться независимо.

**P2a — решение Root при `cycle finish`. Проблема.** [cycle.rs:1665](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1665) при одной существующей experience row принимает её ID без сравнения с новым `FinishRequest`. Например, раньше записано `failed`, а новый вызов передаёт `accepted`: cycle закрывается со старой row, создавая впечатление записи нового решения. [Тест crash replay:1526](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:1526) покрывает совпадающее решение, не конфликт.

**Решение / спецификация P2a.** Сравнивать каноническое смысловое решение с сохранённой row. Использовать существующего владельца `Judgment` [capture.rs:64](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/learning/experience/capture.rs:64), не отдельную схему с дублирующими правилами. Сравнивать verdict, cause, task_family, lessons, hidden_oracle, root_minutes, commit, а также выводимые project/work_class/source job binding. Служебные generated ID/time не участвуют; optional отсутствие сохраняет нынешний смысл, неизвестное не равно нулю. Канонизация повторяет существующую capture validation; порядок lessons менять только если существующий контракт считает его несущественным.

```text
нет row → существующий capture и закрытие cycle
ровно одна row + совпадающий смысл → crash replay без новой row
ровно одна row + иной смысл → finish_judgment_conflict, cycle/store неизменны
несколько rows → существующий явный отказ
изменить принятое решение → существующий learning capture --prior ID
```

Владелец — `cycle::finish` и read API learning store [capture.rs:139](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/learning/experience/capture.rs:139), сегодня возвращающее только IDs. Конфликт выводит ID и различающиеся безопасные поля, не весь private payload. Backward compatibility: старая row сравнивается по достоверно сохранённым полям; недостающие обязательные данные дают явный отказ, не выдуманный match. Полный EventSink/outbox T3 для этого не нужен; его replay guard сам по себе не сравнивает полный payload.

**Приёмка P2a.** Прерывание между capture и cycle save: одинаковый повтор закрывает cycle, row одна. Изменения verdict/cause/family/lesson/oracle/time/commit отказывают и не меняют bytes cycle или rows store. Явная correction через `--prior` работает по прежнему контракту. Не считать `captured` с verdict `failed` принятой работой.

**P2b — итог CLI. Проблема.** [claude.rs:1908](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/claude.rs:1908) заменяет `final_result` каждым новым `result`; ошибка разбора превращает его в `None`. Сценарий fixture: success с permission denial → clean success того же session/model → exit 0. Последующая [проверка permissions:2661](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/claude.rs:2661) видит только последний итог. Это вывод из кода; достижимость в настоящем CLI не подтверждена. T3 даёт пример точной привязки lifecycle к turn, но checked V2 тоже не запрещает конфликтующие terminal одной turn.

**Решение / спецификация P2b.** `ClaudeStreamGuard` одной invocation хранит первый валидный `RawClaudeResult` и полный JSON. Одинаковый повтор JSON по значению, независимо от порядка object keys, — no-op. Отличающийся повтор — `claude_result_conflict`; неразбираемый result — `claude_result_unreadable`. Первый итог не стирается. Существующий refusal path останавливает процесс и сохраняет полученное raw evidence. Доставка не объявляется до прежних exit/subtype/model/session/permission/timeout/drain checks. Retry/fallback не добавляется.

Перед включением проверить, допускает ли выбранный CLI легитимные несколько top-level results. Если допускает — сначала различить root и auxiliary result по подтверждённому протоколу. Успех второго события не является основанием игнорировать первый отказ.

**Приёмка P2b.** Guard cases и production process fixture: один success; идентичный повтор; denial→success; failed→success; malformed→success; success→malformed; неверная session→правильная. Для конфликта: нет delivered, один executor call, сохранены полученные события, прежние model/fan-out/timeout проверки не ослаблены. Новые тесты используют существующий [opus_claude.rs:97](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_claude.rs:97), не модель.

**Ожидаемый результат / цена P2.** P2a устраняет ложное подтверждение решения Root; P2b исключает молчаливый выбор последнего удобного итога. Два небольших изменения существующих модулей, без нового journal. Риск P2a — несовместимая канонизация старых rows; P2b — допустимые протокольные результаты разных типов. Уверенность высокая в обоих исходниковых сценариях, средняя в практической частоте P2b. Экономия обычного успешного хода не заявляется.

### P3. Честный прогресс и восстановление обзора работы Root

**Предпосылка / проблема P3a.** Потерявший владельца job имеет `interrupted` без `finished_at` [jobs/state.rs:257](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs/state.rs:257). [duration:2020](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:2020) при started/no finish всё равно выводит растущее `running for`. Отдельно [model_invoked:2328](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:2328) означает наличие intent, а не доказанный запуск: [evidence.rs:283](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/evidence.rs:283) определяет unknown как неизвестный исход. В immutable outcome уже есть `process.launch` [evidence.rs:213](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/evidence.rs:213), но безопасный handle отдаёт пути, не это наблюдение.

**Решение / спецификация P3a.** Facts принадлежат `jobs::state` и `opus::evidence`, `cycle` только отображает. `running for` — только running; известные start/finish дают `ran`; terminal без finish даёт неизвестную длительность или отсутствие длительности. Не сочинять timestamp завершения. В validated evidence handle добавить `launch_observation`: `launched | launch_failed | not_launched | not_observed | unknown`. Значение брать только из identity-checked outcome; отсутствие/старый формат — unknown, malformed evidence — существующий typed refusal. `absent_intent` отображается отдельно как отсутствие намерения, не поддельный outcome.

Legacy `model_invoked` оставить консервативным admission-фактом и объяснить его смысл в текущем reference. Новый диагностический enum **не меняет** redispatch admission. Подтверждённый spawn процесса не означает успешный запрос/ответ модели. Prompt, raw output, аргументы и stderr для сводки не читаются.

**Приёмка P3a.** Text status для interrupted/start/no finish не содержит `running for`; controls — running, completed, malformed timestamp. Evidence cases: absent intent, intent-only, native launch failure, not_launched, not_observed, launched/parser failure, old/malformed record. Повтор обычного статуса сохраняет его нынешний refresh контракт; отдельная чистая проекция не пишет. Существующий [redispatch refusal:2675](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/scalens_cycle.rs:2675) для неизвестного исхода остаётся: ноль новых provider calls.

**P3b — условный пилот сводки известных cycles.** Root после потери контекста вручную сопоставляет несколько jobs/attempts/captures. [CycleRecord:327](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:327) уже содержит эти связи; [open_jobs:546](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:546) показывает unresolved jobs и намеренно исключает terminal. Это гипотеза лишнего чтения, не дефект recovery.

**Спецификация P3b.** Одна Root-only CLI report-команда принимает явный ограниченный список cycle handles, возвращает только saved facts: packet/digest, persisted_state, current job и prior attempts/reroutes refs, capture experience_id, saved updated_at, observed_at и hash ровно прочитанных bytes. Предел входа фиксируется в Brief пилота для ограничения вывода; он не выводится из лимита пяти параллельных Workers. Дубликаты handles нормализуются явно; per-entry ошибка не скрывает другие результаты. Ни body результатов, ни prompts/credentials не выводятся.

Читать и проверять одну и ту же порцию bytes для записи и её digest. [load:1703](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1703) — подходящий существующий read contract; [status:1090](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/cycle.rs:1090) вызывает refresh и может save, поэтому его нельзя переиспользовать для чистой report-команды. Нет job get/recovery, записи файлов/DB, model calls, dispatch, finish или capture. Batch не является атомарным live snapshot разных cycles. Перед действием Root обновляет конкретный cycle обычным status и проверяет gates. `captured` и capture ID не доказывают verdict `accepted`.

**Обоснование.** V2 отделяет текущий run от доставленного результата. Веточный [threadAgents:81](https://github.com/pingdotgg/t3code/blob/a40376b28f77240ce2c9bedee1d82fb3573950e1/packages/client-runtime/src/state/threadAgents.ts#L81-L186) группирует identities и исключает двойной учёт container/member. Для сохранённой сводки Scalens достаточно своих IDs/hashes; новый work-unit registry, mailbox и completion FSM не нужны.

**Приёмка пилота P3b.** Mixed running/execution_ready/captured, старый failed и новый resumed attempt, missing/нечитаемый record, изменение записи между entries. Проверить точные IDs, отсутствие bodies, одинаковые file/DB hashes до/после и ноль provider calls. Сравнить восстановление тех же решений Root по individual outputs и proposed report: ошибки атрибуции, число чтений, время и подготовка сводки. Если неизбежный refresh съедает всю пользу или нет повторяющегося потребителя, оставить existing commands.

**Ожидаемый результат / цена P3.** Прерванная работа не выглядит живой, неизвестный запуск не выглядит подтверждённым. Сводка может сократить восстановление обзора без новых полномочий. P3a — малая стоимость; P3b добавляет CLI/format maintenance и риск устаревшего представления. Уверенность высокая в P3a, средняя в полезности P3b; размер выигрыша неизвестен.

### P4. Неизменяемая история файлов каждой correction

**Предпосылка / проблема.** Root принял решение запросить исправление одного файла; следующая correction переписала тот же файл. Сейчас [worktree.rs:358](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/worktree.rs:358) считает baseline→current, [profile.rs:75](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/profile.rs:75) хранит summary/hash без прежних file bytes; [execution.rs:1482](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/execution.rs:1482) записывает этот совокупный результат. Для отдельной проверки correction Root должен сам сохранить предыдущие байты. Это лишняя работа review, не заявленная потеря primary или обход acceptance.

**Решение и обоснование.** Сохранять точные before/after состояния каждой явной invocation и давать исторический diff. В `main` T3 [CheckpointReactor:285](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/orchestration/Layers/CheckpointReactor.ts#L285-L305) сравнивает реальные refs, не выдумывает HEAD при отсутствии baseline; [CheckpointDiffQuery:141](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/checkpointing/CheckpointDiffQuery.ts#L141-L175) читает точный исторический диапазон. Полезен этот механизм чтения; restore не требуется.

**Спецификация пилота.** Bridge controller владеет immutable workspace evidence, Worker не может его менять. Binding: worktree owner, session, invocation, phase, prepared digest, baseline. `pending → ready | unavailable`; terminal ref не перезаписывается. Capture до provider и после output выполняется в доказанном managed worktree под существующими leases и после P1. Хранить tracked/nonignored untracked bytes, modes и допустимые symlink targets по действующим bounds. Private storage либо private Git index/object namespace выбираются по измеренной стоимости; primary index/refs/HEAD и пользовательский staging не меняются.

```text
одна invocation → immutable before_ref + after_ref + binding
read_diff(before_ref, after_ref) → точные изменения + полнота
неверный binding → workspace_evidence_binding_mismatch
изменение во время capture → workspace_evidence_changed_during_capture
нет исторических bytes / quota → workspace_evidence_unavailable
missing history → ошибка, без fallback на current FS/HEAD
```

Нынешний cumulative `diff_sha256`, frozen writable_paths и Root gate сохраняются. Ошибка evidence не стирает delivery/cost, но запрещает утверждать полноту исторического diff. Внешние изменения могут попасть в интервал: snapshot доказывает состояние файлов, не авторство. Каноническое сравнение не игнорирует whitespace; любые фильтры — явно помеченное отображение. Retention/quota должны быть ограничены в Brief; очистка истории не восстанавливает её из живого дерева.

**Места / зависимости.** `opus/worktree.rs`, `opus/profile.rs`, `opus/execution.rs`, существующие worktree tests и lifecycle reference. Сначала P1; иначе снимок может смешать двух исполнителей. [src/snapshot.rs](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/snapshot.rs) хранит transcript snapshots, его название не означает готовое хранилище файлов.

**Приёмка.** Scratch fixture со staged/dirty/untracked, execution, двумя corrections, изменением/откатом/добавлением/удалением файлов. После нового хода, restart и изменения live workspace оба исторических diff и cumulative diff восстанавливаются точно. Negative cases: missing ref, wrong owner, mutation during capture, symlink escape, quota exhaustion. Primary state не меняется; partial не выдаётся за complete. Затем сравнить review одинаковых correction cases с/без истории, учитывая snapshot latency, disk bytes, чтение и время Root. При отсутствии выигрыша полного цикла — defer, без claims об экономии.

**Ожидаемый результат / цена.** Root видит, что изменило конкретное исправление и какие прежние изменения оно удалило. Выигрыш ожидается на нескольких corrections; простому одноходовому заданию польза мала. Цена — дисковое хранение исходников, capture latency, защита от разорванного чтения и Git clean filters. Уверенность высокая в delta, средняя в положительном полном эффекте.

### P5. Проверки протокола через существующий процессный путь

**Предпосылка / проблема.** [opus_claude.rs:97](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_claude.rs:97) уже подменяет CLI, а [guard cases:649](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/tests/opus_claude.rs:649) строят часть событий вручную. Возможна разница между отдельной проверкой JSON и порядком реального потока process→capture→guard→job. Пробел качества проверок — гипотеза, не вывод из общего числа tests.

**Решение / спецификация.** Расширять эту fixture ровно под существенный инвариант: настоящие runner/parser/evidence/job, заменён только transport модели. Metadata содержит протокол/harness, дату, сценарий и происхождение. Synthetic trace явно называется synthetic; реальная очищенная запись — recorded. Не коммитить runtime telemetry, OAuth или частные prompts. Новые живые Opus calls ради записи сейчас не выполнять; при отсутствии разрешённого очищенного trace начать с synthetic и ждать обычного разрешённого запуска.

Первое опорное покрытие — process fixture P2b; новый fixture P5 добавлять только для ещё не покрытого lifecycle case с поздней/чужой identity либо неизвестным исходом. Проверять семантику, важный порядок, исходящие model/tools/cwd/permissions и конечный job/evidence. Не сравнивать лишний текст или реальные timestamps. Использовать управляемые fixtures и barriers вместо ожидания реального времени; не вводить универсальный replay framework или TypeScript/Effect runtime T3.

**Приёмка.** Fixture проходит корректный runtime и ловит намеренно сломанный вариант соответствующего guard, например игнорирование первого conflicting result. Подтверждаются single call, отсутствие повторного dispatch, сохранение first failure и unknown cost. Один replay не считается доказательством работающей живой авторизации, сети или актуального протокола провайдера. Reject дополнительный fixture, если равносильное покрытие уже существует или он требует production abstraction только ради теста.

**Границы / эффект.** Владелец — существующие `tests/opus_claude.rs`; один сквозной случай в `opus_recovery.rs`/`scalens_cycle.rs` только при новом cross-module contract. P5 следует за freeze P2b, чтобы не дублировать его тесты. Root проверяет discrimination и выполняет общий gate. Ожидаемый результат — обнаружение protocol regressions без расходов подписки; цена — очистка и поддержка fixtures, дополнительное время gate. Уверенность высокая в методе, средняя в новой пользе над текущим покрытием.

## 4. Что включить в будущие спецификации, не добавляя сейчас runtime

Эти сведения полезны владельцам уже запланированных E0/E1/S02/E6. **E0** проверяет возможности host/адаптера, **E1** — реальную изоляцию процесса, **S02** — первый ограниченный Worker path, **E6** — сравнение качества и полной стоимости harness. Их владельцы уже заданы в [technical spec:1595](/Users/mshkurat/repos/scalens/docs/architecture/worker-orchestration-technical-spec.md:1595); это не новые текущие пакеты и не активация H1.

### Доказательство возможности адаптера

Объявленное свойство, подтверждение при подключении и независимая проверка поведения — разные свидетельства. Например, help содержит effort `high`, setter принимает его, но effective model работает с `low`. V2 [configureSession:6170](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/Adapters/AcpAdapterV2.ts#L6170-L6215) пропускает неподдержанные настройки/значения, а отказ setter превращает в warning и оставляет default провайдера; этот подход для required settings Scalens неприемлем.

Предлагаемое уточнение существующего E0 receipt: property/operation, `evidence_kind = declared | negotiated | conformance`, effective value, protocol digest, enforcement owner. Required model/effort/billing/quota/access допускаются только на силе свидетельств, достаточной для соответствующего свойства. Наличие approval callback не доказывает ограничение встроенных инструментов провайдера; место исполнения ограничения доказывается отдельно. Native enforcement не заменяет обязательные Shell Containment и Execution Cell E1 — изоляцию агента и отдельную среду запуска инструментов. Неброкеруемый встроенный инструмент блокирует маршрут по [канонической спецификации:1121](/Users/mshkurat/repos/scalens/docs/architecture/worker-orchestration-technical-spec.md:1121). Unknown required property — типизированный отказ до task send; optional ограничение заранее принадлежит Root.

Offline negative fixtures: effort отсутствует; setter accepted, effective mismatch; approval callback есть, native/outer containment не доказана. Положительный контроль — exact values и доказанная граница. Результат — эти случаи отказывают до передачи task/context. Current [harness.rs:785](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/harness.rs:785) и qualification сохраняются; текущие routes не объявлены ошибочными. Риск — ненужная универсальная taxonomy; ограничить свойствами common subset двух E0 routes.

### Сохранность обязательного контекста после кодирования

**Context Capsule** — принятый Root минимальный пакет требований, данных и ограничений для Worker. Его цель — передать нужное без загрузки всего разговора. JSON escaping, role wrappers и UTF-8 могут увеличить размер или изменить канал передачи.

V2 [historyCost/selectHistory](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ContextHandoffBudget.ts#L213-L280) учитывает native/text JSON bytes, выбирает intact items, сохраняет omitted IDs и прямо исключает перенос native tool/reasoning state. [ContextHandoffService:449](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/ContextHandoffService.ts#L449-L480) использует эту history path. Отдельный 240-character summary path не описывает весь handoff; документация не полностью отражает это различие.

Уточнение S02/ContextAssembler: чистая `encode_for_host(capsule, optional_history, limits)` возвращает encoded context либо `ContextNotRepresentable`, без provider call. Receipt содержит Capsule digest, обязательные criterion IDs, final envelope digest/bytes, delivery channel, omitted optional IDs и `native_state_transfer = none`. Mandatory bytes/контракты сохраняются либо маршрут отказывает; summary не заменяет accepted Capsule. Optional recovery handles подчиняются текущему AccessContext — разрешённому чтению конкретных данных. History не становится инструкцией более высокого приоритета.

Fixtures: русский текст/emoji/quotes/backslashes, лимит на границе после encoding, неподдержанный instruction channel, обязательный invariant внутри большого item, одинаковая coverage native/text representations. Не переносить численный запас T3 в 256 bytes как доказанный лимит Scalens. Ожидаемый результат — отсутствие молчаливой потери требований при новых hosts; эффект проявится при втором адаптере. Не добавлять automatic provider switch, новый summarizer или полную историю по умолчанию.

## 5. Уже покрыто, не подходит и требует данных

| Направление | Решение и причина | Что снимет неопределённость |
| --- | --- | --- |
| Dirty/staged/untracked baseline, source freshness, path grants | Уже покрыто: [worktree.rs:60](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/worktree.rs:60), [prepared.rs:820](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/prepared.rs:820). Начальный checkpoint повторно не строить | Новое несоответствие конкретному инварианту |
| P00 accepted artifact rehash и exact reviewed diff при finalization | Уже покрыто: [git_stage.rs:304](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/p00/git_stage.rs:304), [mcp.rs:381](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/mcp.rs:381). P4 не заменяет эти gates | Отдельный сценарий generic acceptance receipt, если текущих refs недостаточно |
| Job identity, same-key replay, queued recovery, wait timeout | Уже покрыто: [jobs.rs:875](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:875), [jobs.rs:1107](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:1107), [jobs.rs:1158](/Users/mshkurat/repos/scalens/apps/session-command-center-preview/src/opus/jobs.rs:1158). Timeout не отменяет job; queued имеет explicit job-run | Конкретный новый crash gap |
| Full EventSink/effect outbox/event-sourcing | Не подходит текущему масштабу; сохраняем existing intent/evidence. T3 replay-safe effects включают provider continuation, что нельзя переносить в no-silent-repeat контракт | Незавершённая локальная операция, требующая bounded recovery без модели |
| Automatic wake, completion mailbox, read acknowledgment | Отложить до отдельного H1 consumer. V2 [Mailbox:3](https://github.com/pingdotgg/t3code/blob/66a91077f9abf6e171aad0ceab2519d7272f3ff3/apps/server/src/orchestration-v2/NotificationMailbox.ts#L3-L23) допускает at-least-once; read acknowledgment не есть quality acceptance | Разрешённый сценарий app-owned notifications; явный контракт оплачиваемого continuation |
| Queue/steer/context expansion | Текущий frozen packet и needs_context уже предотвращают guessed execution; silent steering меняет prepared intent | Отдельный H1 brief с versioned binding, scope и cumulative context budget |
| Restore primary/provider conversation | Не включать. T3 rollback может сначала изменить conversation, затем не восстановить файлы; это новые внешние эффекты | Отдельная нужда в restore и durable recovery contract |
| Live stream cursor и global process/resource telemetry | Недостаточно данных: нет текущего live consumer, оправдывающего сервис. [T3 ResourceTelemetry:145](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/resourceTelemetry/ResourceTelemetry.test.ts#L145-L183) сам ограничивает сбор потребителем | Воспроизведённая потеря live updates либо bottleneck |
| Измерение capture sync/parser/drain | Условный локальный эксперимент текущего runner, без collector. Монотонные агрегаты O(1), existing outcome, без raw content и новых per-event writes; перекрывающиеся durations не суммировать в provider time | Управляемая slow-capture fixture или живой incident; overhead/польза измерены |
| CLI version blacklist/installer T3 | Диапазоны upstream не подходят: [main OpenCode ≥2 broken](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/provider/model-manifest.json#L54-L61) относится к их adapter; V2 имеет отдельный OpenCode2Adapter | Доказанная **наша** регрессия adapter×operation×binary; сначала проверить существующий scoped disable |

Если отрицательное доказательство совместимости действительно не выражается текущей policy, можно отдельно рассмотреть Root-approved exclusion по exact binary hash, adapter contract digest и operation с criterion/evidence. Пустой default, refusal до send, приоритет над help cache, без remote manifest, semver pins, installer/fallback. Сейчас incident не предъявлен, поэтому runtime поле не предлагается к немедленному внедрению.

## 6. Порядок выполнения и владельцы

Этот раздел — готовое распределение для **будущей разрешённой реализации**. В данном проходе исполнены только анализ и план; прежний запрет менять код/инструкции/config остаётся.

| Очередь | Конкретный результат исполнителя | Владение изменениями / зависимость | Root принимает по |
| --- | --- | --- | --- |
| Первая | P1: исключить второго писателя сессии и определить unknown crash outcome | Автор A: execution/storage и отдельные concurrency tests | Межпроцессная fixture, independent sessions, child-loss refusal |
| Первая | P2a: сравнение сохранённого Judgment | Автор B: cycle finish, learning read API, соответствующие cycle tests | Baseline reproduction, crash replay, conflicts и неизменность state |
| Первая, при третьем доступном авторе | P2b: неизменяемый terminal result | Автор C: claude guard и его process/guard tests | Conflicting results через настоящий process path, прежние guards |
| Вторая | P3a, затем условный P3b | Автор B после принятия P2a; cycle/CLI/evidence и status tests | Точные labels, unchanged retry, read-only report и measured consumer value |
| Вторая | P4 scratch pilot, затем bounded implementation только при полезности | Автор A после принятия P1; worktree/profile/execution | Exact history после overwrite/restart, primary неизменен, full-cost comparison |
| После freeze P2b | P5: один дополнительный discriminating replay | Автор C; та же test область, без дублирования P2b fixtures | Намеренно сломанный guard обнаруживается; bounded gate cost |

Не более **пяти** одновременно работающих Workers и не более **трёх** авторов записи, в изолированных worktrees, без вложенного fan-out. Остальные роли — read-only поиск протокольных оснований и проверка источников; не создавать их, если Root быстрее закрывает вопрос. Sol 6.1 / high — по текущему выбору пользователя; Opus не включать.

Root владеет постановкой, зафиксированными интерфейсами, интеграцией и acceptance. Worker отдаёт минимальный patch, targeted tests, expected/actual и оставшуюся неопределённость; не запускает Root full gate без назначения и не меняет тесты ради зелёного отчёта. Файлы `cycle.rs`/`scalens_cycle.rs` нельзя одновременно отдавать P2a и P3; `execution.rs` последовательно P1→P4; `opus_claude.rs` P2b→P5. Root обновляет affected skill/reference/MCP descriptions/evals вместе с behavioral changes и поддерживает `continue.md` при реализации.

Для существенной реализации нужно независимое ревью по правилам проекта: авторская модель/производитель не являются её независимым reviewer. Помощь Sol фактам и тестам не закрывает это требование. Выбирать разрешённый доступный маршрут другого производителя; не включать Opus и не вводить новый provider автоматически. Отсутствующее обязательное ревью оставлять явным незавершённым gate, не заменять самоотчётом автора. Это не блокирует подготовку текущего плана.

После targeted checks и интеграции Root запускает местный `./scripts/check.sh`, затем activation check по правилам проекта и сообщает свежие counts. Тесты Scalens требуют macOS, поэтому этот gate не переносить на VPS. Закрыть пакет только при выполнении его контракта и отсутствии вызванных регрессий; повторные исправления возвращать конкретному владельцу с criterion ID и expected/actual. Измерять пользу делегирования по принятому patch и полной работе подготовки, проверки, интеграции и переделок.

## 7. Первый эксперимент и оставшиеся вопросы

**Минимальный первый пакет — P2a, без провайдера.** Fixture создаёт existing `failed`, вызывает `finish` с `accepted` и фиксирует нынешнее молчаливое adoption; отдельно воспроизводит совпадающий crash replay. Затем минимальное сравнение Judgment должно отказать конфликту, сохранив прежний успешный replay. Успех — точное решение и отсутствие лишней row, не снижение числа тестов или изменение acceptance. Следующий независимый эксперимент — P1 с двумя процессами и барьером; P2b — ещё один bounded fixture. Оплачиваемые модели для этих воспроизведений не нужны.

Вопросы не требуют участия пользователя для исследования/fixtures, но влияют на дальнейшее решение:

- Бывали ли same-session races и conflicting finish в разрешённых live logs? Это определит частоту, не заменит correctness checks.
- Есть ли легитимные multiple top-level results у выбранного CLI и разрешённые очищенные traces? Без них synthetic cases не назвать real protocol evidence.
- Каким существующим фактом supervisor можно доказать остановку потомков после смерти owner? Пока неизвестность нельзя выдавать за безопасный resume.
- Как часто Root проверяет несколько corrections или восстанавливает несколько cycles? Если редко, P3b/P4 могут не окупиться.
- Требует ли следующий H1 route второго адаптера/переноса Capsule? До этого capability/encoding refinements остаются требованиями будущего gate.

Решение о реализации остаётся отдельным этапом рассмотрения этого предложения. План не даёт полномочий на автоматическое принятие, merge/push, paid retry, изменение моделей/effort, provider fallback, wake или H1 scheduler. Ожидаемые эффекты выше не представлены как уже измеренные улучшения.
