# Orch

> Сначала убедиться, что мы строим правильный продукт. Затем отдать его
> реализацию самым экономичным агентам, которые способны пройти неизменённую
> планку качества.

**Orch** — оркестрация и приёмка работы агентов: единственный корневой
оркестратор и владелец финальной приёмки — **Sol (ChatGPT/GPT-5.6)**. Основной
текущий Worker — Luna/max через Codex CLI; второй — Flash/max через DeepSeek
Harness; Muse/xhigh через OpenCode Zen разрешён только для явно публичных
данных. Модели и harness'ы — сменяемые адаптеры, а не навсегда закреплённые
семантические роли.

Этот репозиторий содержит реализованные адаптеры **DeepSeek Harness** и
**Delegate Opus** — последний остаётся опциональным адаптером совместимости
для ограниченных planning/challenge-вызовов exact `claude-opus-5` через
Claude.ai Max. Его synchronous bridge работает, но H00 durable-job transport
ещё не доказан. Рядом лежит проектирование следующего продукта —
**Worker Orchestration**. Это связанные, но разные вещи.

Отдельного «обычного нового Delegate Opus» нет: имя относится к legacy
compatibility adapter. Основной текущий продуктовый маршрут — Orch с Sol и
versioned Worker policy; будущая Worker Orchestration platform описана ниже и не
получает authority legacy bridge автоматически.

После чтения этой страницы новый участник должен уметь отличить уже работающий
модуль от будущего продукта и выбрать правильный маршрут по документации.

## Продукт в одном абзаце

Ниже описан **целевой Worker Orchestration**, а не уже работающий runtime.
Текущая граница реализации отдельно показана в разделе «Что уже существует».

Worker Orchestration помогает человеку и сильной модели сначала согласовать,
**какой продукт нужен на самом деле**, а уже затем писать код. Система переводит
существенные решения из технических терминов в наблюдаемые последствия,
показывает контрастные жизненные сценарии и не принимает одинокое «да» за
понимание. После содержательного согласования **Sol (ChatGPT/GPT-5.6)** владеет
планом и приёмкой,
а другие сильные модели предлагают архитектуру и критикуют решения; дешёвые
агенты со свежим контекстом выполняют
небольшие однозначные задания и проверяют друг друга; Rust-контур обеспечивает
изоляцию, происхождение доказательств и компенсируемость внешних эффектов.
Маршрут выбирается
не по минимальной цене вызова, а по минимальной полной стоимости результата,
который прошёл заранее зафиксированную планку качества.

Перед широким H1 **P00 Proof Slice** уже завершён принятым повтором через
bounded `orch p00`: одна реальная задача
прошла от Product Alignment и безопасной отдельной копии source до Worker
Understanding, проверок, дешёвой независимой критики, Sol acceptance,
проверенного локального commit и Closure. P00 не выполняет push/PR/merge/deploy
и не сокращает H1. Внутри route может быть N временных coordinator/Worker
уровней, но Sol остаётся root/final authority, а каждый уровень должен окупать
полную coordination cost и получать minimum-sufficient context.
Тонкая Rust-команда `orch p00` теперь делает этот путь повторяемым на уровне
доверенного контура: планирует этапы, создаёт изолированный snapshot, ведёт
checkpoint/status, проверяет финальные evidence и после Sol acceptance создаёт
только локальный commit и Closure. Product Alignment, model dispatch, работа
Worker/Critic и Sol adjudication остаются внешними этапами текущего Orch; один
принятый повтор уже создал проверенный локальный commit и Closure без изменения
основного checkout или remote state. Точные evidence handles хранит
[текущий handoff](continue.md).

MVP является полноценным локальным приложением, а не только командой в одном
чате. Один project может содержать 50–60 Codex/OpenCode/Hermes/Pi/Claude sessions:
приложение обнаруживает и ищет их, связывает с Workstreams/Intents и Runs и
показывает, что работает, ждёт или забыто. Продолжение, fork, archive и delete
доступны только там, где точный adapter доказал эту операцию; первый план
доказывает native lifecycle для Codex и OpenCode, а для других sources не имитирует
неподдерживаемые действия. Fresh agent получает только нужные принятые
artifacts и closure summaries, а не весь архив разговоров.

## Какую проблему мы решаем до написания кода

Обычный `/plan` — очень сильный инструмент, но чаще всего он отвечает на вопрос
«как реализовать уже выбранную трактовку задачи». Если модель молча решила, что
пользователю нужен определённый CMS, способ авторизации или формат продукта,
`/plan` способен великолепно спланировать **не тот продукт**.

У LLM шире техническая компетенция и выше скорость рассуждения, чем у
большинства пользователей в каждой отдельной области. Поэтому убедительный
ответ может создать долг понимания:

- модель за две минуты вводит десять терминов и скрытых решений;
- человеку потребовалось бы двадцать минут, чтобы осознать их последствия;
- человек машинально отвечает «да, всё верно, делай»;
- агент принимает вежливое согласие за разрешение и быстро строит неверную
  систему.

Наш продукт ставит перед техническим планом отдельную границу — **Product
Alignment**. Sol обязан показать, как он понял продукт: для кого и зачем он
нужен, как поведёт себя в реальных случаях, чего в нём не будет, где возможны
ошибочные соседние трактовки и что будет считаться готовым результатом.

Если после существенного выбора пользователь отвечает только «да», «ок»,
смайликом или похвалой, разработка по этому выбору не начинается. Это не значит,
что человека экзаменуют. Достаточно содержательного сигнала: исправления,
выбора понятного сценария, приоритета между последствиями, осознанно принятой
неизвестности или реакции на увиденный макет, имитацию либо тестовую версию.

## Один сквозной процесс

```mermaid
flowchart LR
    P["Локальный project / workstreams / sessions"] --> A["Запрос пользователя"]
    A --> B["Sol показывает, какой продукт он понял"]
    B --> C{"Пользователь распознал результат и последствия?"}
    C -- "Нет или только «да»" --> B
    C -- "Да, содержательно" --> D["Принятый Product Alignment"]
    D --> E["Сильная модель создаёт Worker-aware план"]
    E --> F["Малые однозначные Work Packets"]
    F --> G["Дешёвые свежие Workers строят и взаимно критикуют"]
    G --> H["Тесты дают доказательства, Sol принимает либо возвращает работу"]
    H --> I["Доверенный Git Autopilot доставляет результат и журналирует компенсируемые эффекты"]
    H --> J["Доказательства улучшают планирование, постановку и критику"]
    J --> E
```

Все части движутся в одну сторону: увеличить полезный результат на единицу
полной стоимости, не снижая принятую планку качества и безопасности.

P00 доказывает эту цепочку только до локального commit. Полный H1 сохраняет всю
диаграмму, включая Session Manager, remote Git/PR/merge, disposable preview,
skills, learning, GEPA и measured scaling.

## Как не потерять проект между десятками сессий

Папка и название чата не являются памятью проекта. Приложение различает
`Project → Workstream/Intent → Run → Session → Job/Artifact`, показывает
parent/fork/dependency связи и отдельно хранит состояние работы и состояние
сохранности. Старая найденная session сначала честно остаётся `неразобранной`:
система может предложить линию работы, но не объявляет догадку принятым intent.
После разбора session сдаёт: что сделано, какие решения приняты, что осталось и
где artifacts. Доступный raw transcript можно найти и открыть, но он не загружается
автоматически в новый context и не переписывается задним числом.

Archive — обычное завершение, которое убирает шум и сохраняет registry,
принятые решения и незакрытые обязательства. Для текущего Preview принята
immutable локальная raw-transcript snapshot с digest, видимым размером, export
и cleanup; provider transcript никогда не редактируется. Delete — отдельное
трудное действие: приложение показывает только
записанные children, jobs, worktrees, effects, решения и обязательства, а
неразобранную переписку помечает как неизвестный риск. Пока этот риск не снят,
provider delete блокируется. Ни одна native recursive delete не проходит
напрямую мимо Rust-проверки и повторной проверки поведения adapter.

## «Семь раз отмерь» без семи ритуальных кругов

«Семь раз» здесь означает качество доказательства, а не фиксированное число
подтверждений. Sol выбирает самый дешёвый достаточный способ убрать опасное
непонимание:

1. объяснить результат и последствия обычным языком;
2. показать «наш» и похожий, но неверный сценарий;
3. собрать обратимый макет, fake, прототип или preview;
4. получить реакцию после наблюдения за поведением;
5. отдельно остановиться перед труднообратимым внешним действием.

Маленькая обратимая задача проходит этот путь быстро. Незнакомый термин
блокирует только тот выбор, на который он действительно влияет. Длина интервью,
число карточек и количество подтверждений не являются показателями качества.

## Что происходит после согласования продукта

- **Sol (ChatGPT/GPT-5.6)** остаётся единственным root orchestrator и владельцем
  плана, приёмки, интеграции и изменения живой политики.
- Дополнительные сильные модели, включая **Opus**, подключаются там, где
  гетерогенный взгляд окупает стоимость: архитектура, challenge плана,
  независимая проверка или редкий сложный разбор. Bounded exact
  `claude-opus-5` planning/challenge через Claude.ai Max сейчас работает;
  Delegate Opus остаётся опциональным legacy adapter, а H00 durable
  disconnect/reconnect transport всё ещё не доказан.
- Недорогие модели разных производителей получают роли Builder, Critic,
  исследователя фактов или ремонтника по фактической эффективности, а не
  навсегда. Сегодня Luna/max — основной Worker, Flash/max — второй, а
  Muse/xhigh — дешёвый третий маршрут только для публичных данных. Завтра
  доказательства могут изменить этот порядок. Модели и harness'ы — адаптеры,
  а не навсегда закреплённые семантические роли.
- Каждый Worker получает один разрешённый Brief, свежий ограниченный контекст,
  изолированное рабочее место и проверку, которую можно выполнить без автора
  задания. Воркер не угадывает приоритет между противоречивыми указаниями.
- Подчинённый actor может временно координировать children только внутри frozen
  parent scope, routes, authority и cumulative budget. Родитель передаёт
  Context Capsule, relevant failures и exact evidence handles; важный raw log
  остаётся recoverable, но не загружается целиком на каждый уровень.
- Работа одного дешёвого провайдера проходит реальную критику другого. Sol
  проверяет и код, и критику, а затем решает, чему действительно стоит учиться.
- Повторяющиеся доказанные ошибки превращаются не в вечные запреты, а в
  проверяемые гипотезы о лучшей постановке, контексте, маршруте или критике.
  GEPA может искать кандидатов офлайн, но не продвигает собственную политику.
- Rust отвечает за то, что не должно зависеть от убедительности модели:
  идентичность модели и подписки, права, изоляцию, журнал, бюджеты, артефакты,
  проверки и компенсируемые внешние эффекты.

## Экономическая цель

Мы не оптимизируем цену одного вызова и не считаем самый сильный ответ всегда
лучшим. Сначала фиксируется **Quality Contract**: какой пользовательский
результат, тесты, критика, безопасность и приёмка обязательны. Только варианты с
одинаковой планкой качества можно сравнивать по полной стоимости:

- работа планеров, Workers, критиков и Sol;
- ожидание, повторы и переделка;
- вычисления, sandbox и интеграция;
- дефекты после приёмки, откат и поддержка механизма.

Опциональная возможность остаётся в продукте, только если её добавочная польза
выше полной добавочной стоимости. Поэтому RTK, Graphify, дополнительные
планеры, GEPA, конкретный harness и будущие Rust-порты являются кандидатами с
экспериментами и условиями удаления, а не обязательными талисманами.

## Историческая линия: NASA и Program Design Language

Историю важно формулировать точно: мы нашли не доказательство, что NASA
изобрела «program design», а сильные первичные свидетельства применения в NASA
**Program Design Language (PDL)** — подробного описания программы до кодирования.

- В 1979 году NASA Johnson Space Center опубликовал для Shuttle Flight Design
  System отдельный 449-страничный том *Executive Logic Flow — Program Design
  Language*. Ранние тома системы были ориентированы на пользователя, поздние —
  на разработчика, а PDL фиксировал детальную логику.
- В 1989 году инженеры NASA Lewis описали цепочку: функциональные требования и
  прототипы → подробный дизайн со структурными схемами, прологами модулей и PDL
  → код → тестирование по исходным требованиям с трассировкой через все этапы.
- В доступной через NASA Technical Reports Server работе GE 1988 года критерий
  зрелости PDL сформулирован особенно близко к нашей задаче: описание должно
  быть достаточно подробным, чтобы модуль смог закодировать человек, знакомый
  с технологией, но не с самим дизайном.

Наш продукт переносит этот принцип на сменяемых AI-воркеров и добавляет то,
чего PDL сама по себе не решала: проверку продуктового понимания до дизайна,
адаптивную маршрутизацию, независимую критику, исполняемые контракты и обучение
только по проверенному downstream-результату.

Первичные источники: [NASA JSC FDS-1, Volume IX
(1979)](https://ntrs.nasa.gov/citations/19800005923), [NASA Lewis flight
software process (1989)](https://ntrs.nasa.gov/citations/19900004672), [A
Modernized PDL Approach for Ada Software Development
(1988)](https://ntrs.nasa.gov/citations/19910001303).

## Что уже работает, а что пока спроектировано

| Часть | Статус сегодня | Граница |
| --- | --- | --- |
| Orch | Sol (ChatGPT/GPT-5.6) — единственный root orchestrator и владелец финальной приёмки. Manifest назначает Luna/max основным Worker, Flash/max вторым и Muse/xhigh публичным третьим маршрутом. Работают cache-friendly Brief compiler, adaptive UnderstandingReceipt, per-actor AttemptReceipt и namespace-bound `record/select/prepare/settle/evaluate` loop | Это обязательный current skill-протокол, а не Rust scheduler hook. Смена Worker остаётся новым Sol-решением, а не скрытым provider fallback. Запись опыта сама не активирует урок и не меняет routing/policy/prompt; H00 durable transport не доказан |
| Delegate Opus | Реализованный TypeScript/MCP legacy compatibility adapter; bounded exact `claude-opus-5` planning/challenge через Claude.ai Max работает | H00 durable disconnect/reconnect transport не доказан; bridge не является Worker route и не получает auto-merge/push/PR/deploy authority |
| Worker route adapters | Живыми canary подтверждены Codex CLI `0.148.0` → `gpt-5.6-luna`/max, DSH RC7 → `deepseek-v4-flash`/max и OpenCode CLI `1.18.23` → Zen `muse-spark-1.2-contributor-free`/xhigh. Все три сохранили exact identity; Flash и Muse доказали последовательные `ponytail`/`orch-worker`. Ox Alpha сохранён только как историческое evidence и отключён для новых задач | Luna остаётся read-only. Flash — плоский Worker без nested delegation. Muse принимает только явно публичные данные: каталог сейчас показывает нулевую цену, но prompts и completions могут обучать будущие модели Meta, а бесплатность не считается вечной. Live calls не повторяются обычным repository gate |
| Worker Orchestration | Accepted v4 Product Alignment/IA-0001–0003; Session Command Center Preview; один accepted real P00 repeat с проверенным локальным commit и Closure; повторяемая Rust-команда `orch p00`; Understanding/skill preflight, durable OpenCode success, typed incomplete-output и zero-delivery receipts, trusted local Git-stage provenance и guarded offline Critic corpus | Разрешены только bounded P00 proof components. `orch p00` связывает `plan → prepare → status → finalize`, но не выполняет Product Alignment, model dispatch, Worker/Critic work или Sol adjudication. Node snapshot/source epoch и Python checkpoint/Git stage остаются digest-bound `bootstrap_external` adapters. H00/H1, полный Git Autopilot, deploy и GEPA promotion не реализованы; P00 не удовлетворяет H00/S00–S10 |

### Что даёт текущий bounded learning loop

Простыми словами, Orch больше не выбрасывает неудачную делегацию из истории.
Пустой ответ, неверный JSON, потерянный обязательный skill и validator rejection
становятся отклонённой попыткой с receipt, а не «несостоявшимся агентом».
Перед похожим заданием selector находит все разрешённые Sol Candidate Lessons
из точной области задачи. Если их не больше трёх, он включает каждый. Если их
четыре или больше, `delegation_cycle.py prepare` возвращает проверяемую
`PreparationBlocked`, не создаёт Brief и не запускает Worker. Так ограничение
контекста больше не заставляет систему молча повторять известную ошибку.

При готовой подготовке `delegation_cycle.py prepare` связывает selection,
packet, exact route, байты staged `SKILL.md` и принятый UnderstandingReceipt в
один `PreparedDelegation`; `settle` принимает только совпадающий AttemptReceipt
и Sol-authored verdict и идемпотентно пишет observation. Список реально
применённых lesson ID/version берётся из проверенного `PreparedDelegation`, а
не из отчёта Worker.

Польза для пользователя — меньше повторяющихся ошибок и меньше тихих подмен:
урок из другого проекта или Harness release не попадёт в Brief, а изменение
lesson text, route, packet или receipt остановит settlement. После доказанной
zero-delivery/no-effect ошибки recovery policy может предложить только одну
следующую доказанную route-комбинацию и не увеличивает бюджет. Сейчас все его
прежние Ox routes отключены, поэтому Luna/Flash/Muse заново выбирает Sol.
Текущий `active` означает лишь **допущен к bounded Candidate Lesson
trial**; это не H1 Active Policy, не GEPA и не автоматическое изменение
routing. Authority пока честно ограничена single-user host/skill boundary.

Один успешный trial не делает lesson обязательным: улучшение могло прийти от
самого Worker или более ясного packet. Для будущего H1 предлагается путь
`candidate → trial → default → guard → retired`. Только `guard` становится
обязательным, и лишь когда это правило безопасности или корректности с
детерминированным контрпримером. Смена связанного model/harness/skill/Brief
release, expiry или новое контрдоказательство помечает lesson как stale;
обычный lesson перестаёт выбираться до проверки, а stale safety guard блокирует
затронутое действие до замены или повторного доказательства.

Лимит три — временная H0-граница для размера prompt, конфликтов и понятной
атрибуции. Сейчас превышение лимита останавливает только конкретный packet и
оставляет Sol три безопасных действия: объединить повторяемое правило в
машинную проверку, сузить область уроков или разделить задачу.

Будущее динамическое `N` относится только к дополнительным экспериментальным
улучшениям. Обязательные машинные проверки и уже проверенные обычные правила не
участвуют в этой экономии контекста. Если они не помещаются или конфликтуют,
packet останавливается.

Команда `evaluate-lessons` показывает, отделяется ли доказанная исходная ошибка
от пользы lesson на независимых последующих попытках. Она предлагает Sol
`keep`, `narrow`, `retire` или `guard_candidate`, но сама ничего не включает,
не отключает и не продлевает.

Git Autopilot сейчас ничего не ждёт от пользователя. Реализованный P00 умеет
закончить только проверенным локальным commit. Push, PR, merge и deploy относятся
к будущим S05/S06: их runtime, effect ledger, credentials и compensation ещё не
реализованы и не были разрешены, поэтому текущий контур честно останавливается
до remote-действий.

Нельзя выдавать будущую спецификацию за текущее поведение Orch или Delegate
Opus. Bounded synchronous Opus call не доказывает H00 reconnect. Ночная
автоматизация выключена. Product intent принят в v4; bounded P00 proof
authority уже была отдельно выдана и использована, но H1 implementation
по-прежнему требует отдельного явного разрешения на конкретный scope.

## Куда идти дальше

- Новой LLM: [LLM-INDEX.md](LLM-INDEX.md) — короткий маршрутизатор чтения; не
  загружайте весь архив сразу.
- Текущий статус и следующий безопасный шаг: [continue.md](continue.md).
- Канонический навык оркестрации Orch (текущая Worker policy):
  [orchestrate-deepseek-harness](plugins/deepseek-harness-orchestrator/skills/orchestrate-deepseek-harness/SKILL.md).
- Механизм обучения по делегированию:
  [delegation_ledger.py](plugins/deepseek-harness-orchestrator/scripts/delegation_ledger.py)
  атомарно записывает все рассмотренные Sol попытки, включая пустые и
  отклонённые, хранит Sol-owned registry и либо выбирает все (до трёх)
  применимые Candidate Lesson trials, либо возвращает
  `lesson_capacity_conflict` без Brief;
  [delegation_cycle.py](plugins/deepseek-harness-orchestrator/scripts/delegation_cycle.py)
  digest-ами связывает selector receipt, packet, staged skills, Understanding,
  exact route и settlement. Только `delegation_ledger.py` предоставляет
  Sol-only lifecycle CLI `activate/select/deactivate` и read-only
  `evaluate-lessons`; cycle wrapper имеет лишь `prepare/settle` и сам не
  активирует уроки;
  [delegation_confidence.py](plugins/deepseek-harness-orchestrator/scripts/delegation_confidence.py)
  валидирует и сравнивает локальный JSONL-журнал. Journal/registry являются
  project/policy-scoped runtime state и не хранятся в репозитории. Старые
  unnamespaced events остаются отдельным historical cohort до явной
  provenance-preserving migration.
- Механизм typed route recovery:
  [route_fallback.py](plugins/deepseek-harness-orchestrator/scripts/route_fallback.py)
  допускает только следующий доказанный single-axis route после уже записанной
  zero-effect ошибки. Все его прежние Ox routes отключены для новых задач, так
  что сейчас смену Luna/Flash/Muse заново решает Sol; это не автоматический
  provider failover.
- Обслуживание legacy-адаптера Delegate Opus: [AGENTS.md](AGENTS.md), затем
  [development guide](docs/DEVELOPMENT.md) и [runtime skill
  contract](src/delegate-to-opus/SKILL.md).
- Продуктовый смысл Worker Orchestration: [Product
  Alignment](docs/product/worker-orchestration-product-alignment.md), затем
  [accepted Intent Amendment 0002](docs/product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md),
  [accepted Intent Amendment 0003](docs/product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)
  и [PRD](docs/product/worker-orchestration-product-spec.md).
- Архитектура и план реализации: [agent-native
  foundation](docs/architecture/agent-native-engineering-foundation.md),
  [technical specification](docs/architecture/worker-orchestration-technical-spec.md)
  и [executable plan](docs/architecture/worker-orchestration-executable-plan.md).
- Мотивация и последствия принятых решений: [ADR index](docs/adr/README.md).
- Исследования и сравнения с open source загружаются только для конкретного
  решения, а не как обязательный контекст.
- Для local application/session manager и внешних Rust-пилотов:
  [source-backed comparison](docs/research/session-management-and-pilot-selection-2026-08-09.md).
