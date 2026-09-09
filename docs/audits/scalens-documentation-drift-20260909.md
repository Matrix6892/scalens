# Инвентаризация расхождений в документации — 9 сентября 2026

Пакет `scalens-release-docs-20260909`. Документ фиксирует, что было исправлено в
активной документации, что осознанно остаётся историей или планом и какие правки
может сделать только Root, потому что затронутые файлы для Worker доступны
только для чтения.

Это инвентаризация, а не приёмка. Полный Cargo-набор и хостовые проверки в этом
пакете не запускались; приватные gate-логи не читались — их результаты
приводятся как факты Root.

**Дополнение Root после проверки пакета.** Таблицы ниже сохраняют исходный
инвентаризационный срез Worker. Root исправил оба пункта раздела C: E3 получил
ссылку на IA-0004, а четыре исторические ссылки заменены точными Git-источниками
с отдельными ссылками на текущий Rust. К PRD, Alignment, технической спецификации,
build plan, IA-0004 и ADR добавлены пояснения действующего среза без переписывания
принятых решений. Отдельно исправлены описания MCP `session_id` и `effort`.

При приёмке Root также исправил ошибки нового черновика: выдуманный лимит
«свыше трёх lessons», безусловную независимую критику, отсутствующую shell-обёртку
активации и смешение разрешённого локального Git с будущей автоматизацией.
Уточнены независимые бюджеты state/store и предел source fingerprint для
understanding. Архив handoff восстановлен побайтно, включая исходный заголовок.
Одноразовая Python-проверка Worker нарушила явное ограничение Rust-only;
она не принята как проверка Root. Проверка локальных ссылок повторена Root
отдельным Rust-инструментом. Нарушение сохранено в feedback; запрет в Brief сам
по себе пока не является техническим запретом запуска интерпретатора.

## Метод

1. `rg` по всем 117 файлам `*.md` репозитория с маркерами расхождений: `389`,
   `LIVE:`, `IN PROGRESS`, `pending`, `ROI`, `automatic max`, `peer review`,
   `ox-alpha`, `deepseek-v4-`, production-заявления о Flash и H1.
2. Проверка каждой команды и схемы по фактическому потребителю в Rust, а не по
   тексту соседнего документа: `src/cli.rs`, `src/routing.rs`, `src/profiles.rs`,
   `src/worker/deepseek.rs`, `src/storage.rs`, `src/storage/cells.rs`,
   `plugins/scalens/assets/capability-profiles.json`.
3. Проверка всех относительных ссылок и якорей скриптом обхода Markdown:
   после правок сломанных ссылок в изменяемой поверхности нет, остались только
   четыре исторические ссылки в `docs/research` (раздел C).

## A. Исправлено в этом пакете

| Файл и место | Что было | Что стало | Источник решения |
| --- | --- | --- | --- |
| `continue.md` целиком | Накопленный handoff на 350 строк с разделами `## LIVE:`, `Root CLI IN PROGRESS` и списком «Next: retrieve/verify/integrate storage-cells correction» | Короткое текущее состояние, таблица реальных ограничений и следующий безопасный шаг; прежний текст дословно перенесён в `docs/audits/scalens-wave-handoff-history-20260909.md` | Факты Root: storage cells и meaning practice интегрированы, живых Worker нет |
| `continue.md:76` | `/tmp/scalens-wave-final-gate2.log`, 389 тестов, gate4 «ожидается» | `/tmp/scalens-wave-final-gate4.log` — 390 тестов, Clippy, release, активация, 77 XML-определений | Факт Root о прохождении gate4 |
| `docs/product/scalens-improvement-status-20260909.md:70,76` | Завершённым checkpoint назван gate2 с 389 тестами | Финальный checkpoint — gate4 с 390 тестами; gate2 обозначен как промежуточное историческое свидетельство с причиной роста числа тестов | Тот же факт Root |
| `plugins/scalens/skills/scalens/SKILL.md:249-261` | В списке «Pending at this checkpoint» стояла уже выполненная интеграция storage admission | Интеграция вынесена из списка ожидания в утверждение; в pending остались только квалификация Harness для beta Flash и Root-овские gate/desktop refresh (`:256-261`) | `references/learning-and-recovery.md`, «Storage admission»; факты Root |
| `docs/DEVELOPMENT.md:357-369` | «every Ox manifest route now has `selectionEnabled: false`» | Ox-маршрутов нет в активном каталоге: они сохранены в `retiredRouteEvidence`, валидатор профиля отклоняет retired id, оставшийся активным маршрутом, и fallback-группу с ним; единая точка решения — `routing::retired_model_identity`, а `Route::parse_historical` сохраняет читаемость исторических DSH-идентификаторов | `src/profiles.rs:376-425`, `src/routing.rs:60-79`, `src/worker/deepseek.rs:120-146`, `capability-profiles.json:325-405` |
| `AGENTS.md:9-13` и `:38-47` | Flash 4.1/max подавался как обычный дешёвый маршрут | Явно сказано, что запись `dsh-flash-beta-native` держит `selectionEnabled: false` до квалификации Harness и дешёвая работа идёт на Luna; Ox/V4 описаны через `retiredRouteEvidence` и `retired_model_identity` | `capability-profiles.json:476-488`; `references/route-policy.md`, «Cheap route admission» |
| `AGENTS.md:106-125` и `:305-307` | Точки входа только через псевдоним `orch`, без `route`/`storage` | Канонический `scalens` с сохранённым упоминанием совместимого `orch`; добавлены `route select`, `storage`, `storage cells`; добавлена ссылка на базовую линию 390 тестов с требованием приводить свежий вывод | `src/cli.rs:233-259` |
| `AGENTS.md:153-160` | «DSH/Luna lifecycle integration status is recorded in continue.md» | Описан интегрированный lifecycle ячеек с командами и правилом блокировки по неизмеренному размеру | `src/storage/cells.rs`, `src/cli.rs:1161-1200` |
| `LLM-INDEX.md:20-23`, `:32-37`, `:50-51` | В единственной точке входа отсутствовали `storage` и `storage cells`; не было маршрута к статусу релиза | Команды добавлены; добавлены строки маршрута «статус локального релиза» и «бюджеты сборок и ячеек»; ссылка на историю handoff помечена как датированное свидетельство | `src/cli.rs:233-259`, `src/cli.rs:1114-1200` |
| `README.md:290`, `:293`, `:396-400`, `:377-382` | Дешёвый слот описан без текущего запрета production для Flash; в точках входа не было `route`, `storage`, `doctor`, `p00`; не было ссылки на статус релиза | Добавлена оговорка про Luna, дописаны реальные команды, добавлена строка таблицы про хранилище и ссылки на статус релиза и историю handoff | `src/cli.rs`, `capability-profiles.json:476-488` |
| `docs/DEVELOPMENT.md:239`, `:271-273`, `:381-406` | Не было раздела о командах хранилища, не было текущей базовой линии тестов, в таблице синхронизации не было строки про storage | Добавлены раздел «Build cache and Worker cell storage», базовая линия 390 тестов с оговоркой о свежем выводе и строка таблицы | `src/cli.rs:1114-1200`, `src/storage.rs:747-759,1114-1140` |
| `apps/session-command-center-preview/README.md:136-163` | «Durable reconnectable jobs … remain absent» противоречило реализованным локальным durable-заданиям | Разделены реализованные локальные durable-задания (`start_claude_job`/`get_claude_job`) и отсутствующий H00-жизненный цикл; добавлены команды хранилища | `docs/DEVELOPMENT.md`, раздел «Fable and long calls (2026-09-07)» |
| `plugins/scalens/skills/scalens/references/learning-and-recovery.md:301-307` | Правило неизмеренного размера не было сформулировано | Добавлено: нечитаемый размер блокирует admission сам по себе независимо от класса кэша, отсутствующий каталог — известный ноль, а блокировка не отменяет владение ячейкой | `src/storage.rs:747-759` (`blocking_unknowns`) и `src/storage.rs:1114-1140` (`decide`) |
| `docs/product/scalens-wave-20260909.md:7-13` | Принятая волна читалась как текущее руководство по маршрутам | Добавлена датированная пометка об исполнении: авторизация не изменена, но Flash по-прежнему не допущен к production; ссылки на статус релиза и `continue.md` | Факты Root; `capability-profiles.json:476-488` |
| `docs/product/scalens-worker-meaning-amendment.md:79-84` | Документ читался как незакрытый запрос на правку | Зафиксировано, что обе вставки присутствуют в каноническом Worker-скилле; статус остался датированной записью | `src/deepseek-worker-skills/orch-worker/SKILL.md`, разделы «Shared meaning inside the existing fields» и «Outcome and correctness rules» |
| Новые файлы | — | `docs/product/scalens-release-status-20260909.md` (граница локального релиза), `docs/audits/scalens-wave-handoff-history-20260909.md` (дословная история handoff), этот файл | Deliverables пакета |

## B. Остаётся историей или планом намеренно

Ниже перечислено то, что выглядит как расхождение, но является датированным
свидетельством или принятым замыслом. Старое имя модели само по себе не
является расхождением.

| Место | Почему это не текущее руководство |
| --- | --- |
| `docs/audits/scalens-wave-handoff-history-20260909.md` | Дословный архив прежнего `continue.md`. Заголовок прямо объявляет каждую инструкцию устаревшей; изменена только строка заголовка, что оговорено в шапке |
| `docs/research/` (30 файлов) | Датированные исследования и canary-наблюдения. `LLM-INDEX.md` уже относит их к «evidence, not authority» |
| `docs/adr/` (41 файл) | Принятые решения с датами; мотивация не переписывается задним числом |
| `docs/audits/project-audit-2026-09-05.md:164` | Аудит от 5 сентября упоминает `/repos/orch` alias, который уже снят. Это фиксация состояния на дату аудита; текущее состояние описано в `AGENTS.md:81` |
| `docs/audits/mode-fuse-20260727/`, `docs/audits/self-review-20260726/` | Замороженные аудиты старого runtime |
| `plugins/scalens/skills/scalens/references/known-failures-2026-09-08.md` | Явно объявлено историческим source-error свидетельством для снимка `shifter-m1-source-20260908`, а не наблюдениями принятого исполнения |
| `CONTEXT.md:3-5` и словарь ниже | Роль Root в терминах Sol сохранена сознательно: шапка ссылается на IA-0004, а совместимость полей `sol_*` требуется схемой |
| `docs/product/worker-orchestration-product-alignment.md`, IA-0001…0004, PRD | Принятый продуктовый замысел v4; в этом пакете не переписывается |
| `docs/architecture/worker-orchestration-executable-plan.md`, technical spec, foundation | Планы H1 и будущие контракты; в шапке уже стоит пометка IA-0004 |
| `docs/product/session-command-center-preview-uat-checklist.md` | Подготовленный чек-лист UAT, который прямо сообщает, что UAT ещё не выполнен |
| `docs/product/scalens-pilot-cost-20260909.md`, `scalens-boundary-probe-20260909.md` | Датированные отчёты о наблюдениях с сохранёнными `unknown` |
| Упоминания Ox Alpha и `deepseek-v4-` в активных документах | Везде сформулированы как выведенные из активного каталога с сохранённым чтением receipts |

## C. Правки, которые может сделать только Root

Файлы ниже вне writable-поверхности пакета. Приводится точное предлагаемое
контекстное дополнение, место и источник; текст не менялся.

1. **`docs/architecture/codex-desktop-e3-observation-protocol.md:1-7` (шапка,
   перед строкой «## Какой один факт проверяется»).** Документ называет
   действующим Root «GPT-5.6 Sol» (`:45`, `:47`, `:51`, `:55`, `:82`, `:136`,
   `:194`, `:239`), но, в отличие от остальных документов `docs/architecture/`,
   не содержит пометки IA-0004. Предлагаемая вставка:
   «**Root model update (2026-09-05):**
   [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
   допускает выбранного хостом Sol или Astra как единственного Root.
   Формулировки ниже, называющие Sol, следуют этой поправке; историческое
   свидетельство сохраняет своего автора.» Источник: IA-0004 и совпадающие
   шапки `docs/architecture/agent-native-engineering-foundation.md:1-6`,
   `worker-orchestration-technical-spec.md`, `worker-orchestration-executable-plan.md`.
2. **`docs/research/unlazy-understanding-gate-fit-2026-08-20.md:125,130,134,135`.**
   Четыре ссылки ведут на удалённый плагин
   `plugins/deepseek-harness-orchestrator/scripts/brief_compiler.py` и
   `.../skills/orchestrate-deepseek-harness/SKILL.md`. Это единственные
   неразрешимые относительные ссылки в репозитории. Документ датирован
   2026-08-20 и цитирует источник по состоянию на ту дату, поэтому ссылки не
   следует «чинить» подменой на текущий Rust-компилятор Brief. Предлагаемая
   вставка после строки 9 («Scope: …»): «Ссылки на
   `plugins/deepseek-harness-orchestrator/...` указывают на состояние
   репозитория 2026-08-20. Этот Python-плагин удалён; текущий эквивалент —
   Rust-компилятор Brief в `apps/session-command-center-preview/src/brief.rs`.
   Ссылки сохранены как исходное свидетельство и намеренно не переписаны.»
   Источник: отсутствие каталога `plugins/deepseek-harness-orchestrator` и
   `docs/DEVELOPMENT.md`, «Repository map».
3. **Решение о датировке.** Файлы с датой в имени (`*-20260909.md`) описывают
   состояние на 9 сентября. Если Root интегрирует пакет позднее, единственная
   правка, которую стоит сделать централизованно, — это дата среза в шапках
   `docs/product/scalens-release-status-20260909.md` и этого файла. Переименовывать
   существующие датированные документы не следует: на них ссылаются README,
   LLM-INDEX и `continue.md`.

## Проверено и намеренно не изменено

- `src/deepseek-worker-skills/orch-worker/SKILL.md` — связанный Worker-скилл,
  доступный только для чтения. Расхождений не найдено: авторитет Root описан как
  Astra/high с сохранением исторических полей `sol_*` (`:8-10`), обе принятые
  вставки поправки присутствуют. Аннотация не требуется.
- `plugins/scalens/assets/capability-profiles.json` — манифест сверялся как
  источник истины по идентичностям, не редактировался.
- `plugins/scalens/skills/scalens/references/evals.xml` — не изменялся.
- ADR, agent-native foundation, technical specification, Product Alignment,
  Intent Amendments и приёмочные тесты Root — не изменялись.
- Каталог `.git`, worktrees и любое состояние выполнения — не затрагивались.

## Границы этой инвентаризации

- Числа тестов и результаты preflight приведены как факты Root; логи
  `/tmp/scalens-wave-final-gate4.log` и `/tmp/scalens-release-preflight.log` в
  этом пакете не открывались.
- Полный `./scripts/check.sh`, хостовые проверки и активация здесь не
  запускались — их выполняет Root.
- Проверка ссылок покрывает относительные Markdown-ссылки и якоря внутри
  репозитория; внешние URL не запрашивались, сеть не использовалась.
- Готового чека для Markdown-ссылок в репозитории нет: `scripts/check.sh`
  проверяет Rust, skills и evals, а release-бинарник в изолированном worktree не
  собран, поэтому `scalens validate` и `scalens activate --check` здесь не
  запускались. Обход ссылок выполнен одноразовым скриптом во временном каталоге
  вне репозитория; в репозиторий он не добавлен. Это отступление от правила
  «новые исполняемые проверки — на Rust», и оно зафиксировано здесь как
  process deviation: постоянную проверку ссылок, если она нужна, следует делать
  Rust-инструментом по решению Root.
- Затраты, квота подписки и усилие Root по этому пакету остаются `unknown`.
