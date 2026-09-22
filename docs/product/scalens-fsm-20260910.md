# FSM текущего Scalens — 10 сентября 2026

## Принятый результат и границы

Пользователь поручил аудит, планирование и внедрение FSM через Scalens с числом
Opus high/xhigh до четырёх, затем уточнил: «Хорошо Внедри FSM везде где есть
польза от FSM». Это внешнее разрешение на текущие жизненные циклы runtime.
Root владеет планом, проверками и интеграцией. Документ не принимает себя.

Нужный результат: незаконный или недоказанный переход отклоняется; повторное
чтение сохраняет результат; неизвестный исход не запускает работу повторно;
архивирование и очистка сохраняют нужные данные. Выполнение, приёмка и
сохранение остаются разными фактами. Наблюдаемые состояния внешних сессий не
становятся командами их запуска или остановки.

Полное покрытие означает проверку всех путей изменения состояния в выбранном
жизненном цикле, а не перевод продуктовых суждений в автоматы и не процент
готовности. Существующие достаточные FSM сохраняются. Новые H1 scheduler,
provider cancellation/delete, remote effects и автоматическая приёмка не входят
в эту работу.

## Контракт scalens.durable-job-state.v1

Владелец: `opus/jobs.rs`; потребители: MCP start/get, detached job-run,
failure review/backlog и read-only storage accounting. Identity — UUID job_id
из имени записи и запроса; единицы времени сохраняют текущий формат. Schema 1
и строки queued/running/completed/failed/interrupted сохраняются.

| Событие | Исходное состояние | Результат |
| --- | --- | --- |
| Создание нового запроса | Записи нет | queued, устойчивая identity до запуска |
| Захват задания worker | queued | running под существующей worker lease |
| Ошибка запуска worker | queued | failed с сохранённой ошибкой |
| Возврат результата | running | completed с сохранённым объектом результата |
| Ошибка или panic worker | running | failed с сохранённой ошибкой |
| Отсутствие владельца подтверждено захватом worker lease | running | interrupted, без повторного вызова провайдера |
| Чтение/повтор идентичного request_key | Любое корректное состояние | Тот же job; terminal result не меняется |

Completed — доставка результата мостом, не приёмка Root. Terminal может быть
одним из необходимых входов отдельной проверки права собрать Cargo-кэш; сам
по себе он не даёт права удалять данные. Затихший heartbeat не является
доказательством остановки процесса. Queued без доказательства отсутствия
работы не переводится в безопасно повторяемую попытку по таймеру.

Обязательное поведение чтения: malformed JSON shape, неизвестная schema или
строка состояния, несовпадающий job_id и completed без объекта result дают
ошибку с указанием записи и сохраняют её bytes. Исторические корректные
schema-1 records и дополнительные metadata сохраняются; отсутствие позднее
добавленных необязательных полей не делает их недопустимыми. Key-index имеет
другую схему и не проверяется как job record.

Переходы проходят через один локальный типизированный механизм, под прежними
блокировками и atomic persistence. Недопустимое событие не меняет запись;
повтор terminal execution не вызывает провайдера. Никакого универсального
FSM engine, новых зависимостей, скрытого retry или новых cancel API.

Различающие случаи Root: неизвестное publishing_from_the_future; completed
без result; другой UUID внутри запрошенной записи; JSON array вместо объекта.
Все должны быть отклонены без panic и переписывания evidence. Контроль:
два чтения корректного completed сохраняют один result и скрывают arguments.
Root воспроизвёл четыре отрицательных случая до реализации; контроль прошёл.

## Дополнение пользователя и контракт scalens.session-preservation.v1

Пользователь дополнительно разрешил до пяти Opus параллельно, включил действия
проверенного Fable-аудита и поручил уменьшить повторение ошибок Worker.
Независимые реализации выполняются параллельно; интеграция и review зависят от
их результатов. Общий лимит прав не расширяется автоматически самим runtime.

Сохранением владеет Registry; SnapshotStore хранит общие content-addressed
bytes; реальный потребитель — Preview archive/export/cleanup. Состояния:
активная сессия без локального snapshot, активная со snapshot, архивная со
snapshot. Archive с корректным binding атомарно сохраняет metadata и archived;
повтор unarchive идемпотентен и сохраняет binding. Cleanup архивной сессии
отказывается; malformed digest/negative size не превращаются в корректную
запись или ноль. Допустимый SHA-256 нормализуется к lowercase.

Внешний execution остаётся наблюдением и может вновь стать running. Импорт
не снимает archive и не теряет существующий snapshot. Неизвестное/испорченное
состояние сохранения блокирует разрушительный переход, не переписывает evidence.

Preview cleanup проходит через один публичный Registry-owned coordinator,
который проверяет actual session и доступность provider source. Он не может
удалить bytes, пока на digest ссылается другая сессия (включая архивную или
raw snapshot handle). Проверка shared references и archive capture+binding
сериализуются на настоящем SQLite owner, включая разные Registry connections.
Допустимый безопасный исход частичного отказа — оставшиеся orphan bytes с
точной диагностикой. Недопустимый — сохранённый binding с удалёнными bytes.
Cleanup не редактирует provider source. Не вводить скрытый сбор orphan-файлов.
Существующие низкоуровневые API остаются совместимы, но actual UI обязан
использовать безопасные высокоуровневые archive/cleanup операции.

Root distinguishing case: A и B захватывают одинаковые bytes, оба архивированы;
unarchive A, cleanup A, затем reopen Registry и export B обязаны сохранить B и
исходник. Direct remove binding у архивной сессии и invalid digest отказываются.
Consumer oracle требует actual coordinator, а не только внутренний reducer.

## Контракт scalens.prepared-write-authority.v1

Owner — prepared binding + Claude request/settings; consumer — actual tool and
Bash sandbox configuration. Understanding и execution с пустым writable_paths
явно возвращают результат только в ответе. У них нет Write/Edit и нет права
писать в source worktree через Bash; собственный provider scratch остаётся
доступным. Непустая execution/correction поверхность ограничивает запись
названными путями, сохраняя protected skills и primary-source deny. Отсутствие
prepared binding сохраняет действующую legacy isolated-worktree семантику.
Нельзя интерпретировать пустой список как legacy unlimited. Ошибка разрешения
не даёт права менять tool, путь или вызывать дочернего агента для обхода.

Root checking cases: empty execution и understanding с непустой будущей
execution surface не пишут отчёт; bounded execution пишет только разрешённое;
legacy behaviour совместимо. Post-output fingerprint/check остаётся защитой.
Гарантия ограничения shell requires native sandbox probe, один settings JSON
её не доказывает. Learning фиксирует этот отказ как evidence и candidate;
один случай не активирует lesson и не меняет policy автоматически.

## Контракт scalens.cell-lifecycle.v1

Cell controller владеет schema-2 состояниями running, terminal и
report_only_unmanaged_dispatch. Последнее — известное сохранённое evidence об
инвалидации права очистки, а не malformed record. Ни collector, ни следующий
managed start не получают права продолжить такую ячейку. Повтор unmanaged
обновляет evidence текущей activity, сохраняя предыдущие usage и identity.
Реальные consumers — plan/enforce и record_started. Они называют причину
инвалидации и сохраняют bytes, а не ошибочно называют lifecycle running.
Никакого нового recovery-перехода: identity/incarnation/leases/schema и
неизвестные записи остаются защищёнными как прежде. Root проверяет повтор,
последующий start и реальную collection attempt в credential-free cell.

1. Независимый аудит всех названных владельцев состояний и Root-проверки.
2. Типизированные события durable jobs и валидация записей на реальных входах;
   публичные регрессии Worker, независимые проверки Root вне worktree.
3. По подтверждённым наблюдениям — FSM сохранения registry/snapshot с отдельной
   проверкой следующего потребителя; достаточные P00/cache FSM сохранить.
4. Независимое review, ограниченная коррекция при необходимости, полный gate,
   release/activation и обновление handoff. Ни один Worker не принимает себя.

## Контракт scalens.worktree-finalization.v1

Текущий явный finalize принадлежит Root. До физического удаления мост устойчиво
фиксирует точное проверенное намерение: owner/session, source/worktree identity,
baseline и reviewed diff. Ошибка записи этого намерения не удаляет ни байта.
Состояния: retained → finalizing → finalized; finalizing не разрешает продолжать
Worker в этой сессии. Никакого удаления по одному факту отсутствия каталога.
Повтор явного finalize с тем же намерением проверяет фактический Git/worktree
исход: существующий изменившийся worktree отказывается; отсутствие worktree и
его регистрации после сохранённого намерения позволяет дописать completion без
повторного удаления. Другой reviewed digest требует нового review, не подменяет
сохранённое намерение. Unknown identity или частичный/непроверенный исход
остаётся блокирующим и сохраняет evidence. Исторические finalized читаются.
Операция сериализуется с живым исполнением существующим controller lease.
Root проверяет отказ журнала до эффекта, сбой completion после эффекта,
повтор после reopen, отказ без intent и изменённый diff; только временные
credential-free fixtures. Реальные retained worktrees не удаляются этой волной.

## Где FSM добавлена и где сохранён текущий механизм

| Область | Решение и причина |
| --- | --- |
| Durable jobs | Типизированные события и валидация сохранённого состояния на входах; terminal не запускается повторно |
| Registry / Snapshot / Preview | Типизированное сохранение и единый coordinator для archive/cleanup; повторное открытие и экспорт проверены |
| Prepared Worker authority | Существующие фазы дополнены фактическими ограничениями инструментов до действия |
| Cell lifecycle | Известная unmanaged-инвалидация типизирована, повтор сохраняет актуальное evidence |
| Явный worktree finalize | Durable intent перед эффектом, отказ resume при finalizing, явное доказанное reconciliation |
| P00 checkpoints и failure-review lifecycle | Достаточные текущие проверки сохранены; новый универсальный автомат не добавлен |
| Наблюдаемое выполнение внешних сессий | Остаётся observation; локальный import не получает команд управления провайдером |
| Lessons и будущий H1 | Текущие active/inactive и Root-owned promotion сохранены; будущие автоматы не объявлены реализованными |

Свидетельства и точный статус полного gate находятся в
[отчёте приёмки](../audits/scalens-fsm-acceptance-20260910.md). Native guard
квалифицирован на текущем Claude Code 2.1.266; после смены harness нужна новая
проверка. Это не обещание нулевых ошибок и не измерение процента покрытия продукта.

