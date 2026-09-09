# Product Owner UAT — Session Command Center Preview

**Root model update (2026-09-05):** [IA-0004](worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

**Статус:** подготовленный checklist; UAT ещё не выполнен.
**Объект проверки:** локальный Preview после исправлений аудита 2026-09-05.
**Результат:** наблюдения Product Owner, а не автоматическая приёмка продукта.

Автоматические регрессии отдельно проверяют поиск фразы в свежем registry,
неизменность источника, сохранение Closure после повторного открытия,
archive/draft и отзывчивость фоновой загрузки/refresh. Эти проверки и
read-only измерение импорта реального архива не заполняют пункты UAT за человека.

## Что хотим узнать

Помогает ли Preview человеку среди 50–60 реальных сессий найти знакомое
решение и workstream, проверить их источник, сохранить одно осмысленное
Closure и после перезапуска снова найти сохранённое решение без навигации по
терминалу.

UAT не проверяет H00, полный S00 Session Manager, resume/fork, safe delete,
provider mutations, scheduler, Git, PR или deploy.

## Роли и границы

- **Product Owner** выполняет шаги в GUI и описывает фактическую пользу и
  затруднения своими словами.
- **Оператор** только запускает текущий Preview на заранее выбранном project,
  готовит изолированный local data directory и сохраняет несекретные evidence
  handles. Он не подсказывает, где искать нужную сессию.
- **GPT-5.6 Sol** после UAT отделяет дефект, UX-friction, отсутствующие данные и
  out-of-scope запрос. Только Sol принимает backlog findings.

Checklist, Preview и Product Owner не принимают сами себя.

## Preflight

Если любой обязательный пункт неизвестен, UAT получает статус `incomplete`, а
не искусственный pass.

- [ ] Зафиксированы commit/source epoch текущего Preview и дата UAT. Во время
  UAT код и конфигурация Preview не меняются.
- [ ] Зафиксирован точный абсолютный project root.
- [ ] Оператор использует отдельный `SCC_DATA_DIR` для этого UAT. Provider
  session stores остаются read-only; удаление или очистка UAT data directory в
  эту процедуру не входит.
- [ ] Read-only discovery показывает примерно 50–60 project-scoped сессий и
  как минимум одну Codex и одну DeepSeek Harness session. Меньший или
  однопровайдерный набор не считается провалом UI, но не доказывает заявленный
  сценарий.
- [ ] До открытия Preview Product Owner выбирает два известных якоря:
  одно решение из Codex session и один DeepSeek workstream. В evidence sheet
  записываются нейтральные метки, ожидаемый provider и ожидаемый source handle,
  но не текст transcript, prompt или credential.
- [ ] Выбрана одна безопасная сессия, для которой Product Owner может написать
  reviewed Closure. Запись изменяет только локальный registry Preview.
- [ ] Product Owner понимает stop rule: не использовать archive, cleanup,
  resume, trash или provider delete в этом UAT.

Оператор запускает Preview текущей командой проекта. После появления окна все
поисковые действия выполняет Product Owner в GUI.

## Основной путь

### 1. Оценить реальный список

- [ ] Открыть project view.
- [ ] Убедиться, что видны ожидаемые providers, состояния и lineage/attention
  данные, а partial-source warning не скрыт.
- **Ожидаем:** список пригоден для начала поиска без открытия сырых
  transcripts.
- **Записать:** фактическое количество найденных sessions, отсутствующий
  provider или warning и первое место, где непонятно, что делать.

### 2. Найти известное Codex-решение

- [ ] Искать по заранее выбранной нейтральной фразе, не меняя её после
  просмотра результатов.
- [ ] Выбрать ожидаемую Codex session.
- [ ] Нажать **Reveal source file**.
- **Ожидаем:** Finder открывает точный provider source выбранной session, а не
  похожую сессию или локальную Closure.
- **Записать:** session handle, provider, source path/handle и затраченное
  время. Не копировать transcript content.

### 3. Найти известный DeepSeek workstream

- [ ] Повторить поиск со вторым заранее выбранным якорем.
- [ ] Проверить provider, project membership и workstream/cell lineage.
- [ ] Нажать **Reveal source file**.
- **Ожидаем:** найден именно ожидаемый DeepSeek workstream и показан его точный
  источник.
- **Записать:** session handle, workstream label, source handle и friction.

### 4. Сохранить reviewed Closure

- [ ] На заранее выбранной session открыть **Write reviewed closure**.
- [ ] Заполнить как минимум goal, outcome и next safe action; добавить решения,
  unfinished work, artifacts и dependencies только когда они известны.
- [ ] Явно отметить, что Closure проверен человеком, и сохранить.
- **Ожидаем:** сохранение невозможно без обязательных полей и review; Closure
  остаётся привязан к исходной session и не меняет provider transcript.
- **Записать:** session handle, локальный Closure handle и короткую
  несекретную поисковую фразу из принятого решения.

### 5. Проверить немедленный поиск

- [ ] Искать по фразе из только что сохранённого Closure.
- **Ожидаем:** Preview находит выбранную session через reviewed Closure и явно
  позволяет отличить локальную память от provider source.
- **Записать:** найденный handle и любое сомнение в происхождении результата.

### 6. Проверить перезапуск

- [ ] Закрыть и заново запустить только Session Command Center Preview с теми
  же project root и `SCC_DATA_DIR`.
- [ ] Не использовать terminal, Finder или заранее открытую transcript вкладку
  для поиска решения после появления окна.
- [ ] Повторить поиск по Closure-фразе и открыть найденную session.
- **Ожидаем:** решение и unfinished work найдены после restart, Closure всё ещё
  связан с той же session, **Reveal source file** указывает на тот же provider
  source.
- **Записать:** post-restart session/Closure/source handles и friction.

## Evidence sheet

Для каждого шага сохраняется одна строка:

| Поле | Что записать |
| --- | --- |
| `step` | Номер шага |
| `expected` | Ожидаемое наблюдение из checklist |
| `observed` | Что Product Owner действительно увидел |
| `evidence_handle` | Несекретный session, Closure или source handle |
| `friction` | Что было непонятно, медленно или требовало подсказки |
| `verdict` | `pass`, `fail` или `incomplete` |

Скриншот и screen recording не требуются по умолчанию. Transcript text,
credentials и raw prompts в evidence sheet не попадают. Не используется
процентный или scalar usability score.

## Итоговый verdict

- **PASS:** все шесть основных шагов выполнены на реальном наборе 50–60
  sessions; оба заранее выбранных якоря найдены; оба точных sources раскрыты;
  reviewed Closure найден сразу и после restart.
- **FAIL:** выполнялся текущий control, данные были доступны, но хотя бы один
  обязательный результат оказался неверным — например, найден другой source,
  Closure потерялся после restart или GUI потребовал transcript/terminal
  navigation для основного поиска.
- **INCOMPLETE:** не доказаны project scope/объём/provider mix, отсутствует
  заранее выбранный якорь, источник недоступен, появились partial-source
  warnings или оператор отклонился от процедуры.

## Stop rules

Немедленно остановить UAT и сохранить уже полученные наблюдения, если:

- project membership неоднозначен;
- evidence потребовал копировать чувствительный transcript content;
- Preview предлагает или требует provider mutation;
- нечитаемая Closure может быть перезаписана;
- тестеру пришлось использовать archive, cleanup, resume, trash или delete;
- продолжение потребует изменения кода или нового продуктового решения.

## После UAT

Sol классифицирует каждое наблюдение как `blocking defect`, `confusing
friction`, `missing data` или `out of scope`, затем принимает одно решение:

- `keep` — текущий путь уже даёт наблюдаемую пользу;
- `narrow` — обещание или checklist шире доказанного;
- `fix` — наблюдение открывает конкретный минимальный Preview backlog item;
- `stop` — ценность или provenance не доказаны.

R02 и новый Preview UI не открываются самим заполнением checklist. Они требуют
реального UAT evidence и отдельного Sol verdict.
