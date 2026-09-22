# Текущая волна: полезный результат и ограничения

Дата: 2026-09-20. Это промежуточная поставка, не завершение всех десяти пакетов.
Роли по указанию владельца: Astra — мета-оркестратор/приёмка, Opus — постановщик
и основной исполнитель, DS Flash — маленькие проверяемые задания. GLM — пилот.

## Что получено

- **P01 принят после исправлений.** Rust `worker pilot-prepare` проверяет явные
  абсолютные roots, закрытую схему, читаемость/хеши заявленных источников и
  обязательный опыт. Возвращает исходный текст; dispatch_allowed=false.
  Реальные следующие P02/P06/P08 bundles уже прошли этот путь.
- P01 gate:488 Rust tests passed,1ignored; Clippy/release/activation и97 XML
  eval definitions прошли. Отдельно9 DS/GLM случаев проверены публичным CLI.
  XML — определения, не live модельные тесты. Формальный `learning settle`:
  accepted_after_rework; ledger handle
  `delegation-events.jsonl#sha256=2de80f6189c0249854a68886a1984980c42b5296b470932251606118ab6591a5`.
- Root исправил блокирующее открытие FIFO и macOS temp-root fixture. Сохранил
  исходный Opus diff, RED и GREEN. Дешёвые критики проверяли cases, не код;
  отсутствие у них находок не обозначает проверку реализации.
- **P02 — проект контракта, не готовый mapper.** Opus отделил raw receipt без
  review от записи опыта и от Opus feedback. Его полный synthetic fixture
  прошёл фактический experience-record. DS/max сделал401-fixture; CLI insert
  и повтор с inserted=false прошли. Синтетика проверялась в отдельной БД.
- **P08 — узкое усиление существующего теста Shifter.** Из Opus-кандидата взят
  reopen после отказа записи outbox, сохранение checkpoint/книги/проводок и
  отсутствие marker, затем успешный повтор той же команды. Целый новый файл
  отклонён как частично дублирующий offline_withdrawal.rs. Финансовый runtime,
  schema, dispatcher/ACK и live effects не менялись. Проверка kernel — ниже.
- **P06 — рецензированный проект cooldown, без production-интеграции.**
  Полезны разделение ошибки задания и endpoint429, явные альтернативы и
  проверка параметров. Отвергнуты вечный запрет одинаковых bytes, вывод
  «нет usage → бесплатно» и недоказанное расхождение preset с experimental
  override. Correction не исполнился из-за subscription preflight429.

## Сколько фактически работало

10 завершённых Opus-ходов (4high/6xhigh, точный claude-opus-5), включая canary,
RB, исправления и черновики. Это не10 принятых пакетов. Дополнительно4 durable
admissions остановились до вызова модели на HTTP429 usage endpoint.
DS:4 завершённых calls, включая critic и новый P02 fixture. GLM:3 успешных и
3 HTTP429; reported cost успешных вызовов $0.001599554. Стоимость ошибочных
вызовов и DS API charge неизвестны. List-price Opus не счёт за API; проценты
подписки не складываются. Экономия Астры пока не измерена, ручной работы много.

## Что изменено в следующей постановке

Опыт сохранён в существующей SQLite, с порядком Astra→Opus→редактирование
Astra→worker и фактическим effort там, где наблюдался. Рабочие правила .5:
19 scoped правил,17 обязательных common карточек;17/17 доставлены compiler.
Добавлены canonical host roots, cooldown admissions; source-access теперь
требует существующий behavior suite перед заявлениями о новом покрытии.

Root тоже повторил ошибку temp-root и один раз вызвал Git из cwd чата; это
ошибки контроллера, не моделей. Непроходной oversized текст карточки отказан
компилятором, сокращён в пределах260bytes; дальнейшая публикация каталога
должна проверять staged bytes до замены active copy. Превращение этого правила
в атомарный runtime publisher ещё не реализовано.

В supervised runner введён минимум180s между admissions; это эксперимент,
не известный лимит Claude. После успешного status следующий admission снова
получил429. Новые Opus не запускать бесконечно; сначала изменившаяся доступность,
затем один canary admission с тем же контролем подписки. Активных jobs не осталось.

## Следующий полезный шаг

1. P02: закончить узкий pure mapper на существующем owner БД. Зафиксировать
   identity отдельных review revisions (иначе повторное review столкнётся
   с неизменяемым ID), явный feedback verdict и фактический parser optional
   mutation_evidence. Host назначает source-qualified attempt ID до dispatch;
   exact provider generation ID необязателен. Не размножать типы/БД.
2. P05: вынести измеренный admission/backoff/retrieve из ручного управления в
   Rust-контроллер; status success не разрешает обход следующего preflight.
3. P03 и P06: готовые correction prompts сохранены; повторять только после
   снятия availability blocker. P04/P07/P09/P10 не запускались.
4. Дальнейшее расширение — после этих механизмов, с маленькими проверяемыми
   заданиями и полным релевантным source bundle. Количество процессов не KPI.

## Evidence

Raw receipts, prompts, source bundles, checks и events:
`/Users/mshkurat/Documents/Codex/2026-09-20/yfc/work/ten-pods-run/`.
P01: `p01/full-check-green.log`, `root-tests-green.log`, `case-results.json`,
`settlement-result.json`. Shifter: `artifacts/tenpods-p08/` в его Git root.
Никаких commit/push/deploy. Исходные dirty изменения сохранены.

## Более позднее поручение владельца

Два новых Opus исследовали workplace, один сделал коррекцию по реальному P08.
По просьбе владельца активная Astra остановлена; начаты отдельный Opus/xhigh
ночной orchestrator и независимый critic. Источник текущего статуса —
`continue.md` и `docs/archive/2026-09-waves/night-shift-20260920.md`; предыдущие счётчики в этом отчёте
относятся к завершённой ранней группе и не включают ночную работу.
Shifter final-handoff kernel завершился GREEN. Последний полный Scalens check
также GREEN488passed/1ignored,97XML definitions; ночные предложения не реализованы.
