# Agent-native engineering foundation

**Root model update (2026-09-05):** [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

**Статус:** нормативный фундамент будущего Worker Orchestration
**Дата среза:** 2026-08-09
**Область:** два связанных контура: архитектура, планирование, реализация и
проверка самого Worker Orchestration; а также agent-native анализ и обратимое
улучшение target projects, над которыми он работает. Этот документ не меняет
автоматически runtime-контракт текущего Scalens subscription bridge.

**Основной принцип:**

> Архитектура полезна, когда она уменьшает контекст, необходимый для безопасного
> изменения, и при этом сохраняет достаточно исполняемой истины, чтобы заметить
> то, чего Worker не видел.

Это не требование механически применять Clean Architecture, DDD, SOLID, TDD и
property-based testing. Это договор о том, **какую проблему** эти практики
должны решать в agent-native продукте, **как доказать их пользу** и **как не
дать будущей разработке превратить их в ceremony**.

## 1. Зачем это является фундаментом продукта

Worker Orchestration экономически выигрывает, только если fresh дешёвый Worker
получает небольшой, точный и достаточный рабочий контекст. Загрузка всего
репозитория:

- расходует context и subscription capacity;
- снижает внимание к локальным ограничениям;
- заставляет Worker повторно открывать уже принятые архитектурные решения;
- повышает вероятность случайного изменения соседнего поведения;
- делает ошибку трудно атрибутируемой плану, brief, contract или реализации.

Хорошие границы решают эту проблему только вместе с исполняемыми контрактами.
Если Worker видит маленький модуль, но не видит скрытый инвариант, контекст
дешёвый, а изменение опасное. Если ему выдают весь репозиторий «для
надёжности», граница существует только на диаграмме. Поэтому единицей работы
становится не папка и не crate, а **Context Capsule**: минимальный набор
контрактов, терминов, инвариантов, тестов и implementation evidence, достаточный
для одного Work Packet.

Ожидаемый эффект:

1. сильные модели тратят reasoning на архитектуру и точные спецификации;
2. дешёвые Workers реализуют локальные изменения без повторного планирования;
3. тесты и contracts проверяют невидимую Worker часть системы;
4. typed context requests показывают реальные слабости границ;
5. Sol улучшает границы по накопленному evidence, а не по моде;
6. Marginal Value Gate удаляет абстракции, тесты и процессы, которые перестали
   окупать свою lifecycle-цену.

Фундамент применяется симметрично, но не одинаково. Worker Orchestration
dogfood-ит эти правила на собственном control plane. Для target project он
сначала описывает фактический язык, contracts, инструменты, change patterns и
ограничения проекта, а не переносит туда наши contexts, Rust layout или набор
frameworks. Результатом может быть улучшение architecture/tests/tooling, а
может быть обоснованное `NO_CHANGE`.

## 2. Непереговорные инженерные правила

1. **Оптимизируется достаточный контекст, не минимальное число токенов.**
   Маленький Capsule, потерявший constraint, хуже большого, который привёл к
   принятому результату. Context size — diagnostic cost, а не product outcome.
2. **Контракт важнее внутреннего устройства.** Worker может менять реализацию
   внутри разрешённой поверхности, но public contract, invariant и acceptance
   gate принадлежат Sol/Rust и не ослабляются реализацией.
3. **Модульный монолит — default.** Bounded Context не означает отдельный
   service, process или crate. Физическое разделение появляется только по
   evidence независимого lifecycle, trust boundary, compilation, deployment
   или ownership.
4. **Dependency direction проходит через настоящие границы.** Domain/policy
   code не зависит от конкретного harness, storage, Git provider, sandbox или
   optimizer. Adapter знает внутренний port; внутренний policy не знает adapter.
5. **Нет interface-per-struct.** Trait/port с одной реализацией допустим, только
   если уже сейчас даёт хотя бы одно из: containment, substitution, contract
   testing, deterministic fake, context reduction или защиту от volatile
   external dependency.
6. **DDD-граница требует различия смысла.** Bounded Context создаётся, когда
   реально отличаются язык, invariants, consistency, trust, lifecycle или
   ownership. Разные каталоги сами по себе не являются контекстами.
7. **SOLID — diagnostic, а не checklist.** Его вопрос: можно ли сделать
   изменение, увидев меньше кода и не расширив blast radius? Слепое увеличение
   числа types, traits или layers считается отрицательным сигналом.
8. **Material behavior начинается с accepted intent.** Product Alignment
   фиксирует useful outcome, proposed/non-proposed behavior, plausibility,
   scenarios/states/exceptions, observable done и material unknowns до
   technical planning. Его первая acceptance surface — plain-language Decision
   Card; decision-bearing terms переводятся в observable consequence либо
   остаются Terminology Debt. Закрытый вопрос, jargon-heavy appendix, generic
   assent или красивый plan не заменяют digest-bound external Product Owner
   recognition receipt, а Alignment artifact не принимает себя. Deliberate
   accepted unknown фиксирует consequence if wrong и следующего evidence owner.
   Evidence растёт от contrast к reversible artifact и difficult-effect stop
   только по цене ошибки, без фиксированного confirmation ritual.
9. **Work Packet проверяется без автора.** До dispatch заморожены outcome,
   acceptance oracle, Context Capsule, finite budget, maximum blast radius и
   rollback/compensation, exact Worker/model/harness identity, declared
   authority и evidence provenance. Known human/product dependency закрывается
   заранее; неожиданная создаёт typed stop. Brief задаёт допустимый результат и
   constraints, а не обязательную траекторию, если порядок сам не является
   requirement или доказанной Worker-specific поддержкой.
10. **Material behavior начинается с executable acceptance и walking
    skeleton.** Implementation Worker текущего Work Packet не пишет и не
    ослабляет собственный authoritative gate. Gate может быть Sol-authored либо
    mechanically drafted отдельным actor из frozen Sol specification, но Sol
    проверяет/freeze-ит его и запускает RED до назначения implementation
    Worker. Сначала собирается минимальный end-to-end path с видимыми boundary
    fakes и consumer contracts; real modules заменяют fakes по одному при том
    же suite. Disposable feasibility spike может быть fixture-only, но не
    интегрируется и не служит promotion evidence. Product Owner принимает,
    какие promises имеют `real_required` eligibility; Sol не закрывает их fake.
11. **Property test существует только для настоящего свойства.** Он должен
   определять класс допустимых входов и наблюдаемый invariant, иметь осмысленный
   generator/shrinker и ловить хотя бы один представитель неправильной
   реализации. Tautology и дублирование production algorithm не являются
   oracle.
12. **Граница эволюционирует из friction evidence.** Один context miss или
    cross-module edit создаёт observation, не реорганизацию. Sol меняет Context
    Map только по сопоставимому повторению, с regression gate, стоимостью и
    rollback.
13. **Optimizer не проектирует архитектуру в live path.** GEPA может улучшать
    текст Context Assembly/Briefing Policy на frozen evidence. Она не создаёт
    Bounded Context, не меняет dependency rules и не принимает тесты.
14. **Архитектура должна уметь упроститься.** Неиспользуемый port, слой,
    property suite или Capsule field проходит тот же Marginal Value Gate, что и
    новый mechanism, и может быть объединён или удалён.
15. **Target project не является материалом для “AI-ready refactor”.** Любое
    его улучшение начинается с source-bound evidence и неизменного product
    promise, не блокирует текущую работу без доказанной необходимости и
    проходит обычные Plan/Gate/Critic/Sol/integration contracts.
16. **Session history — evidence, не контекст по умолчанию.** Project memory
    состоит из accepted artifacts, Sol-reviewed Closure Receipts и unresolved
    obligations. Raw transcript остаётся immutable и searchable, но попадает в
    Context Capsule только по явному provenance-bound запросу. Archive
    сохраняет историю; delete проходит полный dependency cascade.
17. **Полезный эффект — критерий результата, а не завершённость артефакта.**
    Запрошенный сайт, deploy или refactor — предложенное средство для работы
    пользователя, а не сама работа. Задача не готова к acceptance, пока её
    полезный outcome или замороженный в Brief proxy не проверен oracle;
    «артефакт сдан» и «работа сделана» — разные состояния.
18. **Корректность важнее тишины.** Операция, вернувшая успех с семантически
    неверным результатом, — дефект, даже если процесс не упал. Молчаливый
    fallback кажется надёжным, потому что не прерывает выполнение, но подменяет
    заявленный контракт неверным смыслом. Unsupported или неизвестное состояние
    остаётся видимым typed ошибкой, а не догадкой.
19. **Правила фреймворков и языка зависят от репозитория и evidence.**
    Универсальные запреты («никогда try/except», «никогда getattr», «никогда
    argparse», «никогда относительных импортов», «никогда больших файлов»,
    «никогда defensive checks») и универсальные мандаты («всегда tyro»,
    «всегда uv», «всегда FastAPI», «четыре обязательных слоя», «микросервисы
    по фреймворку», «лимит 400 строк», «новейший async framework») не являются
    политикой Scalens. Target project может требовать любое из них только
    собственным proven contract с наблюдаемой причиной, scope и проверкой;
    перенос по моде в Brief не входит.

## 3. Domain Context Map версии H1

Начальная карта описывает различия языка и authority, а не предписывает пять
services:

| Bounded Context | Владеет смыслом | Публикует наружу | Не владеет |
| --- | --- | --- | --- |
| **Planning Context** | User outcome, Plan Artifact, Slice DAG, Quality Contract и feasible Delivery Route intent | Accepted plan/slice/contracts | Worker execution, acceptance результата, effects |
| **Execution Context** | Work Packet dispatch, Shell/Cell attempt, Change Artifact capture | Immutable attempt/change evidence | Product intent, собственный acceptance, Git publication |
| **Verification Context** | Authoritative gates, Critique Artifact, Sol Adjudication и Integration eligibility | Verdicts и accepted Change Artifact identity | Изменение gate ради прохода, external effects |
| **Delivery Context** | Ordered integration, Git/PR/deploy effects, verification и compensation | Integration Epoch и Effect Receipts | Планирование, Worker policy promotion |
| **Improvement Context** | Cohorts, lessons, policy experiments, economics и expiry | Sol-promoted versioned policy | Live execution authority, acceptance своего candidate |

Между ними существует минимальный **Identity and State Kernel**: canonical
artifact IDs/digests, Run/Slice/Attempt identity, state transitions, leases,
namespaces и receipts. Он не становится общей свалкой business objects.
Контексты обмениваются published contracts; прямой доступ к внутренним store
или private types другого контекста запрещён.

Новый concept допускается в Kernel только если его stable mechanical
identity/state нужна минимум двум contexts и он не несёт product meaning. Иначе
owning context публикует contract. Slice имеет один primary business context,
но может писать перечисленные Kernel artifacts через их published mechanical
contracts; это не считается semantic write во второй business context.

Эта карта — исходная гипотеза. Sol может split/merge/rename контекст только
через Boundary Evolution Candidate из раздела 9. Логический context не обязан
совпадать с Rust crate, process, team или directory.

## 4. Ubiquitous Language как executable dependency

`CONTEXT.md` остаётся человеческим projection общего языка. Для runtime каждый
Context Manifest фиксирует `ubiquitous_language_version` и IDs используемых
терминов. Новый термин входит в public contract только вместе с:

- однозначным определением и словами, которые нельзя использовать как synonym;
- owning context;
- schema/type или artifact fields, если термин machine-visible;
- migration/compatibility note при изменении смысла;
- ссылкой на acceptance/invariant, который от различия зависит.

Переименование без изменения смысла — mechanical migration. Изменение смысла
термина создаёт новую contract version и не может быть спрятано в refactor.

## 5. Context Manifest и Context Capsule

### 5.1 Context Manifest

Каждый dispatchable slice с material behavior имеет immutable manifest:

```text
ContextManifest {
  schema_version
  domain_context_id
  ubiquitous_language_version
  owned_concepts[]
  public_contract_digests[]
  invariant_catalog_digest
  module_to_contract_and_invariant_map_digest
  allowed_dependency_contexts[]
  forbidden_dependency_surfaces[]
  authoritative_test_portfolio_digest
  architecture_fitness_policy_digest
  context_assembly_policy_version
}
```

Manifest описывает не весь context, а его contract surface для конкретного
source epoch. Изменение public contract, invariant или dependency rule меняет
digest и требует replan/rebaseline затронутых Work Packets.

### 5.2 Context Capsule

Rust собирает Capsule demand-driven из manifest и Work Packet:

```text
ContextCapsule {
  manifest_digest
  work_packet_digest
  relevant_contracts[]
  relevant_invariants[]
  excluded_surface_claims[]
  surface_coverage_digest
  authoritative_tests_or_handles[]
  allowed_module_source[]
  dependency_contract_views[]
  repository_facts[]
  skill_capsule_digests[]
  context_budget
  context_request_policy_digest
  capsule_digest
}
```

Правила сборки:

- внутренняя реализация dependency context не попадает в Capsule по default;
- public contract и invariant никогда не заменяются prose summary без source
  handle;
- каждый contract/invariant, отображённый на writable surface, либо включён для
  Worker, либо имеет explicit `gate_only | not_relevant` exclusion с Sol
  rationale и authoritative gate handle;
- full source остаётся recoverable, но не preload-ится «на всякий случай»;
- raw tests/evidence остаются canonical даже при compact view;
- Capsule immutable для Attempt; уточнение создаёт typed addendum/new digest,
  а не скрыто меняет prompt;
- budget калибруется по baseline и task family, а не задаётся универсальным
  числом;
- budget не разрешает truncation обязательного contract. Если минимально
  достаточный Capsule не помещается, Sol re-slices работу или выбирает другой
  route.

### 5.3 Typed Context Request

Worker не должен выбирать между hallucination и чтением всего repository. Он
возвращает:

```text
ContextRequest {
  attempt_id
  requested_artifact_or_surface
  blocked_objective_or_acceptance_id
  why_current_contract_is_insufficient
  smallest_requested_scope
  expected_decision = supply | rebrief | replan | retain_for_strong_actor
}
```

Rust проверяет authority/source identity и может выдать только заранее
Sol-authorized exact public contract; любой другой запрос Sol решает как
bounded addendum, rebrief/replan или stop. Каждый запрос становится Context
Friction evidence. Worker не получает blanket repository access как fallback.

`ContextRequestPolicy`, замороженная в Work Packet, обязательно задаёт:

- finite maximum requests, distinct surfaces и aggregate addendum budget,
  откалиброванные для task family/route, а не глобальное число;
- allowlist exact published contract IDs, которые Rust может materialize
  детерминированно без нового semantic решения Sol;
- cumulative union всех addenda против исходного `context_budget`, чтобы серия
  маленьких запросов не восстановила repository по частям;
- repeat/overlap detection и terminal `rebrief | replan |
  retain_for_strong_actor` при исчерпании любой границы;
- projected deterministic-supply и Sol-decision demand для Route Feasibility и
  Adjudication Capacity Records.

Запрос вне preauthorized contract allowlist никогда не исполняется Rust
автоматически. Новый Sol-approved addendum меняет Capsule digest; он не меняет
source authority или writable surface.

## 6. Product Alignment → executable contract → implementation

PRD задаёт устойчивые product promises, но один конкретный run начинается с
accepted Product Alignment. Его Intent Demonstration связывает для кого и
зачем существует результат, что система предлагает/не предлагает, почему
end-to-end цепочка правдоподобна, как ведёт себя в representative scenarios и
что наблюдаемо означает done. До technical detail Sol показывает
plain-language Decision Card и закрывает relevant Terminology Debt переводом в
behavior/cost/constraint/scenario. Только после Product Owner correction,
recognizable scenario/consequence choice, response to observed reversible
artifact или deliberate accepted unknown, внешнего receipt и immutable digest
Sol создаёт Plan Artifact и Quality Contract. Это recognition, а не экзамен на
терминологию.

Планирование переводит accepted requirement не сразу в код, а в самый дешёвый
достаточный вид проверки:

| Requirement shape | Основной executable contract | Пример для orchestration |
| --- | --- | --- |
| Один конкретный observable case | Example/acceptance test | conflict блокирует dispatch |
| Взаимодействие двух ports | Consumer-owned contract/conformance test | каждый Host Adapter одинаково трактует unsupported field |
| Истинно для множества входов | Property-based test | replay event log не создаёт второй effect |
| Последовательность состояний | Model/state-machine property | authority lease никогда не принадлежит двум Sol Epochs |
| Boundary/dependency rule | Architecture fitness test | Planning Context не импортирует concrete Host Adapter |
| External consequence | Idempotency/compensation scenario | repeated deploy key даёт один target, compensation проверяется |
| Субъективный product/design outcome | Frozen Sol-owned rubric + evidence | user-readable plan не придумывает product intent |

Один requirement может требовать несколько contracts, но test count не
является целью. Coverage привязан не к свободно нарезанным Requirement IDs, а
к acceptance criteria уже замороженного Quality Contract. Каждый link несёт
evidence class и discriminator: RED receipt, conformance/negative case,
property defect record либо обоснование frozen rubric. Rubric не является
бесплатным fallback: Sol фиксирует, почему criterion нельзя решить
детерминированно, и его review demand входит в Route Feasibility/Adjudication
Capacity. Traceability хранит:

```text
Quality Contract acceptance ID -> requirement/invariant -> evidence class/test
-> Work Packet -> Change Artifact -> validation result -> Outcome Record
```

Quality Contract выводится из versioned Sol-owned Product Quality Baseline.
Изменение baseline, которое удаляет/ослабляет prior guarantee, не запрещено
навсегда — product scope может честно измениться, — но требует typed
`ProductBaselineRelaxation` с motivation, user/Sol authority, affected criteria
и expected result. Оно разрывает economic comparability: затронутые Mechanism
Value Records получают `UNKNOWN` и не поддерживают policy promotion, пока новый
baseline не принят как отдельный product cohort.

До Worker dispatch Sol также доказывает **author-independent acceptance**. Один
Work Packet содержит не только objective и tests, но минимум шесть граней
автономного задания и три системные привязки:

| Грань | Что она предотвращает |
| --- | --- |
| Outcome и success | Worker производит activity вместо нужного результата |
| Acceptance oracle | Автор постановки становится обязательным ручным bottleneck |
| Context Capsule | Worker угадывает скрытый contract или читает весь repository |
| Finite budget | Неограниченный retry, token burn и ожидание человека |
| Maximum blast radius | Локальная задача получает непредсказуемую поверхность изменения |
| Rollback/compensation | Failure оставляет unknown state или необратимый effect |
| Declared Worker authority | Worker угадывает, какие операции и effects ему разрешены |
| Exact model/harness identity | Evidence от одного release ошибочно переносится на другой route |
| Evidence provenance | Красивый self-report подменяет источник, command, gate или artifact identity |

Known human/product decision означает, что Packet ещё не готов. Unexpected
decision останавливает Attempt и возвращается Sol/Product Owner через typed
artifact. Нельзя держать Worker в фоне до ответа и считать этот период
автономным исполнением.

Material implementation начинается с Sol-owned RED либо с legitimate GREEN
characterization baseline для refactor. RED обязан падать по ожидаемой причине,
а implementation Worker текущего Packet не может author gate. Canonical
`GateBundle` фиксирует `gate_provenance = sol_authored |
independently_drafted_sol_verified`, author identity, gate/evaluator bytes,
helpers, fixtures, snapshots, runner/build configuration, environment, seed/
generator bounds и baseline read-set closure. Final validation выполняется в
Sol-owned validation workspace из frozen source epoch плюс только разрешённые
Change Artifact paths; Worker Workspace не является gate authority.

После GREEN Worker может рефакторить внутри Work Packet, пока contracts и
fitness checks остаются зелёными. Gate defect исправляет только Sol отдельным
non-weakening versioned решением. ADR/foundation, accepted Context Map/
Manifests, active policy и GateBundle всегда находятся вне Worker writable
surface, а не зависят от per-packet внимательности.

## 7. Property-based testing без театра

### 7.1 Когда применять

Property-based test предпочтителен, когда requirement выражает algebraic,
ordering, idempotency, isolation, round-trip, monotonicity, conservation или
state-transition invariant и meaningful inputs можно генерировать дешевле, чем
перечислять cases.

Первые high-value свойства Worker Orchestration:

- journal replay эквивалентен uninterrupted execution по terminal state;
- один idempotency key не создаёт два Attempt/effect;
- Orchestrator Authority Lease эксклюзивен при любых допустимых interleavings;
- независимые slices не получают overlapping write ownership;
- adapter substitution сохраняет typed common-subset semantics;
- logical Evidence digest переживает разрешённый storage transform;
- Context Capsule bytes/digest не меняются внутри Attempt;
- RTK compact view всегда возвращает exact raw evidence по handle;
- compensation приводит target к заявленному operational state, не притворяясь
  стиранием истории;
- никакая последовательность Worker/Critic/optimizer events не может
  самостоятельно promote policy или accept Change Artifact.

### 7.2 Quality contract самого property suite

Каждое authoritative property фиксирует:

- human-readable invariant и источник requirement;
- valid input domain и явно исключённые cases;
- generator distribution и shrink strategy;
- oracle, не вычисленный тем же production algorithm;
- deterministic seed/replay format;
- evaluator-bound generator/seed-set version, bounded runtime и maximum
  generated cases;
- `interesting_event_classes[]` и observed hit counts; непосещённый required
  class оставляет property diagnostic до калиброванного evidence;
- `nondeterminism_class = deterministic | seeded_concurrent |
  environment_dependent`, Sol-owned flake/quarantine policy и полный журнал
  повторных запусков;
- минимальный persisted counterexample;
- representative defect hypothesis и seeded bad implementation либо selective
  mutation result, frozen до GREEN и созданный Sol, другим provider/actor либо
  заранее настроенным deterministic mutator — не implementation Worker после
  просмотра результата;
- oracle dependency receipt: expected result не импортирует private production
  implementation, кроме declared public types/contracts.

Если property не может отличить хотя бы одну правдоподобную неправильную
реализацию, оно остаётся diagnostic experiment, а не release gate. Fuzzing,
model checking и mutation testing могут дополнять property suite, но не
запускаются всегда: их marginal defect yield сравнивается с compute,
maintenance и triage cost.

Первое падение authoritative property блокирует acceptance. Повторный запуск
служит diagnosis и не превращает failure в GREEN. Quarantine требует
versioned Sol Gate-Defect decision; quarantined test не покрывает обязательный
criterion. Shrunken counterexample становится canonical только после replay;
иначе сохраняется исходный воспроизводимый case. Generated sequence model для
remote effect сначала работает над deterministic fake/model, а небольшой
реальный conformance набор проверяет test target — property runner не создаёт
неограниченные внешние effects.

### 7.3 Когда не применять

Не нужен property test, если requirement — один exact example, generator
искусственнее domain, oracle повторяет production code, failure невозможно
объяснить или bounded example test ловит тот же defect дешевле. Пять понятных
unit tests лучше тысячи бессмысленных generated cases.

## 8. Architecture fitness вместо архитектурного ревью по памяти

Каждый Slice Completion запускает применимые deterministic checks:

- forbidden dependency/import direction;
- public contract/schema compatibility;
- Context Manifest/Capsule digest consistency;
- Work Packet ownership и cross-context edit allowlist;
- invariant-to-test traceability;
- coverage каждого invariant/contract, mapped на writable module, внутри
  Context Capsule либо explicit gate-only exclusion;
- adapter conformance для затронутого port;
- отсутствие прямого доступа к private store другого context;
- отсутствие Worker edits в authoritative gates;
- неизменность полного GateBundle/read-set closure, always-forbidden
  architecture/policy surfaces и final validation вне Worker Workspace;
- property evaluator identity, event-class hits, negative-fixture provenance и
  replayable counterexample;
- size/churn/compile/context diagnostics без автоматического pass/fail по одному
  числу.

Результат — **Architecture Fitness Record**, связанный с source epoch и Change
Artifact. Для нового rule Sol сначала показывает реальный forbidden behavior и
пишет отрицательную fixture. Regex по folder names без semantic violation не
становится архитектурной политикой.

## 9. Эволюция границ из реальной работы

Rust и Sol сохраняют **Context Friction Record**, когда наблюдается:

- обязательный Context Request;
- out-of-bound read, который действительно понадобился для acceptance;
- неясный или противоречивый public contract;
- unexpected cross-context edit;
- missing invariant/test blind spot;
- повторное дублирование context в нескольких Capsules;
- чрезмерный Capsule, большая часть которого не использовалась;
- abstraction/trait, создающий API churn, compile или maintenance без
  наблюдаемой изоляции.

Одиночная запись ничего не перестраивает. Batch Learning/Economics Review
группирует сопоставимые записи и может создать:

```text
BoundaryEvolutionCandidate {
  affected_contexts
  recurring_evidence[]
  hypothesized_root_cause
  proposed_contract_or_boundary_delta
  expected_context_and_reliability_change
  migration_and_compatibility_cost
  test_and_fitness_delta
  counterexample
  holdout_or_shadow_scope
  rollback
  Sol_decision
}
```

Sol применяет тот же Marginal Value Gate, что и к другим optional mechanisms.
Кандидат принимается, только если при одном Quality Contract уменьшает
unplanned retrieval/rework/defects или делает изменение безопаснее дешевле
полной цены новых abstractions, migrations, compile time и maintenance.
`UNKNOWN` заканчивается конечным решением; полезная граница может быть усилена,
бесполезная — объединена или удалена.

GEPA разрешено оптимизировать `ContextAssemblyPolicy` и wording Context
Request/Brief на frozen train/holdout evidence. Ее output — Policy Candidate,
не Domain Context Map. Split/merge context, изменение contract и acceptance
остаются решениями Sol.

Context size не входит в reward GEPA. Он может быть только tie-breaker после
`dominates`-equivalence по frozen Quality Contract, closed/deterministic
outcomes и всем declared relevant cost dimensions. Holdout включает negative
Capsule cases с пропущенными constraints и поздние escaped-defect links; gates,
по которым assembly обучался, не считаются достаточным independent evaluator.

## 10. Два контура Agent-Native Leverage Audit

Для самого control plane и для target project Rust/Sol создают versioned
**Agent-Native Project Baseline**. Это не readiness score, а отдельные evidence
vectors:

- sufficient context и скрытые constraints;
- executable truth и defect-discriminating gates;
- change surface, dependencies, conflicts и rework;
- agent execution ergonomics: deterministic/non-interactive setup, structured
  evidence, exact tools/skills;
- containment, delivery, compensation и recovery;
- avoidable human interruption отдельно от настоящих product decisions;
- attributable recurring failures, counterevidence и policy age.

Baseline содержит Audit Scope Manifest: trigger, sampled task families/source
surfaces, exclusions, unknowns, selection method и stale condition. Он
проецирует facts, уже необходимые Planning/dispatch, а не запускает второй
whole-repository scan. На новом source epoch deterministic change-surface
receipt либо подтверждает coverage, либо добавляет bounded delta только в
затронутые dimensions.

Baseline может создать **Leverage Candidate**: какую observed проблему решаем,
какое свойство агента даёт усиление, можно ли upstream mechanism `reuse | adapt
| build_thin | not_applicable`, что должно улучшиться downstream, сколько стоит
весь lifecycle, как проверить causal гипотезу и как удалить изменение. Это
отдельно от lifecycle verdict `KEEP | NARROW | MERGE | REMOVE | DEFER | REJECT`.
Если ни один candidate не обоснован, весь bounded Portfolio получает
evidence-backed `NO_CHANGE` с inspected scope, unknowns и reopen condition.

Audit переиспользует Planning Evaluation, Context/Safety Friction, Harness
Degradation, Critique/Adjudication, Integration/Effect и Cost/Outcome evidence
по immutable identities; он не создаёт второй event store. Структурное
изменение target project не получает специальной authority: это обычный
material slice с independent GateBundle, heterogeneous Critic и Sol verdict.

Первичный bounded audit запускается при onboarding/source epoch или material
drift только на declared scope. Обычные runs переиспользуют valid baseline и
дописывают delta, чтобы полезный аудит не превратился в постоянный repository-
wide tax.

Нормативная методика, карта agent strengths/human impedance и статус уже
обсуждённых frameworks находятся в [Agent-native leverage audit](../research/agent-native-leverage-audit-2026-08-08.md).

## 11. Экономика agent-native архитектуры

Context reduction само по себе — proxy. Для boundary/contract/property suite
Mechanism Value Record сравнивает:

- accepted result и escaped defects при одном Quality Contract;
- first-pass acceptance, rework и Sol review/search time;
- preload + requested context, retrieval latency и failed attempts;
- files/contracts unexpectedly touched;
- Worker clarification и Context Requests;
- abstraction/API churn, compile/test time и migration cost;
- test maintenance, flaky triage и mutation/counterexample yield;
- amortized cost поддержки Context Map, manifests и generators;
- archive/redaction/retention cost Context Capsule payload и context telemetry.

Граница приносит **Architecture Return**, если доказанно уменьшает total change
surface или повышает reliability сильнее полной lifecycle-цены. Маленький
Capsule с худшим outcome проигрывает. Большой Capsule может быть правильным для
редкой cross-cutting migration. Один scalar «tokens saved» не используется.

## 12. Как фундамент встраивается в MVP, а не откладывается

Отдельного горизонтального этапа «сначала построить Clean Architecture» нет.
Каждый vertical slice доказывает ровно нужную часть:

| Slice | Agent-native contract |
| --- | --- |
| **H00** | Current Scalens subscription job получает durable identity/liveness/reconnect before the larger runtime depends on its planning/challenge evidence |
| **S00** | Project/Workstream/Session boundaries, typed native adapters, closure/selective-memory contract and archive/delete state properties keep 60 sessions usable without transcript preload |
| **S01** | Accepted Product Alignment/Intent Demonstration с plain-language Decision Card, Terminology Debt, proportional evidence rung и external recognition receipt; author-independent planning gate, provisional Domain Context Map и первый bounded `control_plane` Agent-Native Project Baseline; freeze только реально потребляемых Planning + Identity/State Kernel contracts/properties — без Manifest/Capsule будущих contexts |
| **S02** | Pre-dispatch fixture Baseline/Audit Scope/validity receipt, первый real Execution Manifest/Context Capsule, negative insufficient-Capsule fixture, consumer-owned HostAdapter/ExecutionCell contracts, disposable target audit с over-engineered/`NO_CHANGE` cases и RED→GREEN |
| **S03** | Pre-dispatch первый real `target_project` Baseline/Audit Scope/validity receipt, Cross-provider substitution/conformance и Leverage Portfolio; Critic видит contracts, не весь Builder workspace |
| **S04** | Generated interleavings, ownership и Integration Epoch state properties |
| **S05** | Git idempotency, stale-ref и compensation sequence properties |
| **S06** | Exact-target deploy/compensation state properties |
| **S07** | Skill/Context Capsule immutability, RTK raw-recovery properties и explicit RTK/Ponytail/Graphify Leverage Candidates вместо global framework install |
| **S08** | Evidence namespace, provenance, policy-authority и lifecycle properties |
| **S09** | Laboratory isolation, holdout immutability и no-self-promotion properties |
| **S10** | Context friction, boundary health, property-test yield, Architecture Return и хотя бы один terminal dual-scope Leverage Candidate decision |

Так фундамент растёт вместе с работающим продуктом. Ни один slice не создаёт
crate/layer «на будущее» без текущего contract consumer и executable evidence.

## 13. Механизм, не позволяющий забыть принципы

Будущая разработка сохраняет этот фундамент через несколько независимых
контуров:

1. `AGENTS.md` отправляет architecture/Worker-Orchestration изменения сюда до
   редактирования.
2. Первый target source epoch получает scoped Agent-Native Project Baseline;
   Work Packet требует его validity receipt, Context Manifest, contracts,
   invariants, dependency allowlist и context budget, но не обязан реализовывать
   каждый audit candidate.
3. Planning Gate не dispatch-ит material slice без accepted Product Alignment,
   plain-language Decision Card, closed relevant Terminology Debt, external
   Product Owner recognition receipt, proportional evidence rung,
   author-independent acceptance oracle, exact identity/authority/provenance,
   bounded blast radius/compensation и requirement-to-test links.
4. Worker получает immutable Context Capsule и typed request path, а не право
   молча расширить контекст.
5. Slice Completion требует GateBundle, Architecture Fitness и Context Friction
   records; final validation идёт вне Worker Workspace.
6. Peer Critic проверяет behavior и boundary breaches; Sol проверяет и работу,
   и качество критики.
7. S10/Economics Review оценивает Architecture Return и может удалить ceremony.
8. Opus/другая heterogeneous strong model периодически challenge-ит foundation
   по observed failure signal или bounded control sample; она не принимает
   собственное замечание.
9. Изменение этого документа или ADR-0029–0032 требует явного motivation,
   expected outcome, migration impact и Sol adjudication.

## 14. Антикаргокультный review checklist

Перед принятием архитектурного изменения Sol отвечает evidence-backed:

1. Какой accepted user outcome и Product Alignment digest защищает изменение?
2. Может ли Product Owner распознать этот outcome и consequence без знания
   decision-bearing technical terms, и какое cheapest-sufficient evidence это
   доказывает?
3. Может ли result быть проверен без автора Brief, и где его finite budget,
   blast radius и rollback/compensation?
4. Какой конкретный safe change требует слишком много context или сейчас
   ненадёжен?
5. Какое различие языка, invariant, trust, volatility или ownership оправдывает
   границу?
6. Какой public contract позволит Worker не видеть внутреннюю реализацию?
7. Какой executable gate обнаружит ошибку в невидимой части?
8. Почему trait/layer/context дешевле concrete local code?
9. Как будет проверено, что test/property действительно ловит defect class?
10. Какие compile, migration, API, prompt и maintenance costs добавятся?
11. Как вернуть изменение назад или объединить границу, если evidence не
   подтвердится?
12. Какой downstream accepted outcome должен улучшиться и когда experiment
   обязан закончиться?

Если ответы сводятся к «так принято в Clean Architecture», изменение не
готово. Если concrete implementation внутри одного context даёт тот же
accepted outcome дешевле и не увеличивает future change surface, выбирается
она.

## 15. Связанные решения

- [ADR-0029: bounded agent context](../adr/0029-design-for-bounded-agent-context.md)
- [ADR-0030: executable requirement contracts](../adr/0030-translate-requirements-into-executable-contracts.md)
- [ADR-0031: evidence-governed boundary evolution](../adr/0031-evolve-boundaries-from-context-friction.md)
- [ADR-0032: dual-scope agent-native leverage](../adr/0032-apply-agent-native-leverage-to-target-projects.md)
- [Opus challenge and Sol adjudication of this foundation](../research/agent-native-foundation-opus-challenge-2026-08-08.md)
- [Agent-native leverage audit](../research/agent-native-leverage-audit-2026-08-08.md)
- [Worker Orchestration technical specification](worker-orchestration-technical-spec.md)
- [Agent-executable build plan](worker-orchestration-executable-plan.md)
- [Product specification](../product/worker-orchestration-product-spec.md)
- [Accepted Product Alignment](../product/worker-orchestration-product-alignment.md)
- [Intent Amendment 0001: plain-language decisions](../product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md)
- [Source synthesis: Product Alignment and autonomous execution](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md)
- [Product Alignment Opus challenge and Sol adjudication](../research/product-alignment-opus-challenge-2026-08-08.md)
