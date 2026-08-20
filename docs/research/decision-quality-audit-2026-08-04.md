# Ревизия качества решений Worker Orchestration

**Дата среза:** 2026-08-04
**Статус:** продуктовый аудит; не принимает новых решений и не изменяет ранее принятые ADR

### Дополнение после продуктового выбора

**Дополнение 2026-08-08.** Последующие ответы пользователя и source audit
закрыли ещё четыре архитектурные развилки: harness-aware execution
([ADR-0023](../adr/0023-optimize-the-model-harness-combination.md)), complete
resource-aware plan selection
([ADR-0024](../adr/0024-select-complete-resource-aware-execution-plans.md)),
verified Sol Epoch rotation
([ADR-0025](../adr/0025-rotate-sol-context-through-verified-epochs.md)) и
tiered split-plane Execution Cells
([ADR-0026](../adr/0026-use-tiered-split-plane-execution-cells.md)). Current
source and local evidence are consolidated in
[the 2026-08-08 routing/context/cell research](resource-aware-routing-context-and-execution-cells.md).
The historical counts below describe the earlier audit snapshot and must not be
read as the current ADR total.

Позднее 2026-08-04 пользователь принял рекомендуемый управляемый вариант по
всем десяти открытым развилкам. Решения зафиксированы в
[ADR-0014–ADR-0022](../adr/README.md); вариант Value-Gated Rust Convergence уже
полностью соответствовал ADR-0011 и был явно подтверждён повторно. Численные
thresholds не были угаданы заранее и остаются evidence-calibrated policy.

Уточнения пользователя стали частью решений: безопасность анализирует и
устраняет ненужные препятствия без самоослабления; Host Adapters подключают
новые Workers модульно; планирование усиливает исходный planning intent,
учитывает возможности Workers и учится по downstream результату; Luna и Flash
образуют меняющийся гетерогенный portfolio, а не постоянную пару Builder/Critic;
Git Autopilot является default UX для нетехнического пользователя. Исторические
таблицы ниже сохранены как состояние evidence до принятия решений.

Последующее уточнение того же дня расширило default Git Autopilot до
trusted-control-plane commit, push, PR create/update, check-governed merge и
deploy только через adapter с доказанной compensation operation. Это не даёт
remote authority Worker и не изменяет текущий Delegate Opus contract. Ручной
Git остаётся secondary expert opt-out; внешний effect не требует отдельного
технического подтверждения, но всегда имеет visible authority profile, durable
receipt и честное описание residual consequences. Решение обновлено в
[ADR-0021](../adr/0021-make-git-autopilot-the-default-experience.md).

Интегрированная архитектура и roadmap теперь оформлены в
[технической спецификации](../architecture/worker-orchestration-technical-spec.md)
и её [продуктовом переводе](../product/worker-orchestration-product-spec.md).
Поэтому численные итоги и «открытые» таблицы ниже следует читать только как
исторический аудит до закрытия ADR-0014–ADR-0022, а не как текущий backlog.

## 1. Зачем нужен этот аудит

За время продуктового обсуждения были приняты решения о планировании, дешёвых
Workers, взаимной критике, памяти, GEPA, Rust-ядре и переносимых skills. Параллельно
появились исследовательские предложения о workspaces, sandboxing, маршрутизации,
компактизации и надёжном исполнении. Они находятся на разных уровнях зрелости:
часть уже стала ADR, часть хорошо исследована, но ещё не принята, а часть пока
остаётся намерением без проверки реального маршрута Luna или Flash.

Цель этой ревизии — не переобсудить всё заново, а отделить:

1. принятые решения с понятной мотивацией, ожидаемым результатом и сильной
   внешней опорой;
2. принятые решения, которые логически согласованы, но ещё требуют нашей
   эмпирической проверки;
3. обсуждённые, но не принятые продуктовые развилки;
4. параметры, которые намеренно нельзя выбирать до появления данных;
5. случаи, где найденный open-source механизм меняет следующий инженерный шаг.

### Короткий вывод

- **13 решений приняты:** у каждого записаны причина и ожидаемый эффект.
- **7 решений имеют сильную внешнюю опору; 6 требуют нашей эмпирики**, потому
  что чужой проект не может доказать эффективность именно Luna, Flash и Sol.
- **Ни одно принятое решение не пришлось отменить** после дополнительного
  source audit.
- **Есть 10 открытых развилок.** Почти везде мотивация и желаемый эффект уже
  понятны; не хватает совместимости, экономики или явной границы продукта.
- Единственная мотивация, которая пока известна лишь частично, относится к
  публикации результата: мы знаем, что обычный Git не должен перекладываться на
  пользователя, но ещё не выбрали, имеет ли система право менять его ветку или
  должна остановиться на отдельном green Integration Candidate.
- Главная коррекция курса: до собственной реализации workspace backend нужно
  проверить близкий Rust-проект Ephemeral Sandbox.

## 2. Как читать доказательства

### Уровни open-source evidence

| Уровень | Что установлено | Чего уровень не доказывает |
|---|---|---|
| **E3 — source-audited и поведенчески сопоставлен** | Изучены исходники на зафиксированной ревизии; конкретный механизм, его границы и failure modes сопоставлены с нашим контрактом. | Что модуль совместим с нашими subscription-маршрутами, безопасен в нашей среде или выгоден на Luna/Flash. |
| **E2 — source-audited** | Исходники и лицензия изучены, полезные механизмы и опасные расхождения известны. | Что выбран правильный способ интеграции или достигнута требуемая экономика. |
| **E1 — названный кандидат** | Известен подход, paper, документация или проект, заслуживающий проверки. | Что фактическая реализация соответствует обещаниям. |
| **E0 — не исследовано** | Внешней опоры пока нет. | Ничего; требуется исследование или локальный эксперимент. |

Отдельно от E0–E3 существует **локальное доказательство совместимости** и
**экономический benchmark**. Ни архитектурная аналогия, ни красивый open-source
код не доказывают, что Codex Desktop передаст нужную task-семантику, что Hermes
запустит точную модель через нужную подписку или что Flash окажется выгоднее Luna
на конкретном классе задач.

### Состояние ADR

- В репозитории 13 принятых ADR.
- Во всех 13 явно записаны **мотивация**, **решение** и **ожидаемый результат**.
- В ADR-0001, 0002, 0004, 0005 и 0006 нет отдельного раздела
  `Consequences`. Это долг документации, а не признак непринятого решения.
- Исследовательский документ, даже подробный, не является принятым решением.
  До явного выбора пользователя он остаётся предложением.

## 3. Принятые решения с сильной внешней опорой

Эти решения не требуют повторного продуктового выбора. Для них уже известны
мотивация и ожидаемый эффект, а open source подтверждает, что ключевые механизмы
не являются изобретением с нуля. Будущая работа должна проверять интеграцию и
метрики, а не заново выбирать принцип.

| ADR | Мотивация | Ожидаемый результат | Что уже сравнили | Evidence и оставшийся долг |
|---|---|---|---|---|
| [0002 — адаптивная политика под управлением Sol](../adr/0002-sol-governed-adaptive-policy.md) | Ошибки дешёвых моделей полезны как evidence, но автоматическая запись каждого вывода в live skill создаёт cargo cult и позволяет слабой модели менять правила. | Luna и Flash постепенно улучшаются через versioned policy, не получая права ослабить invariants или принять собственный результат. | GEPA, ACE, Hermes Agent Self-Evolution, Gossipcat и ReasoningBank демонстрируют разные контуры reflection/curation; последние два также показывают опасность self-judge, auto-promotion и необратимого накопления. | **E3.** Принцип подтверждён. Нужны conformance tests Promotion Gate и реальный longitudinal benchmark, но не новый выбор authority. |
| [0003 — GEPA как offline Policy Laboratory](../adr/0003-gepa-offline-policy-laboratory.md) | Нужен современный оптимизатор текстовых policy без переноса Python и optimizer authority в live path; shadow-эксперимент не должен становиться вечным. | Rust остаётся каноническим runtime, GEPA выдаёт ограниченные кандидаты, а каждый experiment заканчивается Sol-решением promote/reject. | Standalone GEPA сопоставлен с DSPy, PromptWizard, ACE и Hermes Self-Evolution. PromptWizard старее и API-ориентирован; DSPy слишком широк для live kernel; GEPA лучше соответствует богатому textual feedback и holdout evaluation. | **E3.** Решение сохраняется. Перед первым experiment нужны pinned revision, frozen dataset contract и fail-closed subprocess fixture. |
| [0009 — адаптивный maintenance trigger с обязательным backstop](../adr/0009-trigger-policy-maintenance-adaptively-with-a-backstop.md) | Фиксированный аудит может тратить дорогие токены без пользы; полностью предиктивный trigger может бесконечно откладывать уборку. | Ревизии происходят раньше при полезном signal, реже в спокойные периоды, но evidence debt никогда не остаётся без проверки навсегда. | Gossipcat реализует drift/recovery и performance signals; ACE — counters, pruning и curator loop; GEPA — batch evaluation; observability-проекты показывают пригодные event signals. | **E3 для механизма, не для чисел.** Сам принцип принят; thresholds намеренно калибруются по нашим runs. |
| [0010 — обратимая трёхуровневая Policy Memory](../adr/0010-keep-policy-memory-reversible-and-tiered.md) | Полная история раздувает live context, а один переписываемый summary уничтожает provenance и edge cases. | Working Set остаётся малым, digests сохраняют ссылки на первичное evidence, ошибочную компактизацию можно отменить через Archive. | OpenHands condenser, h5i и context-mode дают append-only events, recoverable summaries и deterministic retrieval; Letta Code, Mem0 и Graphiti сравнивались как memory systems; ReasoningBank служит отрицательным примером self-judged append-only lessons. | **E3.** Product-owned memory подтверждена. Это не доказательство возможности заменить внутреннюю compaction Codex Desktop. |
| [0011 — тонкое Rust-ядро и replaceable edges](../adr/0011-own-a-thin-rust-kernel-and-replace-the-edges.md) | Полностью переписывать зрелые проекты дорого, но отдавать большому framework каноническое состояние, authority и provider assumptions опасно. | Ядро владеет invariants и receipts; модели, harnesses, optimizers и библиотеки заменяются через adapters; Rust-порты делаются только при доказанной полной выгоде. | Hermes, Agent Skills tooling, GEPA, OpenHands, Microsoft Agent Framework, LangGraph, CrewAI, AutoGen, Temporal, Restate, Gas City и несколько Rust libraries дают разные границы reuse. | **E3 как архитектурный синтез.** Каждая конкретная dependency всё равно требует license, failure-semantics и conformance spike. |
| [0012 — immutable Skill Capsule на каждый run](../adr/0012-give-each-run-an-immutable-skill-capsule.md) | Fresh Worker должен получить Ponytail или другой skill целиком, без пересказа Sol, лишнего каталога и mutable shared directory. | Один run получает точные проверенные bytes, read-only activation и receipt; несовместимый или отсутствующий обязательный skill блокирует dispatch. | Agent Skills, skillfile, agnix, SkillSpec, Hermes skills, Runx, Grimoire, Vercel skills, Skills Manager и agent-skills-guard исследованы по функциям, trust boundary и лицензиям. | **E3.** Формат и contract приняты. Нужны dependency/conformance spike и реальные activation receipts для каждого Host Adapter. |
| [0013 — обязательное Sol-owned адаптивное планирование](../adr/0013-require-sol-owned-adaptive-planning-before-execution.md) | Экономика продукта возникает, когда сильная модель заранее снимает архитектурную неопределённость с дешёвого Worker; чрезмерный план столь же вреден, как отсутствие плана. | Каждый Worker получает minimum-sufficient slice, а planning policy улучшается по downstream коду, defects, rework, cost и latency. | Hermes planning/decomposition, Spec Kit, OpenSpec, Aider architect/editor, ACE, GEPA, AFlow, ADAS, EvoAgentX и Agent Lightning исследованы как planning, search и feedback mechanisms. | **E3 для обязательного gate.** Состав дополнительных planners остаётся отдельным непринятым выбором. |

## 4. Принятые решения, которым ещё нужна наша эмпирика

У этих решений есть полная продуктовая история и достаточно внешних аналогов,
чтобы не считать их произвольными. Однако их главное обещание относится именно
к нашим Workers, Task Families и стоимости Sol. Open source не может доказать
это вместо controlled runs.

| ADR | Почему принято | Ожидаемый результат | Внешняя опора и её предел | Единственный следующий способ закрыть gap |
|---|---|---|---|---|
| [0001 — Worker Orchestration отдельно от Delegate Opus](../adr/0001-separate-worker-orchestration.md) | Одновременный rewrite связал бы два продукта, задержал проверку worker economics и рисковал уже существующими subscription guards. | Отдельно доказать ценность дешёвых Workers, не дестабилизируя Opus; позже оценить rewrite по собственным данным. | Aider и adapter-based runtimes подтверждают разделение reasoning/execution ролей, но прямого внешнего аналога именно нашей границы нет. **E2.** | Зафиксировать contract boundary тестами первого Rust MVP; не проводить новый framework search до появления фактического пересечения модулей. |
| [0004 — policy из Worker Baseline, Task-Family Overlay и Repository Context](../adr/0004-three-level-worker-policy.md) | Универсальная policy стирает различия Luna/Flash, а policy на каждый repo overfit-ит и дробит evidence. | Переносимые сильные стороны накапливаются между repos, повторяющиеся ошибки получают специализацию, локальные факты не становятся глобальными правилами. | Gossipcat использует per-agent/category performance и relevance injection; RouteLLM показывает cohort-based routing. Их категории и thresholds hardcoded и не доказывают нашу трёхуровневую гранулярность. **E3 по аналогам.** | Провести benchmark baseline-only против baseline+family на frozen cross-repository cohorts. |
| [0005 — один непротиворечивый Worker Brief, конфликт идёт Sol](../adr/0005-one-worker-brief-with-escalation.md) | Дешёвый Worker не должен угадывать приоритет между plan, policy, repo и skill; Sol не должен вручную переписывать каждый обычный brief. | Меньше interpretation failures и дешевле ordinary dispatch; источник ошибки легче отнести к brief или execution. | Spec Kit даёт contradiction checks; h5i и Skill Capsule designs подтверждают frozen instruction boundary. Готового general-purpose reconciler с нашей authority model не найдено. **E2.** | Создать deterministic conflict corpus и измерить false dispatch / false escalation до реализации learned reconciliation. |
| [0006 — tests, дешёвый Peer Critic и Sol adjudication для каждого результата](../adr/0006-sol-adjudicates-work-and-peer-critique.md) | Дешёвая критика экономит внимание Sol только тогда, когда её hallucinations и misses тоже получают labels; Builder и Critic должны улучшать одну общую цель. | Sol получает всё более точный first pass, тратит меньше дорогого reasoning, а Builder briefs и Critic Policy улучшаются совместно. | Gossipcat даёт grounded cross-review и per-category reviewer performance; Karajan — exact-diff-hash verdicts и pre-gates; h5i — frozen peer boundary. Ни один не доказывает economics пары Luna↔Flash. **E3.** | На одном frozen task set поменять Luna/Flash ролями и измерить defect recall, false positives, Sol review time и полную стоимость. |
| [0007 — записывать каждый run, повышать только recurring comparable patterns](../adr/0007-record-every-run-promote-recurring-patterns.md) | Обучение только на failures теряет successes и critic misses; правило после каждого run превращает шум в cargo cult. | Сигнал не теряется, но live policy растёт только при повторяемой пользе в сопоставимой cohort. | Gossipcat применяет Wilson estimates, drift и skill effectiveness; ACE — helpful/harmful counters; GEPA — holdout candidates. У всех другая authority/promotion model. **E3.** | На накопленном synthetic+real replay сравнить promotion precision и regret с per-run learning и no-learning baselines. |
| [0008 — Task Families эволюционируют только после одобрения Sol](../adr/0008-govern-task-families-with-sol-approved-evolution.md) | Статичная taxonomy устаревает; automatic clustering может ошибочно смешать failures или спрятать recurrence чрезмерным splitting. | Families следуют реальной повторяемой работе, а неоднозначный run остаётся usable без загрязнения overlay. | Gossipcat показывает пользу и риск hardcoded category taxonomy; memory/routing systems дают similarity mechanisms, но не проверяют comparability через success checks и failure surfaces. **E2.** | Провести blind batch-family experiment: proposals системы против Sol-labelled cohorts с отдельным штрафом за false merge. |

Ни одно из этих шести решений сейчас не опровергнуто. Их слабое место — не
мотивация и не отсутствие open-source идей, а отсутствие наших измерений.

## 5. Явно отвергнутые варианты

Это не backlog и не потерянные идеи. Они были рассмотрены и отвергнуты
принятыми ADR. Open-source проект, который использует такой механизм, может
дать отдельный алгоритм или fixture, но не должен вернуть отвергнутую authority
model через зависимость.

| Не выбранный вариант | Почему отвергнут | Что показал open source |
|---|---|---|
| **Worker или critic сам переписывает live skill/policy** | Одна слабая модель и один noisy run не могут становиться product authority. Кандидат допустим, promotion — только Sol. | Hermes Self-Evolution, Gossipcat и ReasoningBank показывают полезность reflection, но также auto-change, self-judge и слабые promotion gates. Эти failure modes усиливают ADR-0002. |
| **Новая постоянная rule после каждой ошибки** | Это прямой путь к cargo cult, repo overfit и бесконечному prompt growth. | ACE counters, GEPA holdouts и Gossipcat Wilson estimates дают более сильные alternatives: comparable evidence, confidence и batch promotion. |
| **Risk-tier review, где часть работ не видит Sol** | Пользователь явно выбрал tests + дешёвый Peer Critic + Sol для каждой работы. Иначе critic не получает надёжный label, а sole acceptance authority размывается. | Gossipcat и Karajan подтверждают пользу pre-review, но не дают оснований передать ему acceptance. |
| **Несколько конфликтующих инструкций с выбором приоритета самим Worker** | Дешёвый Worker не должен принимать скрытое продуктовое решение. Неоднозначность останавливает dispatch и идёт Sol. | Spec Kit contradiction checks и frozen-artifact patterns подтверждают пользу раннего разрешения; готового authority-compatible reconciler нет. |
| **GEPA в live path, GEPA auto-promotion или вечный shadow** | Python optimizer не владеет runtime и safety; каждый bounded experiment обязан закончиться promote/reject. | PromptWizard, DSPy, GEPA и Hermes Self-Evolution показывают, почему optimizer удобен как laboratory, но не заменяет независимый gate. |
| **Навсегда фиксированная Task Family taxonomy или полностью автоматическая taxonomy** | Первая устареет, вторая может без разрешения смешать несопоставимые failures. | Hardcoded categories Gossipcat полезны операционно, но являются именно ограничением для нашей переносимой policy. |
| **Только фиксированный maintenance cadence или только предиктивный trigger** | Первый делает дорогой ритуал, второй может бесконечно копить debt. Принята adaptive preflight + mandatory backstop. | Drift signals Gossipcat и curator mechanisms ACE поддерживают adaptive часть; обязательная гарантия остаётся нашим invariant. |
| **Один необратимо переписываемый summary или автоматическое удаление evidence в MVP** | Потерянную provenance нельзя восстановить, а ранняя retention policy ещё не доказана. | OpenHands condenser и context-mode показывают recoverable archive; необратимое truncation Gossipcat служит отрицательным примером. |
| **Принять большой framework целиком или считать любой Rust-порт зрелостью** | Framework не должен владеть Sol authority и canonical evidence; механический rewrite без общей выгоды — дорогой dogfooding. | Gas City, Agent Framework, LangGraph и другие содержат сильные части, но также собственные state/provider assumptions. ADR-0011 оставляет их replaceable edges. |
| **Глобальная mutable skill directory, весь каталог в context или пересказ skill силами Sol** | Это создаёт drift, лишние токены и непрогнозируемую authority. | Agent Skills, skillfile, Hermes и Vercel skills позволяют точное materialization; read-only run capsule остаётся нашим enforcement contract. |
| **Начать execution без плана или требовать одинаково огромный micro-plan всегда** | Первый вариант перекладывает архитектуру на дешёвого Worker, второй создаёт over-engineering и context waste. | Aider подтверждает separation planner/editor; Hermes plan и Superpowers дают полезную дисциплину, но microstep bloat — отрицательный fixture. |

## 6. Обсуждённые, но пока не принятые решения

Здесь исследование не даёт права молча выбрать вариант. В таблице отдельно
указано, что уже известно и какой ровно шаг должен предшествовать ADR.

| Развилка | Что известно о мотивации и результате | Open-source alternatives | Что пока неизвестно | Следующее действие |
|---|---|---|---|---|
| **Топология параллельных Worker Workspaces** | Мотивация известна: до 10 Luna + 10 Flash не должны делить writable Git state, ломать checkout или возвращать пользователю обычные merge-вопросы. Ожидание известно: private execution, immutable artifacts, один Sol-owned integration writer. | Native Git, Worktrunk, Jujutsu, h5i, Vibe Kanban, dmux, Superset, OpenHands Agent Canvas, Sculptor, Gas City и новый Rust [Ephemeral Sandbox](https://github.com/Ephemeral-AI-Lab/ephemeral-sandbox). **E3.** | Совместим ли Ephemeral Sandbox с dirty-source snapshot, Skill Capsule, local macOS routes и нужной производительностью. | **Compatibility spike Ephemeral Sandbox**, затем явный выбор между ним как backend и собственной реализацией схемы Run Baseline → private workspace → Integration Queue. |
| **Execution Safety Envelope** | Мотивация и продуктовый эффект известны: дешёвый Worker не должен расширять filesystem/network/credential/tool authority, а каждый effect должен иметь receipt. | `davidondrej/skills`, `nono`, Anthropic Sandbox Runtime, SkillGuardrail, `cc-audit`, Snyk Agent Scan, h5i, Covenant, context-mode; далее gVisor, Firecracker и Agent Sandbox. **E3.** | Какие гарантии реально даёт текущий Codex route Luna; достаточно ли `nono` для Flash; где проходит локальная граница OS sandbox. | После workspace spike провести hostile conformance probes двух Host Adapters и сделать явный выбор safety promise. Regex-only вариант не соответствует уже сформулированной цели. |
| **Default Planner Topology** | Обязательное Sol-owned planning уже принято. Не выбрано, когда нужны Opus/Fable/другой независимый planner или challenger. Ожидание: получать дополнительное качество только там, где оно окупает latency и usage. | Hermes, Aider, Spec Kit/OpenSpec, Delegate Opus, AFlow, ADAS, EvoAgentX, Agent Lightning. **E3.** | Task signals и реальный marginal gain от второго/третьего planner. | Сравнить Sol-only, всегда-on council и adaptive escalation на frozen plans; затем выбрать default. Текущая рекомендация исследования — Sol всегда, дополнительные сильные planners адаптивно. |
| **Публикация Integration Candidate** | Мотивация частично известна: система должна сама разруливать обычный Git и не тревожить пользователя. Не определено, означает ли это только green local candidate, изменение рабочей ветки, отдельную ветку или PR. | Native Git `merge-tree`, Mergiraf, gitoxide, Jujutsu, Worktrunk и Karajan. **E3.** | Где заканчивается автоматическая локальная интеграция и начинается внешне заметная публикация; какие user changes можно затронуть. | После выбора workspace topology принять отдельную publication policy. До этого безопасная граница — отдельный green Integration Candidate без merge/push/PR. |
| **Выбор Builder/Critic и cost-aware routing Luna ↔ Flash** | Мотивация полностью известна: оптимизировать accepted quality на полную стоимость, а не максимизировать качество любой ценой. Желаемые роли обеих моделей известны, но не должны стать hardcode. | RouteLLM, LiteLLM и Gossipcat дают routing/evaluation structures и per-agent performance. **E3 для логики.** | Реальные model identities, качество, latency, quota consumption и comparative economics на наших Task Families. API pricing не равен subscription usage. | Сначала доказать Host Adapter routes, затем провести reciprocal Builder/Critic benchmark и только после этого принять initial routing policy. |
| **Точные Host Adapter routes и subscription compatibility** | Ограничение известно: Luna — через approved OpenAI subscription, Flash — через approved OpenCode Go route; Luna не должна незаметно уйти в OpenCode Go или paid API. Результат: воспроизводимый fail-closed dispatch нужной модели и доказанный способ использования harness. | Hermes, Pi, OpenCode, Codex CLI/Desktop и их skill/session/command/sandbox mechanisms изучены; ADR-0023 принял общий Manifest + Invocation Plan contract. **E2.** | Реальная Luna/Flash identity, значение `Reasoning Max`, billing/quota, task lifecycle, sandbox и comparative value Hermes/Pi/native OpenCode. Source/catalog support не является live proof. | Выполнить native Codex Luna и minimal Flash E0 proof, затем paired Flash E6 на одной модели/Brief/outer sandbox; сохранить requested/effective invocation, model/billing/sandbox/degradation receipts. До этого exact combination остаётся hypothesis. |
| **Cheap-model Evidence Digest и compaction host context** | Product-owned reversible digests уже приняты в ADR-0010. Не решено, входит ли в MVP замена внутренней compaction длинного Codex loop. | OpenHands condenser поддерживает отдельную дешёвую модель, append-only canonical events, soft/hard triggers и recoverable summaries; context-mode даёт typed archive/retrieval. **E3.** | Есть ли у Codex Desktop поддерживаемый hook для замены внутреннего compactor; сохраняется ли subscription economics. | В MVP реализовать только product Evidence Digest. Отдельно провести capability probe Codex; не обещать замену host compaction без поддерживаемого интерфейса. |
| **Durable execution backend** | Мотивация известна: disconnect, restart или долгий run не должны превращать начатую работу в неизвестное состояние; двадцать Workers требуют leases, retry и reconciliation. | Gas City, Temporal, Restate, Microsoft Agent Framework, LangGraph и h5i дают durable sessions/journals/replay. **E3.** | Нужна ли внешняя distributed infrastructure или достаточно embedded Rust journal; цена эксплуатации каждого варианта. | Сделать небольшой Rust journal/replay spike и сравнить его failure matrix с Gas City/Temporal/Restate. Для MVP предпочтителен embedded вариант, если он проходит crash fixtures. |
| **Delegate Opus: durable task/progress/disconnect semantics и timeout** | Необходимость observability/reliability уже принята как часть ADR-0001. Известный failure: сложная задача продолжает выполняться, а вызывающая сторона не получает durable состояние или результат. | MCP SDK 1.29.0 уже содержит progress notifications и experimental tasks (`tasks/get`, `tasks/result`, `tasks/list`, `tasks/cancel`); Gas City/Temporal/Restate дают lifecycle patterns. **E3 по доступным механизмам.** | Поддерживает ли текущий Codex Desktop negotiation MCP tasks; как reconnect получает result; какой timeout оправдан после async lifecycle. | Сначала compatibility spike MCP task negotiation и durable `started/heartbeat/completed/failed`; затем выбрать timeout. Простое увеличение timeout — неполное исправление. |
| **Срок и условие Rust rewrite Delegate Opus** | Решение «не в MVP Worker Orchestration» уже принято. Известная мотивация будущего rewrite — согласованность, lifecycle reliability и Rust ownership; ожидаемый результат — лучший модуль, а не механический порт. | ADR-0011 задаёт Value-Gated Rust Convergence; прямой framework choice пока не нужен. **E1.** | Появится ли достаточная выгода после точечных reliability fixes; какие TypeScript mechanisms действительно мешают. | Оставить deferred. Открывать port proposal только при измеренном lifecycle/control cost и заранее замороженном conformance corpus. |

## 7. Намеренно отложенные численные параметры

Это не забытые решения. Выбор числа без baseline сейчас был бы именно тем
hardcode и overfitting, которого продукт хочет избежать.

| Параметр | Почему пока нельзя фиксировать | Что должно дать число |
|---|---|---|
| Максимальная concurrency Luna/Flash | «10 + 10» — stress target, а не доказанная ёмкость host, quota и integration queue. | Load test после Host Adapter и workspace spikes. |
| Минимум evidence для Candidate Lesson / Task Family change | Variance Workers и частота сопоставимых задач неизвестны. | Replay/benchmark ADR-0007 и 0008; confidence-aware rule, а не одно глобальное число. |
| Maintenance backstop по runs и времени | Неизвестен нормальный yield одной ревизии. | Первые batches с записью cost, changes и no-op outcomes. |
| Slice size и Rust Work Pack depth | Нужная детализация зависит не от абстрактного «риска», а от downstream clarification, defects и unused detail. | Planning Evaluation Records по Task Families и Workers. |
| Planner/Opus escalation и sampling rate | «Каждый десятый» пока не связан ни с novelty, ни с quality drift, ни с стоимостью. | Planner topology benchmark и signal-based trigger с обязательным audit backstop. |
| Delegate Opus timeout | Без durable lifecycle длинный timeout лишь дольше скрывает неизвестное состояние. | Сначала async/reconnect semantics, затем latency distribution сложных calls. |

## 8. Новые source audits, которые изменили или уточнили рекомендацию

### Ephemeral Sandbox — сначала spike, потом собственный workspace layer

[Ephemeral Sandbox](https://github.com/Ephemeral-AI-Lab/ephemeral-sandbox), MIT,
аудит commit `e4974d1f9aac702b35e052629cb070c897989352`, уже реализует на Rust
общую стабильную base, изолированные writable sessions, LayerStack/CAS,
ограниченную observability, authenticated gateway, hostile archive validation и
атомарную all-or-nothing публикацию changes. Он не является hardened microVM
границей для mutually untrusted tenants, но достаточно близок к нашей
workspace-задаче, чтобы **собственная реализация до compatibility spike стала
неоправданным NIH**.

### Gas City — durable lifecycle можно заимствовать, не принимая весь runtime

[Gas City](https://github.com/gastownhall/gascity), MIT, аудит commit
`b97de0fc570e327907e4cf0de0b0ef7a437e1d84`, содержит provider abstraction,
durable sessions, leases, crash reconciliation, retries, bounded parallel
lifecycle, event stream и materialization skills. Он слишком широк и написан на
Go, чтобы становиться Rust-ядром, но его state transitions и failure fixtures
должны войти в сравнение embedded journal.

### Gossipcat — полезная статистика для Critic и routing, но не runtime authority

[Gossipcat](https://github.com/gossipcat-ai/gossipcat-ai), MIT, аудит commit
`c5f9e2916145369f717f620269b3e8d1e6d2c168`, реализует grounded cross-review,
per-agent/category performance, Wilson-based skill effectiveness, drift/recovery,
relevance-based skill injection и audit chains. Это усиливает ADR-0006–0008 и
даёт готовые идеи для signals. Нельзя переносить его authority целиком: он
автоматически создаёт skills после повторных ошибок, использует hardcoded
категории/thresholds, некоторые ошибки записи audit обрабатывает fail-open и
необратимо обрезает memory.

### Karajan Code — хорошие exact-diff gates, неприемлемая safety модель целиком

[Karajan Code](https://github.com/manufosela/karajan-code), AGPL-3.0, аудит
commit `5106938399abc881f790365537b3eb34b8eb3d1c`, полезен exact-diff-hash
verdicts, deterministic pre-gates, cross-AI review и arbitration. Linked
worktrees, force cleanup, fail-open Sentinel, bypass environment variables и
лицензия делают его reference/test corpus, а не dependency.

### Sculptor — UX reference, не изоляция двадцати Workers

[Sculptor](https://github.com/imbue-ai/sculptor), MIT, аудит commit
`d9e4b2fbc0324adba37da4d7f64860fe2720e718`, хорошо показывает human UX
нескольких agents и workspaces. Agents в одном workspace делят files, worktrees
делят Git, а review/merge остаются human-operated. Его стоит использовать для
интерфейса, но он не закрывает isolation/integration contract.

### PromptWizard и ReasoningBank — полезные контрольные альтернативы

[PromptWizard](https://github.com/microsoft/PromptWizard), MIT, аудит commit
`a1d43f876ef4468b0549a3ceff8bd691b80cd667`, подтверждает prompt
mutation/critique с train/test datasets, но его API-oriented implementation и
более узкий feedback contract не меняют выбор GEPA.

[ReasoningBank implementation](https://github.com/thakshak/ReasoningBank), MIT,
аудит commit `0669c7e8697100b1779d284834f8562248db2d2a`, показывает trajectory
self-judging, distillation и vector retrieval. Слабые provenance/promotion gates
и append-only self-judged lessons делают его хорошим negative fixture для
Policy Memory, но не authority.

## 9. Упорядоченный backlog закрытия решений

Порядок учитывает зависимости: нельзя честно benchmark-ить routing до рабочего
Host Adapter, а publication policy — до выбранной workspace boundary.

1. **Workspace compatibility spike:** Ephemeral Sandbox против обязательного
   контракта Run Baseline → private workspace → immutable Change Artifact →
   single-writer Integration Queue.
2. **Execution Safety Envelope:** hostile probes Luna и Flash, затем явное
   продуктовое обещание и ADR.
3. **Host Adapter proof:** точные модели, subscription/billing, reasoning,
   sandbox, skills activation и receipts.
4. **Durable lifecycle:** embedded Rust journal + MCP task negotiation для
   Delegate Opus; timeout выбирать после наблюдаемого async пути.
5. **Planner Topology:** Sol-only против adaptive challengers и always-on
   council на frozen downstream evaluation.
6. **Worker/Critic benchmark:** Luna↔Flash в обеих ролях, затем initial
   cost-aware routing policy.
7. **Product compaction:** Evidence Digest в MVP; host compactor только после
   подтверждённого Codex hook.
8. **Publication policy и calibrated thresholds:** принимать на данных первых
   end-to-end runs, а не заранее.

## 10. Итог ревизии

- **Потерянных принятых решений не обнаружено:** все 13 ADR имеют мотивацию и
  ожидаемый результат.
- **Повторно открывать принципы не требуется:** Sol authority, bounded GEPA,
  reversible memory, thin Rust kernel, Skill Capsules и Mandatory Planning Gate
  имеют сильную внешнюю опору.
- **Шесть решений требуют не нового brainstorming, а нашей проверки:** границу
  Worker Orchestration/Delegate Opus, policy granularity, one brief, Peer
  Critic, recurring patterns и Task Families нельзя подтвердить чужими
  репозиториями.
- **Главные незакрытые риски находятся ниже уровня красивой архитектуры:**
  реальная subscription compatibility Luna/Flash, sandbox properties,
  crash/disconnect recovery и end-to-end economics.
- **Open source уже изменил один следующий шаг:** workspace layer нельзя
  начинать с собственного Rust-кода до Ephemeral Sandbox compatibility spike.
- **Open source не заменяет product authority:** проекты можно брать как код,
  adapters, алгоритмы, contracts и fixtures только после проверки лицензии,
  failure semantics, совместимости и полной стоимости.

## 11. Связанные документы

- [ADR index](../adr/README.md)
- [Evolutionary planning and execution slicing](evolutionary-planning-and-slicing.md)
- [Parallel Worker workspaces and automated integration](parallel-worker-workspaces-and-integration.md)
- [Portable skill delivery for fresh Workers](skill-portability-and-reuse.md)
- [Worker execution guardrails](worker-execution-guardrails.md)
- [Heterogeneous Worker portfolios and recoverable tool-output compression](heterogeneous-worker-fusion-and-token-efficiency.md)
