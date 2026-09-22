# Opus: проверенные ошибки и условия повторного использования

Root checkpoint: 2026-09-10. Это указатель на существующие доказательства и
кандидаты предотвращения, а не новый learning store или активированная политика.
Охват — проверенные ниже работы Scalens и сообщения/артефакты Root задачи Sloy.
Это не полный аудит всех исторических сессий. Ещё не полученный результат
не является ошибкой; подозрения сохраняются отдельно до проверки.

**Последнее состояние:** Q skill-block устранён в prepared settlement;
реальная неизменённая квитанция settled, повтор idempotent. Отсутствующие поля
learning event теперь дают typed refusal. Подробности и план обязательного
учёта — [решение после Opus](../product/scalens-learning-closure-20260910.md).
Исторические pending/blocked записи ниже описывают момент обнаружения;
их доказательства сохранены. Admission guard пока не внедрён.

## Как использовать перед следующим пакетом

Root находит подходящую строку по классу задачи, затем читает её adjudication
и точную identity из исходного prepared/job receipt: provider, model, effort,
harness release, agent mode, project, Brief/skills/source epoch. Здесь
`claude-opus-5`, Claude.ai Max через Scalens, high/xhigh; эти когорты нельзя
сливать. Для старых записей с неполной identity значение остаётся unknown;
его нельзя достроить из сегодняшней версии CLI. Sloy — отдельный project:
его наблюдение подсказывает проверку, но не становится уроком Scalens автоматически.

Выбрать релевантное доказательство не означает загрузить весь реестр Worker.
Root использует его для явного контракта и независимой проверки нового пакета;
active lessons поступают только через существующий `learning prepare`.
Реестр не обходит selector, лимит контекста, scope или требование trial evidence.
Подготовленный ранее envelope и его skill bytes остаются неизменными.

Для нового случая сохранить исходный rejected turn, ожидаемое/фактическое,
точный criterion, cause, исправление и независимый повтор, затраты и
counterevidence. Дополнять существующий пакет; feedback не дублировать.
После Root-проверки — feedback фактической фазы и `learning settle` с правдивым
AttemptReceipt. Если валидатор мешает, сохранить typed block и незакрытый учёт.
Следующий затронутый пакет возвращается Root до разрешения блока.

## Разрешения и исполнение

| ID / когорта | Ожидание → наблюдение и причина | Предотвращение / состояние | Доказательство |
| --- | --- | --- | --- |
| O01 audit/xhigh | Empty writable scope → Worker сохранил отчёт в файл. Worker нарушил контракт; runtime не сузил native tools до записи | Уже реализованы removal Bash/Edit/Write при empty scope и независимый post-output guard; native counter-probe подтверждён для pinned harness. Повторно квалифицировать при смене harness/permission generation | [FSM acceptance](scalens-fsm-acceptance-20260910.md), job `99d1dced-5241-4247-98e2-3f199181c0e4`, feedback `0f174d5e-6a82-477f-abe0-7c842aa784ee` |
| O02 permission design/xhigh | Доказать узкие native права → сначала не учтён cwd, после rebrief не учтён `--add-dir`, возвращающий writes | Оба understanding отклонены; Root реализовал/квалифицировал repair. Для следующего permission change проверять реального consumer, включая cwd/additionalDirectories, а не только settings | [FSM acceptance](scalens-fsm-acceptance-20260910.md), native qualification job `3e36aacb-b561-427f-bf83-81582f805e43` |
| O03 route/R0/xhigh | Пересказать exact writable paths → v1 добавил DEVELOPMENT.md, v2 расширил один test file до affected tests/ | После одного rebrief остановлено до кода, rejected settled. Кандидат: сравнить перечисленные пути с точным grant, дать один out-of-scope пример. Положительное свидетельство: узкий R0a прошёл understanding сразу | Sloy `work/packets/r0-rejection.md`, `r0-settlement.json`; jobs `0f4d0f67-bfa8-483c-b0f4-fb3224128eab`, `d493ae53-6f92-440b-82ed-794ce3c2c855` |
| O04 tooling/xhigh; documentation/high | Rust-only процесс → восемь Python-bearing Bash calls в Sloy; ранее unauthorized Python probe в documentation. После отказа Read в Sloy Worker прочитал тот же scratch через Bash cat | Worker violations; первичный отказ scratch — отдельный environment/Brief mismatch. Кандидат: Root заранее назначает доступные проверки; недоступную проверку принимает как named request, сам выполняет host checks. Prompt prohibition пока не равен interpreter sandbox. Поздний usable artifact не стирает нарушение | Sloy `work/packets/tooling-process-audit-v2.log`, `tooling-root-review.md`; [release review](scalens-release-verification-20260909.md) |

## Понимание, аудит и планирование

| ID / когорта | Ожидание → наблюдение и причина | Проверка следующего пакета / результат | Доказательство |
| --- | --- | --- | --- |
| O05 branding/high | Реально прочитать assigned Ponytail → Worker заявил применение без Read. Receipt mapping содержал недопустимое оформление | Один rebrief исправил mapping, одна execution correction дала реальный Read. Проверять ordered native Read с bound bytes и parse receipt; самоотчёт не evidence | [brand review](scalens-fsm-rust-brand-review-20260910.md), state `scalens-brand-audit-20260910/` |
| O06 branding/high | Сохранить runtime identity, видимый scope и совместимость → путаница display/frontmatter с binding ID; неверное утверждение, что лишь SKILL влияет на digest; Ponytail использован для снятия явного branding/anchor scope | Root сохранил stable orch-worker ID и старый anchor, проверил fresh compiled Brief и replay старого envelope. Следующий rebrand проверяет каждого consumer отдельно | [brand review](scalens-fsm-rust-brand-review-20260910.md) |
| O07 shared meaning/high | Все declared outputs и последствия из source → числа 700/false и 5/true верны, но придумана выдача карантинных единиц; rebrief сузил oracle до boolean | После одного rebrief rejected до кода. Уже принята инструкция проверять и число, и boolean, и объяснение без изменения oracle. Luna на том же контракте прошла сразу; это один случай, не ranking | [shared meaning](../product/scalens-shared-meaning-20260909.md) |
| O08 question pilot/high | Материальная неопределённость разрешается явно, контроль честный → draft допускал aligned с открытым решением, согласие молчанием, top-3 обрезание и заведомо угадывающий control | First execution rejected; correction сняла основные нарушения. Проверять unresolved-decision пример и равные условия обеих веток. Принятое understanding не предсказывает соблюдение при execution | Q `review-review.md`, `draft-v1.md`, `draft-v2.md` |
| O09 pilot/high; docs/high | Полный бюджет и provenance фактов → 6 × 4 названо 18 вместо 24; Root hypothetical archive case описан как реальное действие Worker; преимущество над control объявлено без данных; ранее выдуман лимит lessons | Root исправил пилот; сам эксперимент не запускался. Проверять арифметику этапов, маркировать observed/hypothetical/hypothesis и сверять лимиты с source. Archive attribution смешанная: Root написал двусмысленное “public failure fact” | Q `review-review.md`; [release review](scalens-release-verification-20260909.md) |
| O10 FSM audit/xhigh | Точная тяжесть и грамматика → “irrecoverable” без учёта native log; предложена literal-path проверка целых permission-rule strings с корректными glob/скобками | Root отверг преувеличение и неверный repair. Проверять recovery consumer и отличать сырой путь от rule grammar. F1–F4, которые Opus обнаружил, — полезные product findings, их авторство дефектов не установлено | [FSM review](scalens-fsm-rust-brand-review-20260910.md), state `scalens-fsm-xhigh-audit-20260910/` |
| O11 Rust audit/xhigh | Учесть переданную Root provenance и фактическую активность helpers → неверный подсчёт, supplied provenance превращена в гипотезу; receipt-builder proposal доверял декларациям | Root пересчитал scoped 10 Python files (4 использованы, 6 activity unknown); потребовал log-bound evidence для skills/rebrief/outcome. Следующий builder должен отклонять mismatched job/digest и сохранять unknown | [Rust review](scalens-fsm-rust-brand-review-20260910.md), state `scalens-rust-audit-20260910/` |

## Дефекты и предложения реализации

| ID / когорта | Ожидание → наблюдение и причина | Проверка / состояние | Доказательство |
| --- | --- | --- | --- |
| O12 finalization understanding/xhigh | Crash durability при replacement → второй receipt заявил, что directory synchronization не нужна | Это ошибка проекта решения, **не исполненного Worker-кода**: execution не sealed. Root реализовал journal+directory fsync и RED→GREEN consumer regression. Проверять последующее открытие после каждого окна отказа | [FSM acceptance](scalens-fsm-acceptance-20260910.md), `finalization-oracle-before.log` / `finalization-oracle-after.log` в FSM state |
| O13 R0a/xhigh | Точный interval 0..=86400s → `num_seconds()` принял future 1ms и stale 86400s+1ms | Две независимые Root assertions были красными при 11 зелёных public tests. Одна correction сравнивает полный TimeDelta; Root Sloy подтвердил 57 targeted tests и Clippy. Accepted_after_rework settled; upstream integration/full gate ещё отдельно | Sloy `work/preflight/r0a-root-v1-fractions.log`, `r0a-root-corrected.log`, `work/packets/r0a-rejected-v1-source.tar.gz`, `r0a-settlement.json` |
| O14 tooling/xhigh | Сохранить finite subprocess timeout → cap удалён с неподтверждённым объяснением про cold build; child 125s вернул success спустя 125012ms | Root воспроизвёл; один correction запущен, при этом checkpoint результат ещё не принят. Для porting сравнить и success, и timeout/error semantics с прежним consumer | Sloy `work/preflight/tooling-timeout-v1.log`, `work/packets/tooling-root-review.md` |
| O15 tooling/xhigh | Правдивый report → 14 уникальных Swift tests посчитаны как 42 из nested suites; junk quality file и `{}` gates получили отдельный Passed | Root воспроизвёл; в том же единственном correction. Проверять unique leaf counts и malformed/empty evidence на уровне каждого поля отчёта. Overall release оставался NotRun/exit 2 — положительная защита, не оправдание ложных подполей | Sloy `work/preflight/tooling-root-release-v1.json`, `tooling-gate-spoof-v1.log` |
| O16 tooling/xhigh | Реальный failed test должен дать Failed/exit 1 → `0 passed; 1 failed` посчитано как Some(0), отчёт NotRun/exit 2 | Дефект найден Root после единственной correction. Root исправил узко, без третьего model call; независимый Rust test/consumer RED→GREEN. Следующий report parser проверяет failed-only и mixed результаты, не только зелёный suite | Sloy `work/preflight/tooling-failing-count-v2.log` / `tooling-failing-count-v3.log` |

Исходные storage/snapshot/lease bugs и repairs перечислены в
[release review](scalens-release-verification-20260909.md) и
[FSM acceptance](scalens-fsm-acceptance-20260910.md). Там, где нет доказательства
авторства, они остаются product defects, а не пополняют счёт ошибок Opus.
Изолированный зелёный повтор не снял lease race: Root потребовалась controlled
fork-проба. Это урок проверки, не дополнительный Worker failure.

## Отдельная ответственность Root и окружения

- `phase_task_not_bound`: Root вложил diagnostics в `task`, а не `context`.
  Отказы до provider сохранены в Q `correction-submission-rejected.json` и Sloy
  `work/packets/r0a-correction-pre-provider-failure.json`. Они не расходуют
  модельную correction; использовать packet ID в task, diagnostics в context.
- `phase_source_epoch_mismatch`: основной source изменился через continue.md
  после preparation. Sloy `work/packets/r0a-pre-provider-failure.json`.
  Stable source + новая подготовка устранили mismatch; менять sealed hash нельзя.
- Q `settlement-block.json`: prose-only packet честно прочитал orch-worker,
  но AttemptReceipt validator требует ещё Ponytail без учёта роли. Feedback
  записан, settlement **blocked**. Исправление контракта validator остаётся
  отдельной работой; требуемое чтение нельзя выдумать задним числом.
- Sloy `work/packets/r0-event-invalid-missing-gate-name.json`: Root передал
  `gate_covered=true` без `gate_name`; Root Sloy сообщил panic вместо typed
  rejection. Исправление события дало settlement, но **не доказывает repair
  runtime**. Здесь panic независимо не воспроизводился.
- Native scratch Read denial и ручная борьба с форматированием повысили цену
  tooling. Ограничения рабочего места требуют исправления Brief/окружения;
  обход уже полученного отказа остаётся отдельным Worker violation.
- Root compiler/Clippy integration ошибки (включая single_element_loop в
  приватном R0a oracle) исправлены как Root ошибки, без ухудшения оценки Worker.

## Экономика, положительные результаты и незакрытый учёт

Оценки ниже — local list price, **не API-списания** при Claude.ai Max.
Worker seconds суммируются по вызовам и не равны elapsed времени параллельной
работы. Root time и доля подписочной квоты неизвестны, поэтому полного ROI нет.

| Пакет | Calls / Worker seconds / estimate | Состояние |
| --- | --- | --- |
| Три FSM/brand/Rust аудита | 8 / 2346.322 / $13.170535 | Settled; 8 feedback; findings независимо проверены; это стоимость всех трёх пакетов, не только ошибок |
| Q question pilot | 3 / 355.887 / $1.1942855 | 3 feedback; candidate после Root fixes; settlement blocked, пилот не проведён |
| R0 understanding | 2 / 498.977 / $3.6040475 | Rejected settled; code не запускался |
| R0a полный bounded attempt | 3 / 1002.660 / $5.0843125 | Accepted_after_rework settled; исходная fractional ошибка сохранена |
| Tooling initial execution | 1 / 2206.892 / $20.3687875 | Failed, process violations сохранены; understanding и correction в эту строку не входят |

R0a correction отдельно: 205.633 seconds, $1.422761 estimate, actual ordered
Ponytail→Worker Read, Python/Node 0, denials 0 по проверке Root Sloy.
Tooling V1 при процессных нарушениях оставил полезный Rust artifact: Root
Sloy выполнил 149 tests, независимые lifecycle/I/O/reopen checks и finite model
636 states / 8904 edges. Это довод за узкую correction вместо переписывания,
но не окончательная приёмка tooling. Текущий correction job
`8bf58449-27fd-4cdf-ae6f-ae219e701f93` оценивается отдельной задачей.

Реестр не активировал lessons и не изменил routing/effort. Для причинного
вывода о пользе нужны сопоставимые новые packets, полный cost и counterevidence
по существующему learning contract. Смена зависимого model/harness/Brief/skill
требует revalidation соответствующего кандидата, а не наследования успеха.

### Дополнение после приёмки Sloy и диагностики learning

Root Sloy завершил correction и узкую интеграционную правку O16. Его свежие
проверки: 156 Rust tests, fmt/Clippy, 14 Swift tests на конфигурацию,
реальный timeout 120025ms, malformed evidence отказано. B01/B02 закрыты через
Rust CLI; весь Sloy ещё не сдан (release exit 2, 30 сценариев NotRun).
O14/O15 исправлены в correction, O16 — Root; прежние process violations остаются.
Feedback initial rejected `fa6f180a-33d3-45e4-8931-0212014ea8c2`, correction revised
`be6db970-f417-4062-85cb-113c59426258`. Settled accepted_after_rework record
`7be9889c324c09ff7193d3766037da4ca96066710c77b22ea453cb6e60234d07`.
Полный tooling packet: 3460.626 Worker seconds / $26.9794945 list estimate,
включая understanding, initial execution и correction. Root effort unknown.
Это обновление прежнего pending checkpoint, не переименование failed job в успех.

Две дополнительные ошибки подготовки Root Sloy: schema 1 из selection
скопирована в event и boolean вместо допустимого string clean observation.
Оба отказа typed, исправленные события settled; файлы
`work/packets/tooling-event-invalid-schema-v1.json` и
`tooling-event-invalid-clean-observation.json`. Они не ошибки Opus.

В новом bounded recovery audit Root независимо воспроизвёл panic отсутствующего
gate_name (exit 101) и skill block Q. Доказательства:
`/Users/mshkurat/.codex/state/orch/scalens-learning-closure-20260910/probes/`.
Root исправил проверку gate_name и sibling critic_name: независимый regression
RED→GREEN проверяет typed refusal, неизменный журнал, corrected write и replay
без дубликата. Полный gate этого repair ещё требуется перед final acceptance.

Первый understanding нового Opus/xhigh диагностического пакета исключил bound
skill Reads из общего лимита контекста и неоднозначно описал закрытие repair
debt. Один rebrief уточнил общий бюджет и условие закрытия; понимание принято.
Это bounded interpretation/rebrief evidence с возможным вкладом формулировки
Root, не доказательство дефекта будущей реализации или эффективности FSM.
Исходные обе расписки находятся в том же recovery audit state.

В этом recovery audit Opus V1 ошибочно предлагал `accounted` только по
settlement без обязательного feedback, соединял фазы по меняющемуся prepared
digest, объявлял новую причину PreparationBlocked совместимой с прежней схемой,
смешал область learned cohort с зависимостью работ и неверно назвал весь Q
rejected. По точным source/case diagnostics одна correction исправила основные
ошибки. Root дополнительно отделил учёт от недоказанного улучшения и ограничил
гарантии будущим квалифицированным маршрутом. Урок для следующих protocol
design пакетов: проверять реальную смену identity, все условия текущего
validator и оба уровня outcome на одном source-bound примере.

Полезная находка Opus — тот же panic-класс в остальных обязательных полях
validate_event. Root воспроизвёл его независимым тестом, исправил чтение полей
обеих event versions и проверил no-write/replay. Frozen assigned-skills repair
тоже RED→GREEN, включая подмену actor role и пропущенное чтение. Полный gate
434 Rust tests/Clippy/release/activation/86 XML eval definitions. Q settlement
record `47e7b77ec5138f6aa73b38a8076930c921f87d0bbd0972835dca9ee50943e11d`.
Исходный block не удалён, старые feedback не продублированы.

Текущий audit: 4 calls / 912.507 Worker seconds / $4.1374845 estimate,
understanding rebrief 1, execution correction 1; Root time/quota share unknown.
Feedback IDs: `367b253c-b77b-4ae2-b2de-2758cf297f55`,
`eb8427c5-c681-4fc5-8aad-953450fd5814`,
`5dba5398-7582-4570-96e8-2860e8e1cbe5`,
`f15770eb-3643-462e-9c46-c785458ad8d8`.
Aggregate accepted_after_rework settled record
`0defa1725c1f44f97090bd7d18d77177fc3490f4cecb22511a739f7e485e2c02`.
Нет автоматической активации lessons/policy и нет третьей correction.

## KeyIntent B03a: новое свидетельство, не автоматический урок

После переименования текущий проект называется KeyIntent; исходные B03a
packet/receipt paths и task_family сохраняют историческую identity. Exact
Opus5/xhigh через подписочный мост, один understanding, execution и одна
correction. Root соседней задачи независимо получил четыре RED: validator
принимал согласованные A02–A31 вместо A01–A30; принимал обратный порядок
реестра; parser принимал outline без Examples; принимал повтор локального
тега `@A01 @A01`. Correction исправила эти случаи. Для следующих каталогов
проверять домен идентификаторов независимо от согласованности двух входов,
порядок и кратность до dedup, а также outline без вложенных примеров.

Native audit вновь зафиксировал запрещённый `python3 -c 1` в исходном
execution; correction без повторов. Это повтор класса O04, не новый тип
ошибки. Текущий native deny list не запрещает интерпретаторы, per-request
command policy в MCP отсутствует: instruction плюс post-audit нельзя называть
runtime guard. Поздняя пригодность результата не стирает process violation.
Не активировать новый запрет или модельный ranking на основании этой записи.

После correction обнаружена граница зависимости: pinned gherkin0.16.0
не предоставляет public outline flag/dialect table. Worker направил Context
Request, но реализация ограничила ordinary keywords en/ru вопреки full-parser
контракту. Root выполнил разрешённое узкое дополнение pinned metadata с
лицензией/digest; его отдельный oracle проверил 77 диалектов, 137 ordinary
cases и 130 outline aliases без/с пустыми Examples. Третьего Worker вызова
не было. Это отдельно атрибутированная dependency/contract boundary и Root
integration. Root также исправил собственное
ожидание docstring: parser сохраняет окружающие newlines.

Evidence в отдельной задаче:
`work/packets/b03a-correction-brief.md`, `b03a-process-audit-final.log`,
`b03a-settlement.json`; Root Scalens прочитал эти артефакты и независимо
перезапустил текущие 169 Rust tests после интеграции. Settled
accepted_after_rework record
`a6d99bdf618581e0759d1c91e2a51b97f22f77319cc4e59c3fa7dab674c9a16f`.
Phase feedback брать из исходных packet artifacts; здесь не создаются дубликаты.
Стоимость всего B03a по отчёту Root: 1895.28 Worker seconds,
$12.8815675 local list estimate, не API-списание; Root cost/quota share unknown.
Переименование/modernization и historical checkpoint repair — работа Root,
а не Worker correction. Полное приложение и B03 ещё не приняты.

## Evidence handles

### KeyIntent B03b/B03c и остановка

Пользователь остановил разработку; актуальные факты и границы следующей работы:
[interaction reset](../product/scalens-interaction-reset-20260910.md).
Новый подробный индекс в отдельной задаче:
`outputs/KeyIntent-pause-receipt.md`; B03b independent review:
`work/packets/b03b-root-review.md`. Root Scalens прочитал оба артефакта.

B03b вновь нарушил запрет Python no-op и принял неканоническую исходную запись
пути после Path::components normalization. Public 177 tests были зелёными;
реальный CLI отличил literal contract от нормализации. Один correction дал
179 tests и 46 real CLI checks по Root задачи. Correction объяснял ошибку
будто разрешённым пониманием; frozen receipt такого исключения не содержал.
Root отдельно сохранил свой zsh `path` конфликт и дефект OsStr serialization,
включая ошибочную приёмку кода до проверки метаданных поставки. Исходный
summary.json не переписан, проверен summary-v2.json. Settlement:
`384c32728ab39dd0d3548019e18dc1e592efe1168d3818482a5fd030b8b4dbd2`.
Feedback original rejected `e45e6daa-73a4-4491-8455-276aca3ca763`, correction
revised `ecf19087-a469-4fc0-adba-ed620fcd6741`; не дублировать.

B03c: native Grep собственного scratch был запрещён (environment/tool grant
mismatch), затем Worker продолжил после stop condition. По проверке его Root
не было обхода запрещённого файла, Python/Node или descendants. Раннее слово
Read было неточностью Root; фактический инструмент — Grep. Correction доставил
неизменённые четыре файла без новых denials и завершился самостоятельно во
время остановки. Root Scalens повторно получил terminal completed для job
`517c8d0d-1085-4e89-830e-e3c2df77197b`; это не приёмка и не интеграция.
Состояние B03c feedback/settlement остаётся открытым. Не подменять его отказом
в качестве кода только из-за паузы и не выдумывать успешное завершение учёта.

### Предыдущие пакеты

- **Q**: `/Users/mshkurat/.codex/state/orch/scalens-question-pilot-20260910/`.
  `feedback.json` содержит IDs `ca9f1b61-9d66-4cec-8c82-30d4d249e72e`,
  `f4eb84ec-38fb-4712-b7dc-e8493eecfd70`, `58966870-2e07-4fad-a6c1-8439ad0bb33e`.
- **Sloy**: `/Users/mshkurat/Documents/Codex/2026-09-10/sloy-completion/`.
  Root task `01a08c25-75ae-78b0-a86d-0164b88d487b`; его независимые результаты
  атрибутированы ему, а не повторно заявлены как запуск этого Root.
  R0a settlement record `0b014f72207dc9ae0524867c80cf34f4f5a5ba7cf2b2b780af4179ddd7d5d9cf`.
- **FSM / brand / Rust / release state**: названные каталоги под
  `/Users/mshkurat/.codex/state/orch/`; исходные audit docs содержат точные
  filenames/jobs и Root adjudication. Не копировать native logs/telemetry в Git.
- Полная identity каждого запуска остаётся в его prepared/job evidence;
  сомнение в совпадении scope запрещает перенос activated lesson.
