# Worker Orchestration — Product Alignment

> 2026-09-10: accepted [IA-0005](worker-orchestration-intent-amendment-0005-quality-throughput-and-rust.md)
> уточняет цель: больше задач, выше качество, ниже полная стоимость через
> подходящие рабочие места и свежий контекст. Нижняя граница качества остаётся
> обязательной; её сохранение само по себе уже не достаточная цель продукта.
> Sloy выбран внешней проверкой новой волны; поддерживаемый нами workflow
> переводится в Rust. Новая квалификация DeepSeek и полный H00/H1 не заявляются.

> Уточнение текущего среза, 2026-09-09: текст ниже сохраняет принятый v4
> и его дорожную карту. Текущая реализация описана в [волне Scalens](scalens-wave-20260909.md)
> и [операторском handoff](../../continue.md): runtime уже Rust, Opus/high
> основной Worker, xhigh — для сложных и значимых задач. Peer review выбирается
> под конкретную угрозу; доказательство окупаемости не является условием обычного
> делегирования. Старые формулировки о TypeScript, составе Workers и обязательной
> критике не задают действующий маршрут. Bounded durable jobs реализованы;
> это не объявляет завершёнными широкий H00, Session Manager или H1.

**Root model update (2026-09-05):** [IA-0004](worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

**Статус:** accepted v4 через Intent Amendments 0001–0003. Session-aware v3,
Preview-границы, P00 Proof Slice и экономически адаптивная глубина делегирования
получили содержательные внешние Product Owner receipts. На момент acceptance
P00 и H1 оставались planning-only; отдельная authority 2026-08-22 покрыла
только bounded P00 proof components, не H1.
**Дата среза:** 2026-08-22
**Operational evidence:** 2026-08-23 принят один real repeat через bounded
`scalens p00`: проверенный локальный commit и Closure без primary/remote effects.
Это подтверждает P00, но не изменяет accepted intent и не разрешает H1.
**Operational authority 2026-08-23:** отдельная явная инструкция Product Owner
разрешила текущему Scalens skill всегда записывать material Sol-adjudicated
delegation attempts и перед новым Brief выбирать уже отдельно активированные
scoped Candidate Lessons. Она не разрешает auto-activation, routing/policy
promotion, cross-project learning, H1/S08 или GEPA. Это operational note, а не
Intent Amendment: accepted product meaning не изменился.
**Читатель:** product owner, Sol и любой новый planner, которому нужно сначала
понять, какой продукт строится, а уже затем проектировать его реализацию.
**Действие после чтения:** новый planner проверяет, что предлагаемая работа
следует accepted intent и не смешивает его с соседним продуктом. Material
изменение проходит Intent Amendment, а не молча редактирует этот artifact.
Текущий переход v1 → v2 записан в
[Intent Amendment 0001](worker-orchestration-intent-amendment-0001-plain-language-decisions.md).
Переход к accepted v3 записан в
[Intent Amendment 0002](worker-orchestration-intent-amendment-0002-session-aware-local-product.md),
а Proof Slice и адаптивная N-уровневая оркестрация — в accepted
[Intent Amendment 0003](worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md).

Product Owner в первую очередь читает разделы 1–6 и короткие правила Handshake
в разделе 8. Разделы 7 и 9–14 сохраняют точные полномочия, состояния и
происхождение решений для Sol/planner; они являются раскрываемым техническим
слоем, а не первой поверхностью согласия.

Этот документ не является пересказом разговора и не заменяет
[PRD](worker-orchestration-product-spec.md). Он сдаёт понимание продукта:
показывает его одним предложением, на конкретных сценариях, через соседние
неправильные продукты, конфликты целей и границы полномочий.

## 1. Золотая формулировка

> **Мы не ускоряем случайный prompt-to-code. Мы сначала доказываем, что поняли,
> какой продукт нужен человеку, а затем получаем именно этот продукт
> экономичнее: Sol владеет смыслом, планом и приёмкой, другие сильные модели
> помогают предложениями и критикой, свежие дешёвые агенты выполняют узкие
> проверяемые задания, а Rust-контур изолирует, измеряет, сводит и помогает
> улучшать весь процесс.**

Ключевое отличие — не количество агентов и не низкая цена одного model call.
Продукт превращает неясное намерение в согласованный продуктовый контракт,
контракт — в выполнимые slices, а slices — в доказанный usable result. Если
первое превращение ошибочно, скорость следующих только увеличивает потери.

Перед широким H1 продукт сначала обязан доказать P00: один реальный outcome
проходит от Product Alignment и безопасного Git/source snapshot до Worker
Understanding, проверки, дешёвой независимой критики, Sol acceptance,
локального commit и Closure. Это раннее evidence, а не сокращение H1. Количество
делегирующих уровней не фиксируется: Sol остаётся root/final authority, а
временные coordinators появляются только когда подготовленный ими context даёт
больше принятой пользы на полную стоимость.

## 2. Какую проблему мы решаем

Современная LLM может за две минуты выдать объём решения, который человеку
нужно двадцать минут осмысливать. Особенно опасно это для пользователя,
компетентного в своей области, но не в CMS, производительности, безопасности,
архитектуре или agent tooling. Правдоподобный ответ создаёт **долг понимания**:
пользователь ещё не разобрал последствия, но интерфейс уже предлагает принять
решение, а агент воспринимает лёгкое «да» как product authority.

Из этого возникают два дорогих провала:

1. агент качественно и быстро строит не тот продукт;
2. пользователь замечает расхождение только после того, как код, тесты и
   архитектура придали случайному предположению инерцию.

Поэтому Product Alignment предшествует техническому planning. Sol обязан сам
сформулировать, что он понял, показать последствия и помочь пользователю
узнать нужный продукт. Он не переносит ответственность на качество исходного
prompt и не подменяет согласование дружелюбным парафразом.

Отдельный источник ошибки — **бомбардировка терминами**. Широкая компетенция
LLM позволяет ей быстро назвать много технологий и практик, но пользователь не
обязан знать, какая из них меняет его продукт. Если важное понятие не переведено
в наблюдаемое поведение, цену или ограничение, согласие с этим понятием не
является product decision — даже если пользователь сам не попросил объяснить
проще.

## 3. Это наш продукт: проверка на конкретных случаях

### Случай A — «Сделай мне сайт»

Пользователь знает аудиторию и бизнес-задачу, но не знает, нужен ли CMS,
статический генератор, кабинет, формы, роли или интеграции. Система не выбирает
стек из привычки. Она возвращает несколько наблюдаемых сценариев:

- владелец сам меняет публикации каждую неделю;
- контент меняется только вместе с release;
- данные пользователя требуют кабинета и восстановления доступа;
- сайт только объясняет услугу и приводит к одному контакту.

Sol показывает, какой продукт получится в каждом случае и какие решения
станут дорогими для отмены. После осознанного boundary choice он фиксирует один
Product Intent Snapshot и только затем планирует.

### Случай B — ясная маленькая инженерная правка

Пользователь просит добавить один обратимый flag с точным поведением и тестом.
Система не устраивает длинное интервью. Она может сдать понимание одним
предложением, одним `OURS / NOT OURS` contrast и первым executable artifact.
Если artifact дёшево обнаруживает расхождение, он является disconfirmation
внутри handshake; закрывает handshake содержательная реакция Product Owner на
этот artifact, а не сам факт его появления.

### Случай C — большой продукт с несколькими проекциями

Идея выглядит сильной как UX, но конфликтует с безопасностью, стоимостью
приёмки или операционной моделью. Sol отдельно показывает продуктовую,
пользовательскую, операционную, техническую, экономическую и эволюционную
проекции. Он не прячет конфликт в «implementation details» и не соглашается с
двумя несовместимыми обещаниями одновременно.

### Случай D — пользователь меняет цель во время работы

Система не продолжает старый план под новым описанием. Sol создаёт versioned
Intent Amendment: что изменилось, почему, какие сценарии и Quality Contracts
затронуты, что можно сохранить, что стало waste и какие effects нужно
компенсировать. Пользователь принимает именно изменение и его последствия, а
не весь проект заново.

### Случай E — разработка ходит по кругу

Tests повторяют тот же failure, токены и код растут, а новый accepted scenario
или contract не становится зелёным. Sol усиливает fake-first recovery: оставляет
минимальный walking skeleton, заменяет неопределённые boundary modules
детерминированными fakes и возвращает real implementations по одной, начиная с
самой рискованной. Система уменьшает одновременно движущуюся поверхность, а не
компенсирует отсутствие прогресса ещё большим swarm или архитектурой.

### Случай F — дешёвый Worker ошибся

Ошибка не становится prompt-заповедью после одного случая. Другой provider
критикует работу, Sol проверяет и работу, и критику, связывает failure с
intent, plan, brief, context, contract, harness или implementation и создаёт
только обратимую гипотезу улучшения. Сопоставимые следующие runs показывают,
полезна ли она шире одного случая.

### Случай G — модель назвала десять незнакомых технологий

Sol не просит пользователя выбрать между словами `CMS`, `SSG`, `headless` и
`ISR`. Он сначала показывает разницу в жизни: кто и как часто меняет материалы,
нужна ли публикация без разработчика, где появятся аккаунты и данные, сколько
будет стоить сменить решение. Технические названия остаются во втором слое.
Если выбор всё ещё важен, пользователь выбирает понятный сценарий или сначала
смотрит обратимый пример; одиночное «да» после списка терминов работу не
запускает.

### Случай H — один проект распался на 60 сессий

Пользователь обсуждал один продукт в Codex, Hermes, Pi и OpenCode: часть
сессий завершена, часть ждёт ответа, несколько являются forks, а важное решение
осталось в старом transcript. Локальное приложение показывает не просто список
чатов, а Workstreams/Intents, родство, состояние, решения, unresolved work,
артефакты и внимание. Для proven native adapter оно предлагает продолжить,
fork или начать действительно отдельную мысль; неподдерживаемую операцию для
другого harness показывает честно. Старая session без принятого Workstream и
Closure Receipt остаётся `неразобранной`, пока пользователь не примет
предложенную связь или не закажет Sol-разбор. Новая модель получает closure
summaries и принятые artifacts, а не все 60 transcript целиком. Обычное
завершение ведёт в archive; destructive delete показывает записанные children,
jobs, worktrees, effects и полезную информацию, а неразобранную history — как
неизвестный риск, который блокирует provider delete.

## 4. Это не наш продукт

| Правдоподобный соседний продукт | Почему это не наше |
| --- | --- |
| Пользователь пишет prompt, после чего swarm сразу начинает кодить | Быстро закрепляет непроверенную трактовку и увеличивает долг понимания |
| Агент красиво пересказывает запрос и спрашивает «всё верно?» | Вежливое согласие не доказывает, что пользователь увидел важное последствие |
| Агент сначала показывает полный технический разбор и предлагает принять его целиком | Пользователь может согласиться с авторитетным текстом, не распознав решение, которое меняет продукт |
| Несколько дорогих моделей всегда голосуют за лучший план | Council становится постоянной стоимостью; Sol нужен дополнительный planner только при evidence headroom |
| Luna всегда Builder, Flash всегда Critic | Роли зависят от task family, release, harness, полной цены и observed outcome |
| Дешёвые Workers принимают результат большинством голосов | Ни Builder, ни Critic не получают semantic acceptance authority |
| Каждая ошибка автоматически дописывает skill | Получается overfit, prompt growth и cargo cult без причинной проверки |
| «AI-ready refactor» заранее раскладывает любой проект по Clean Architecture | Границы, traits и tests остаются только при измеримом context/reliability return |
| Самый дешёвый call объявляется самым эффективным | Считается цена принятого результата, включая planning, review, repair, integration и rollback |
| Полная автономия скрывает push, deploy и последствия | Autopilot видим, journaled и ограничен доказанно компенсируемыми effects |
| Безопасность всегда запрещает сомнительный шаг и никогда не учится | Safety floor неизменяем, но ненужное friction становится evidence для самого малого безопасного улучшения |
| Один project folder считается одним бесконечным чатом | Мысли, runs и sessions имеют явные связи; project memory состоит из принятых artifacts и closure receipts, а не из слитого transcript |
| «Session manager» только сортирует названия и удаляет старые JSONL | Нужны intent/workstream, attention, lineage, handoff и dependency-aware archive/delete; native provider mutation не получает product authority |

## 5. Scope и антицели

### MVP обязан дать

До инвестиций в полный список один P00 Proof Slice доказывает замкнутый путь до
проверенного локального commit. Он не является MVP и не закрывает пункты ниже.

- принятую Product Alignment до технического planning;
- полноценное single-user local application с project/workstream/session
  navigation, attention view и cross-harness discovery/search; resume/fork/
  archive/delete включаются по operation только для proven adapter, а
  unsupported/unknown остаётся видимым;
- plain-language Карточку решения, отсутствие существенного долга терминов и
  recognition-based handshake до каждого consequential product choice;
- один Plan Artifact, написанный под способности выбранных Workers;
- реальные Luna и Flash subscription routes с заменяемыми harness adapters;
- fresh bounded context, одно непротиворечивое задание и отдельную среду для
  каждого Worker;
- executable acceptance, дешёвую heterogeneous critique и Sol adjudication;
- author-independent Work Packet с acceptance oracle, finite budget, maximum
  blast radius, rollback/compensation, объявленной Worker authority, exact
  model/harness identity и evidence provenance, без known human dependency
  внутри run;
- contract-first walking skeleton для material behavior как default способ
  ранней интеграции и как усиленный recovery при непродуктивном цикле;
- single-writer integration, видимый Git Autopilot и один компенсируемый
  preview route;
- durable evidence, Intent Amendments и обратимое улучшение planning, briefing,
  criticism, context и agent-native устройства target project;
- Session Closure Receipt и selective project memory: решения и unresolved work
  переживают закрытие сессии, raw transcript остаётся доступным по запросу, но
  не раздувает новый context автоматически;
- полную стоимость результата и terminal решения по optional mechanisms.

### MVP сознательно не обещает

- production deploy, необратимые внешние эффекты или Worker credentials;
- cloud/team memory и скрытое cross-project learning;
- идеальный learned router до появления comparable evidence;
- всегда включённый model council, Graphify, GEPA или максимальный parallelism;
- автоматическую замену product judgement пользователя;
- Rust-порт каждого полезного Python/open-source framework;
- архитектурную перестройку target project как prerequisite по умолчанию;
- cloud/mobile session sync, team tenancy и semantic vector search как
  обязательную часть первого локального продукта;
- редактирование canonical raw transcripts задним числом.

Это границы намерения, а не второй исчерпывающий backlog. Канонический состав
MVP и его исключения находятся в разделах 11–12
[PRD](worker-orchestration-product-spec.md).

## 6. Проекции продукта и их конфликты

| Проекция | Что продукт обещает | Главный конфликт | Как разрешается |
| --- | --- | --- | --- |
| **Пользовательская** | Человек узнаёт нужный продукт и не управляет агентами/Git | Скорость и словарь LLM выше скорости и ширины человеческого понимания | Plain-language Карточка решения, сценарии, раскрываемый technical detail и recognition-based handshake |
| **Продуктовая** | В реализацию попадает один versioned intent | Цель может измениться на ходу | Intent Amendment с impact и новой accepted version |
| **Операционная** | Работа переживает disconnect, смену сессии и остаётся управляемой среди десятков параллельных мыслей | Fresh Sol может потерять смысл, пользователь — важный session, либо supervisor создаст двойную власть | Session Registry, closure receipts, selective project memory и exclusive Sol Epoch handoff |
| **Техническая** | Fresh Worker видит мало, но достаточно | Малый context может скрыть constraint | Context Capsule, executable contracts и typed Context Request |
| **Качественная** | Экономия не снижает agreed outcome | Дешёвый Worker и Critic имеют слепые зоны | Tests, cross-provider critique и Sol adjudication |
| **Экономическая** | Максимум принятой пользы на полную цену | Дополнительная проверка тоже может стать ceremony | Неизменный quality floor и Marginal Value Gate для optional mechanisms |
| **Эволюционная** | Ошибки улучшают следующий процесс | Один случай легко превратить в hardcode | Candidate evidence → comparable cohort → holdout/shadow → Sol promote/reject |
| **Архитектурная** | Кодовая база помогает fresh agents | Abstractions сами увеличивают surface | Contract consumer и измеримый Architecture Return либо упрощение |
| **Безопасность** | Autopilot снимает техническую нагрузку | Скрытая власть создаёт тяжёлые последствия | Workers без credentials; effects typed, visible, verified и compensable |

Ни одна проекция не является «неважной технической деталью». Если две строки
нельзя выполнить одновременно, это Product Alignment conflict; Sol показывает
его пользователю до Plan Artifact.

## 7. Кто за что отвечает

| Участник | Имеет право | Не имеет права |
| --- | --- | --- |
| **Пользователь / Product Owner** | Принять product intent, consequential boundary, material amendment, допустимый residual effect и какие product promises финально требуют real boundary (`real_required`) | Доказывать model identity, sandbox или тестовый результат |
| **Sol** | Быть единственным root orchestrator и final authority: сдать понимание понятным языком, перевести decision-bearing terms в последствия, выявить конфликт, принять plan, adjudicate работу/критику, интегрировать и promote policy | Подменить неизвестный product choice «лучшей практикой», считать jargon-heavy текст или собственную формулировку принятой, экзаменовать пользователя на термины, закрывать `real_required` promise на fake или передавать финальную authority координатору |
| **Rust control plane** | Проверять identity, digest, state, authority, capability, gate и effect receipt | Решать, какой продукт нужен человеку |
| **Local application / Session Manager** | Показывать project/workstream/session state, искать, запускать approved actions и собирать attention/closure/deletion receipts | Сливать intents, принимать работу, автоматически грузить raw history или становиться вторым оркестратором |
| **Coordinator / Worker / Critic** | В рамках одного bounded packet координировать разрешённых children, реализовать или проверить contract и вернуть evidence | Расширять parent scope/budget/authority, принимать собственную ветку, менять intent, GateBundle или active policy |
| **GEPA / optimizer** | Предлагать policy candidate в bounded laboratory | Продвигать себя, менять safety/intent или управлять live run |

## 8. Comprehension Handshake: защита от поддакивания

Handshake — не кнопка «Согласен», не закрытый вопрос «правильно ли я понял?» и
не тест пользователя на внимательность. Сначала Sol берёт ответственность за
понимание. Первой acceptance surface является короткая plain-language
**Карточка решения**: полезный результат; что произойдёт; чего не произойдёт;
один consequential choice; рекомендация и причина; consequence if wrong; и
самое дешёвое следующее evidence. Technical detail остаётся доступным вторым
слоем, но не заменяет карточку.

Карточка входит в **Intent Demonstration**, которая раскрывает:

1. **для кого и зачем** — конкретный заказчик, конечный пользователь и
   наблюдаемое полезное изменение в их мире;
2. **что будет и чего не будет** — proposed product mechanism, artifacts,
   scope/anti-goals и дорогие для отмены решения;
3. **почему это может сработать** — правдоподобная end-to-end цепочка получения,
   использования, эксплуатации и, где важно, distribution продукта;
4. **как продукт ведёт себя** — representative scenarios, states, modes,
   exceptions и границы authority;
5. **что значит done** — observable result и evidence, а не объём кода;
6. **что пока неизвестно** — competing interpretations, consequence if wrong
   и владелец следующего evidence.

После собственной заявки Sol задаёт открытый вопрос вроде **«Что я забыл или
исказил?»** и предлагает один consequential способ опровергнуть трактовку:
concrete `OURS / NOT OURS`, конфликт двух проекций или boundary с заметно
другим продуктовым результатом. Product Owner исправляет, выбирает либо
осознанно принимает неизвестность. Sol записывает exact meaning, provenance и
affected scenarios в Product Alignment Artifact; отдельный receipt связывает
содержательное действие Product Owner с digest этого artifact.

Generic «да», emoji, отсутствие возражений или продолжение разговора не
закрывают handshake. Не требуется заставлять человека пересказывать весь PRD
или буквально три раза подтверждать одно решение. Содержательным действием
может быть исправление Intent Demonstration, выбор контраста, приоритизация
конфликтующих сценариев, реакция на first observable artifact для маленького
обратимого шага либо deliberate `accepted_unknown`. В последнем случае receipt
фиксирует, какое `consequence_if_wrong` Product Owner принимает и кто владеет
следующим evidence (`resolution_owner`); generic «да», «ок» или молчаливое
продолжение разговора этого не доказывает.

Информация показывается небольшими порциями. Если для осознанного решения нужно
прочитать двадцать минут текста, Sol сначала выносит useful outcome, proposed
action/non-action, plausibility chain, boundary и consequence, а detail оставляет
раскрываемым. Цель — не замедлить пользователя, а не дать скорости модели
превратиться в незаметное product authority.

Основа — принцип Бюро «исполнитель понимает задачу»: исполнитель сам письменно
формулирует useful result, своё предложение и основания работоспособности, а
затем помогает клиенту заметить ошибку. Наше расширение для LLM сохраняет
открытую disconfirmation и consequential contrast, потому что правдоподобность
и скорость модели делают поверхностное согласие слишком дешёвым
доказательством. Полный source-by-source разбор находится в
[синтезе Product Alignment и автономного исполнения](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md).

Sol не проверяет запоминание словаря. Он проверяет recognition: может ли
Product Owner выбрать, исправить или осознанно оставить неизвестным
наблюдаемый сценарий или consequence. Для этого используется самый дешёвый
достаточный уровень: объяснение → контраст сценариев → reversible artifact/fake
→ confirmation после наблюдения → отдельная остановка перед
труднообратимым effect. Это не пять обязательных кругов и не буквальное
«семикратное» подтверждение; глубина растёт только вместе с ценой ошибки и
необратимостью.

Это первый из двух reverse brief. Второй происходит после planning: каждый
исполняющий actor через Understanding Gate своими словами возвращает
родительскому orchestrator observable effect/use, границы и coverage frozen
oracles. Product Alignment защищает смысл пользователя; Understanding Gate —
качество постановки Work Packet. Ни один не заменяет другой.

## 9. Долг понимания и условие старта

Каждая materially unresolved трактовка получает запись:

```text
UnderstandingDebt {
  question
  competing_interpretations[]
  affected_scenarios_and_promises[]
  consequence_if_wrong
  resolution_owner
  resolution_evidence
  status = open | accepted_unknown | resolved | superseded
}
```

Непереведённое decision-bearing понятие дополнительно получает запись:

```text
TerminologyDebt {
  term_or_phrase
  affected_choice_and_scenarios[]
  plain_observable_consequence
  consequence_if_misunderstood
  explanation_or_evidence_owner
  status = open | translated | not_decision_relevant | superseded
}
```

`open` debt, влияющий на product outcome, acceptance, authority, safety или
труднообратимый effect, блокирует техническое planning. `accepted_unknown` может
перейти в timeboxed research/prototype только с формой вывода и без скрытой
product ставки. Нерелевантная будущая неопределённость остаётся видимой, но не
блокирует текущий slice.

`TerminologyDebt.open` блокирует только затронутый consequential choice. Его
нельзя закрыть синонимом, glossary-ссылкой или generic assent: требуется
перевод в наблюдаемое поведение/цену/ограничение либо доказательство, что термин
не влияет на текущий выбор. Rust может проверить наличие полей и receipt, но
только Sol отвечает за то, что объяснение действительно понятно в языке
пользователя.

Product Alignment не оценивается длиной, количеством вопросов или долей
пользователей, быстро сказавших «да». Полезный outcome — меньше material
«сделали не то» после dispatch при сохранении приемлемого времени до первого
проверяемого artifact.

## 10. Изменение цели и fake-first recovery

Принятый Alignment immutable. Новое желание пользователя не редактирует его
задним числом, а создаёт Intent Amendment:

```text
IntentAmendment {
  from_alignment_digest
  motivation
  changed_ours_not_ours_and_scenarios[]
  changed_decision_card_and_terminology_debt[]
  affected_plan_slices_contracts_and_effects[]
  preserved_work[]
  invalidated_or_compensated_work[]
  cost_and_timeline_consequence
  authority_and_handshake_receipt
  next_alignment_digest
}
```

После planning задача становится Worker-делегируемой не тогда, когда Brief
длинный, а когда declared result проверяется внутри bounded Attempt без автора
постановки: acceptance oracle исполняется контроллером и не требует возвращения
к человеку, написавшему Brief. Work Packet связывает acceptance oracle,
Context Capsule, finite budget, maximum blast radius, rollback/compensation,
объявленную Worker authority, exact model/harness identity и evidence
provenance. Known human/product dependency закрывается до dispatch; неожиданная
завершает Attempt typed stop. Финальную semantic приёмку по-прежнему выполняет
Sol — author-independent oracle запрещает зависимость внутри Attempt, а не Sol
acceptance после него.

Material-разработка по умолчанию идёт через
`accepted scenarios → executable acceptance → walking skeleton with fakes →
consumer contracts → замена самого рискованного fake → тот же suite остаётся
green → all-real E2E`. Для маленькой обратимой правки достаточно executable
acceptance и одного проверяемого artifact.

Product Alignment и Quality Contract заранее называют promises, которые
финально требуют real boundary; эту `real_required` eligibility принимает
Product Owner, а Sol не может понизить её для закрытия run.

Предпочтительны behavioral fakes/simulators, а не хрупкие mocks, проверяющие
внутренний порядок вызовов. Contract описывает не только signature, но и
ошибки, idempotency, ordering, effects/compensation, observability и authority.

Fake-first режим усиливается, когда evidence показывает непродуктивный цикл:
повторяется failure signature, растут spend и change surface, происходят
rollback/rework, но ни один новый accepted scenario/contract не становится
green. Числовой universal threshold заранее не придумывается; каждый Work
Packet имеет bounded triage condition на основе baseline variance. Sol сначала
атрибутирует причину, затем сужает real surface. Fake сам по себе не является
выполненным product promise: зелёный skeleton — это progress по интеграции и
contracts, но он не заменяет обязательный real adapter/E2E в final acceptance.

## 11. Product Owner acceptance receipt версии v1

Authority для `accepted v1` исходит не из этого раздела, а из содержательных
действий Product Owner в текущей задаче Codex от 2026-08-08. До появления
runtime-журнала это manual external receipt: Product Owner отдельно ответил
`Q1 да`, принял рекомендацию по Q2 и усилил её условием «если разработка ходит
по кругу… сильней врубаем fake it until make it», поддержал Q3 и затем явно
попросил вернуть PRD и Product Alignment. Предъявленные consequential contrasts
различали немедленный planning и deliberate Alignment, продолжение растущей
real surface и fake-first recovery, а также тихое смешение целей и versioned
change. Этот раздел сохраняет provenance и meaning receipt, но сам себе
приёмку не выдаёт; будущий control plane хранит identity, date, contrast,
содержательное действие и affected scenarios во внешнем Run Journal.

Manual receipt фиксирует три проверяемые границы:

1. **Alignment до planning.** Если запрос допускает materially разные
   продукты, система не выбирает наиболее вероятный сама. Она сдаёт Intent
   Demonstration, показывает последствия и получает deliberate correction,
   choice либо deliberate accepted unknown. Для маленького обратимого шага
   handshake остаётся коротким: первый artifact может нести disconfirmation,
   но закрывает handshake содержательная реакция Product Owner на него.
2. **Contract-first walking skeleton.** Для material behavior accepted scenarios
   сначала становятся executable acceptance и минимальным end-to-end path с
   видимыми boundary fakes; при непродуктивном цикле fake-first усиливается, но
   fake не выдаётся за completed real product.
3. **Versioned change.** Material изменение цели создаёт Intent Amendment с
   impact, сохранённой/потерянной работой и новым handshake, а не смесь старых
   и новых указаний.

Receipt также фиксирует, что generic approval, emoji и молчание недостаточны;
пользователь уже отдельно уточнил опасность поддакивания и выбрал защиту от
случайного принятия. На момент v1 не осталось material fork внутри тогда
предъявленной смысловой границы. Поздний аудит поставки выявил отдельные вопросы
о поверхности MVP, его эксплуатации и первом внешнем доказательстве. Product
Owner позднее закрыл их в acceptance receipt v3, но это не переписывает
receipt v1 задним числом. В будущем статус `accepted` возникает только когда внешний
receipt связывает содержательное действие Product Owner с immutable digest; в
тогдашнем planning-only состоянии эту роль выполняло указанное task provenance.
Сам transcript хранится вне репозитория; здесь сохранены дата и точные
содержательные выдержки, но не вымышленная локальная ссылка на него.
Accepted v1 разрешает поддерживать PRD,
technical specification и agent-executable plan согласованными, но **не
разрешает product runtime implementation** до отдельного решения Product
Owner закончить planning-only phase.

## 12. Product Owner acceptance receipt версии v2

Intent Amendment 0001 не редактирует историю v1 задним числом. Его external
manual receipt — явная инструкция Product Owner в текущей задаче Codex от
2026-08-08: широкая компетенция LLM и более узкая компетенция пользователя
создают «бомбардировку терминами»; пользователь может не попросить перевод и
бездумно ответить «да»; поэтому нетехническое объяснение и механизмы «семь раз
отмерь, один раз отрежь» должны работать по умолчанию.

Это содержательный выбор, а не generic assent: он называет failure mode,
требуемый default и желаемую защиту. Receipt принимает plain-language Decision
Card, Terminology Debt, recognition-based response и proportional evidence
ladder. Он не вводит буквальные семь проверок, обязательный длинный разговор
или запрет technical detail. Полное изменение, цена и ожидаемый результат
сохранены в
[Intent Amendment 0001](worker-orchestration-intent-amendment-0001-plain-language-decisions.md).

## 13. Product Owner acceptance receipt версии v3

В текущей задаче Codex от 2026-08-09 Product Owner содержательно закрыл три
delivery fork, ранее найденные аудитом:

1. **Полноценное локальное приложение.** Выбран вариант C и добавлена
   мотивация: один project folder может содержать 50–60 перепрыгивающих
   sessions; пользователь не обязан помнить, где осталось ценное. Нужны
   supervisor/command view, индексация, связи, завершение, archive и безопасный
   delete, а не ещё один transcript list.
2. **Несколько внешних Rust-кандидатов из проектов пользователя.** Выбран
   вариант A с делегированием Sol подобрать portfolio. Read-only audit выбрал
   Battleship → Entropy → Netstead и reserve vtnctl-contol с отдельными entry
   conditions; выбор не даёт разрешения менять эти repositories.
3. **Ранний durable-job hardening Scalens subscription bridge.** Выбран вариант A:
   ID/status/progress/heartbeat/log/result/reconnect и liveness policy должны
   быть доказаны до Worker runtime; полный Rust rewrite остаётся отдельным
   value-gated решением.

Это не generic assent: ответы выбрали варианты, добавили failure mode и
делегировали bounded выбор пилотов. Receipt закрывает три прежних Open Product
Decisions и разрешил собрать v3 Product Understanding. Документ не принимал
себя и не завершал planning-only mode. Поздний holistic external receipt,
записанный в IA-0002, связал пакет только после содержательной реакции Product
Owner на три различимые проекции:

1. первый запуск на десятках разобранных и неразобранных sessions и selective
   project memory;
2. честные границы archive/delete, включая неизвестное содержимое и владение
   raw history (закрыто accepted Preview-решением 2026-08-16);
3. порядок `H00 → S00 → Worker runtime`, его задержку первого Worker slice и
   границу операций разных harness adapters (для Preview закрыто решением
   2026-08-16).

Correction или осознанное consequence recognition в одной проекции не
принимает остальные автоматически. Один итоговый receipt допустим только после
содержательной реакции на все применимые проекции; одиночное «да» всё ещё
недостаточно.

## 14. Закрытые долги v3 и оставшееся evidence

Два последствия меняли пользовательское обещание и ранее блокировали holistic
v3 recognition; оба закрыты accepted Preview-решениями 2026-08-16
(см. addendum в конце этого раздела):

1. **Raw history после archive — закрыто:** принята локальная immutable copy
   с digest, видимым размером, export и cleanup; provider transcript никогда
   не редактируется.
2. **Hermes/Pi/Claude lifecycle в MVP — закрыто для Preview:** в текущем
   Preview нет OpenCode/Hermes/Pi/Claude adapter; Preview даёт discover/read/
   search/lineage/state/open-source, а resume/fork/provider archive/delete и
   все provider mutation отключены, пока не доказаны отдельно; будущие модели
   и harnesses остаются replaceable adapters.

Начальный импорт `unassigned + closure_missing`, запрет auto-merge intents и
блокировка provider delete при неизвестном содержимом являются безопасными
следствиями уже принятых решений, а не ещё одним скрытым выбором.

Следующие вопросы важны, но не меняют aligned product и поэтому не блокируют
этот handshake:

- winning harness для exact Luna/Flash и разных task families;
- первый доказанный sandbox/VM tier и границы его удешевления;
- когда второй сильный planner создаёт marginal value;
- concrete concurrency, timeout, compaction и routing thresholds;
- где RTK, Graphify, GEPA и новые mechanisms окупают lifecycle;
- какие upstream seams со временем выгодно портировать в Rust.

Их выбирают bounded experiments под неизменным product intent и Quality
Contract. Если experiment обнаружит новый продуктовый fork, он возвращается
сюда как Understanding Debt или Intent Amendment, а не маскируется adapter
решением.

### Addendum 2026-08-16 — accepted Session Command Center Preview-решения

- Текущие Preview-источники — только Codex и DeepSeek Harness.
- В этом Preview нет OpenCode/Hermes/Pi/Claude adapter; будущие модели и
  harnesses остаются replaceable adapters.
- Archive создаёт immutable local raw-transcript snapshot с digest, видимым
  размером, export и cleanup; provider transcript никогда не редактируется.
- Решение Preview 2026-08-16 отложило H00, пока Claude был недоступен. Сейчас
  bounded exact-Opus calls работают, но durable transport не доказан: это
  блокирует claim полного S00/MVP, не read-only Preview или P00.
- Preview поддерживает discover/read/search/lineage/state/open-source.
  Resume/fork/provider archive/delete и все provider mutation отключены, пока
  не доказаны отдельно.
- В Preview исполним только registry archive/unarchive; archive никогда не
  запускает/останавливает/возобновляет процесс.
- Overnight DeepSeek automation приостановлена; отдельная ручная bounded
  Harness-работа может приниматься.

### Accepted v4 receipt (2026-08-21)

Product Owner содержательно выбрал P00 как раннее доказательство, отдельно
потребовал не сокращать широкий H1, поставил Git/source safety до model spend и
определил N уровней через полную экономическую эффективность, bounded
experiments и повторную калибровку после release changes. Он также зафиксировал
два reverse brief, обучение постановке по атрибутированным ошибкам и будущий
privacy-preserving перенос validated lessons. Полный receipt и consequence
boundaries находятся в IA-0003; эта секция только связывает его с v4 digest.

## 15. Связанные документы и решения

- [Canonical PRD](worker-orchestration-product-spec.md)
- [Intent Amendment 0001: понятный выбор до согласия](worker-orchestration-intent-amendment-0001-plain-language-decisions.md)
- [Intent Amendment 0002: session-aware local product](worker-orchestration-intent-amendment-0002-session-aware-local-product.md)
- [Intent Amendment 0003: Proof Slice and economically adaptive delegation](worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)
- [Каноническое нетехническое описание продукта](../../README.md)
- [Technical specification](../architecture/worker-orchestration-technical-spec.md)
- [Agent-executable build plan](../architecture/worker-orchestration-executable-plan.md)
- [Agent-native engineering foundation](../architecture/agent-native-engineering-foundation.md)
- [ADR-0033: deliberate Product Alignment](../adr/0033-require-deliberate-product-alignment.md)
- [ADR-0040: economic delegation depth and context relay](../adr/0040-govern-delegation-depth-by-economic-value.md)
- [ADR-0034: contract-first walking skeleton](../adr/0034-build-through-a-contract-first-walking-skeleton.md)
- [ADR-0035: version intent changes](../adr/0035-version-material-goal-changes.md)
- [ADR-0036: session-aware local application](../adr/0036-make-the-mvp-a-session-aware-local-application.md)
- [ADR-0037: staged Rust-project pilots](../adr/0037-prove-portability-through-staged-rust-project-pilots.md)
- [ADR-0038: early Delegate Opus hardening](../adr/0038-harden-delegate-opus-before-worker-runtime.md)
- [Session-management and pilot research](../research/session-management-and-pilot-selection-2026-08-09.md)
- [Candidate-v3 Opus challenge and Sol adjudication](../research/session-aware-candidate-v3-opus-challenge-2026-08-09.md)
- [Source synthesis: Product Alignment and autonomous execution](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md)
- [Opus challenge and Sol adjudication](../research/product-alignment-opus-challenge-2026-08-08.md)
