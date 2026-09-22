# Worker Orchestration — техническая архитектура, спецификация и evidence-based MVP roadmap

> Уточнение текущего среза, 2026-09-09: текст ниже сохраняет принятый v4
> и его дорожную карту. Текущая реализация описана в [волне Scalens](../product/scalens-wave-20260909.md)
> и [операторском handoff](../../continue.md): runtime уже Rust, Opus/high
> основной Worker, xhigh — для сложных и значимых задач. Peer review выбирается
> под конкретную угрозу; доказательство окупаемости не является условием обычного
> делегирования. Старые формулировки о TypeScript, составе Workers и обязательной
> критике не задают действующий маршрут. Bounded durable jobs реализованы;
> это не объявляет завершёнными широкий H00, Session Manager или H1.

**Root model update (2026-09-05):** [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

**Статус:** согласованная архитектурная основа accepted v4; Session Command
Center Preview и bounded P00 proof components реализованы, H1 production
implementation остаётся planning-only
**Дата среза:** 2026-08-24
**Область:** будущий отдельный продукт Worker Orchestration. Текущий Scalens subscription bridge остаётся самостоятельным Rust/MCP-модулем и не получает описанную здесь Git- или Worker-authority автоматически.

**Основной читатель:** Sol и implementation-агенты, которым нужно построить
продукт без повторного принятия уже согласованных архитектурных решений.
**Обязательная предпосылка:** прочитать
[Product Alignment](../product/worker-orchestration-product-alignment.md) и
[agent-native engineering foundation](agent-native-engineering-foundation.md),
который определяет смысл boundaries, Context Capsules и executable contracts.
**Действие после чтения:** bounded P00 можно поддерживать или повторять только
по текущему handoff и точному Work Packet. Для H1 до отдельного окончания
planning-only phase разрешено только проверять и уточнять спецификацию; после
разрешения выбрать один незаблокированный vertical slice из
[исполняемого плана](worker-orchestration-executable-plan.md), получить его
точные inputs/outputs/gates и реализовать, не расширяя authority или scope.

## 1. Техническое решение в одном абзаце

Worker Orchestration строится как один тонкий Rust control plane с Sol в роли
единственного planner, adjudicator, integrator и policy authority. До planning
Sol сдаёт Product Intent Snapshot с useful outcome, actions/non-actions,
plain-language Decision Card, plausibility chain, scenarios/states/exceptions,
observable done и Understanding/Terminology Debt; затем открыто спрашивает, что
забыл, и показывает один consequential disconfirmation. Technical detail
остаётся secondary view. Product Owner исправляет, выбирает recognizable
scenario/consequence, реагирует на reversible artifact или принимает unknown
вместе с `consequence_if_wrong` и следующим evidence owner; Rust связывает
accepted Product Alignment digest и внешний recognition receipt с run.
Пользователь работает через полноценное local application: Rust-owned Session
Registry нормализует `Project → Workstream/Intent → Run → Session →
Job/Artifact`, attention, lineage, execution/preservation lifecycle, selective
project memory и безопасный archive/delete поверх ACP, Codex app-server,
OpenCode и bounded parser adapters. Command/Supervisor session может наблюдать
и запускать children, но действует только под exclusive Sol lease.
Sol принимает один immutable Plan Artifact; для material work он может сравнить небольшой
portfolio полных resource-aware delivery routes для уже принятого плана, после
чего Rust отбрасывает неисполнимые варианты. Выбранный plan превращается в
вертикальные Execution Slices и запускает выбранные E0 exact routes через сменные
subscription-only Host Adapters в приватных Worker Workspaces, собирает
канонические evidence и deterministic tests, заказывает дешёвую
cross-provider-критику, а затем возвращает работу и критику Sol для приёмки.
Один versioned Domain Context Map и per-slice Context Manifest превращают
план в immutable Context Capsule: Worker видит contracts, invariants, tests и
код текущей поверхности, а недостающий context запрашивает typed, не читая весь
repository. Accepted requirements до реализации переводятся в cheapest-
sufficient example, contract, property/state-machine, architecture-fitness или
effect tests; Clean Architecture/DDD/SOLID используются только там, где
уменьшают достаточный context или observable blast radius.
Тот же принцип действует на target projects: source-epoch Agent-Native Project
Baseline описывает context, executable truth, change surface, tooling,
containment, human interruption и recurring failures без readiness score, а
Sol превращает только подтверждённые возможности в reversible Leverage
Candidates. Upstream strategy `reuse | adapt | build_thin | not_applicable`
не смешивается с lifecycle verdict `keep | narrow | merge | remove | defer |
reject`; `no_change` относится ко всему bounded Portfolio.
Для каждого запуска Sol также компилирует typed Harness Invocation Plan: Rust
проверяет его против доказанных возможностей exact harness release, а адаптер
использует только разрешённые native commands, skills, tools, session и context
mechanisms и возвращает фактически исполненную конфигурацию.
Agent Shell с subscription transport отделён от credential-free Execution Cell,
где выполняются brokered file/build/test operations.
Принятые изменения проходят через single-writer Integration Queue и default-on
Git Autopilot, который умеет commit/push/PR/merge и только доказуемо
компенсируемый preview/deploy. Каждый шаг journaled, reconnectable и либо обратим напрямую, либо имеет
заранее записанную compensation operation. Обучение меняет versioned planning,
briefing, critic и routing policies, но не Rust-инварианты; Python GEPA работает
только как bounded offline laboratory и не может активировать собственный
результат. Local-first Evidence Archive хранит evidence в явном
tenant/project/policy namespace и уже имеет export/delete/storage seams для
будущей team версии. Любой optional mechanism проходит Marginal Value Gate:
полный lifecycle cost сравнивается с downstream accepted outcome после
неизменяемого Quality Contract, поэтому экономия не может купить худшее
качество, а лишнее «качество ради качества» не становится вечной ceremony.

До широкого H1 отдельный P00 использует текущий Scalens substrate, чтобы доказать
один real path от Git/source snapshot и двух reverse brief до checked local
commit и Closure. Он не засчитывает H00/S00–S10. Внутри любого route роли
относительны: Sol остаётся единственным root/final authority, а bounded
coordinator может создавать children только внутри frozen parent packet.
Глубина и progressive context relay являются измеряемыми полями существующих
Route/Packet/Capsule/Request/Attempt/Value records, а не новым сервисом.

### 1.1 Текущий Scalens H0 — bootstrap-контракты, не H1 runtime

До H1 текущий Scalens реализует локальный provider-neutral precursor. Чтобы не
смешивать два разных контракта, компактный schema-v1 input текущего Rust
Brief compiler здесь называется
**CurrentOrchBriefInputV1**; прежнее
имя «Work Packet» в current-Scalens коде не означает нормативный H1 `WorkPacket`
из §6. `CurrentOrchBriefInputV1` может содержать optional
`boundary_contracts[]` только с `contract_id`, отношением `consumes | provides
| changes`, точным evidence handle и индексом Sol-frozen consumer oracle.
Поле отсутствует у internal change; каждую переданную boundary обязан точно
отобразить UnderstandingReceipt.

Текущий enforceable цикл использует три bootstrap artifacts:

- **LessonSelectionReceipt v3** связывает normalized deployment/owner/project/
  policy namespace, task family и exact provider/model/harness release/
  reasoning/agent-mode/runtime-host route request со `status: ready | blocked`,
  полным ordered `applicable` list, selected IDs/versions/evidence handles,
  exclusions, optional blocking reason, bounded-mechanism flags,
  `request_digest` и digest всего receipt. В текущем runtime каждый применимый lesson
  остаётся в coverage. При `ready` выбраны все `instruction_required`, а
  `machine_covered` проверены отдельно; prose совпадает с receipt байт-в-байт.
  Больше трёх instruction lessons или 4096 байт канонического JSON их массива
  дают `status: blocked`, пустые selected/prose и `lesson_capacity_conflict`
  либо `lesson_context_budget_conflict`; silent `cap` exclusion запрещён.
  Текущий selector выдаёт schema 3 с coverage; исторические receipts
  остаются читаемыми без переписывания runtime history.
- **PreparationBlocked** связывает source input ID/digest, blocked
  LessonSelectionReceipt, exact route identity и route-manifest digest. Он
  создаётся до Brief/AttemptReceipt, печатается CLI и завершает `prepare` кодом
  3; это не Worker attempt и не ledger event.
- **PreparedDelegation** связывает resolved input, полный selection receipt,
  compiled `orch-brief-v2`, exact route/manifest identity, SHA-256 фактических
  staged `SKILL.md` bytes и, для execution, digest принятого
  UnderstandingReceipt. Изменение любого компонента меняет
  `prepared_delegation_digest`.

`prepare` сам выполняет selector и compiler и требует exact
`runtime_host_route_id`; missing/corrupt ledger, skill root, route или malformed
compiled invocation plan завершаются typed `CycleError` до dispatch. `settle`
принимает только соответствующие PreparedDelegation, AttemptReceipt и
Sol-authored event, записывает accepted/rejected/zero-delivery attempts и
идемпотентно принимает точный replay. Один PreparedDelegation может закрыть
только одну уникальную попытку; rework/fallback требует fresh selector,
prepare и session. Wrapper не предоставляет activation/deactivation.

Во время `settle` bootstrap event получает `lesson_application` с exact
selection digest и lesson ID/version, выведенными только из проверенного
PreparedDelegation. Direct `record` отвергает caller-supplied attribution.
Historical events без `lesson_application` читаются, но evaluator не использует
их как causal evidence конкретного lesson. `evaluate-lessons` читает exact
registry/ledger scope и возвращает non-mutating `keep | narrow | retire |
guard_candidate`; stale lesson не может получить guard recommendation.

Три lessons — временная H0 вместимость Brief, а не основание отбросить
четвёртое известное правило. Все применимые trials учитываются; лимиты три и
4096 canonical JSON bytes относятся только к `instruction_required`,
`machine_covered` бюджет не расходуют. Превышение блокирует packet. S08 вводит Sol-frozen
`lesson_context_budget_bytes` только для optional experimental improvements.
Mandatory guards и validated ordinary rules находятся вне `N`. Если их
невозможно совместить, selector возвращает typed block и предлагает merge,
scope narrowing или packet split. Receipt фиксирует budget и причину каждого
include/exclude; динамическое `N` никогда не ослабляет обязательное покрытие.

Authority H0 — честная **single-user host/skill authority**. Registry status
`active` означает только selection-eligible bounded Candidate Lesson trial, а
не Validated Lesson, Active Policy, routing promotion или GEPA. Legacy
unnamespaced events остаются отдельным historical cohort. При будущем E8/S08
import сохраняет исходные record/receipt digests, namespaces и
`bootstrap_external` provenance; policy с live evidence dependency сначала
retire/rollback, затем evidence удаляется. Project deletion retire-ит его H0
policy. Cutover обязан одной атомарной миграцией выключить H0 activation в тот
же момент, когда Rust Sol lease + `AccessContext` получают authority: два live
policy authorities являются дефектом. Второй ledger, подписи «от имени Sol» и
отдельный learning service для этого не создаются.

## 2. Обоснование архитектуры

Экономическая гипотеза продукта не состоит в том, что дешёвая модель сама по
себе заменяет сильную. Ценность возникает из разделения работы:

- дорогие heterogeneous planners снимают архитектурную и продуктовую
  неопределённость там, где это окупается;
- Sol превращает решение в minimum-sufficient спецификацию с учётом конкретных
  Worker capabilities;
- дешёвые cross-provider Workers выполняют, собирают факты и проверяют друг
  друга;
- deterministic Rust выполняет механические проверки, изоляцию, Git, durable
  state и evidence plumbing;
- Sol принимает код, оценивает критику и решает, чему действительно учиться;
- Sol выбирает не только prompt и модель, но и доказанный способ использования
  exact execution harness;
- GEPA ищет лучшие текстовые policies на накопленных trace, но не попадает в
  live authority path.

Такой разрез использует сильные стороны моделей, а слабости превращает в
измеримый сигнал. Он также не привязывает продукт к сегодняшним названиям Luna
и Flash: новая модель добавляется через adapter и новый evidence cohort, а не
через переписывание orchestration logic.

## 3. Goals, non-goals и неизменяемые инварианты

### 3.1 Goals

1. Превращать даже неполный пользовательский запрос сначала в осознанно
   принятый Product Alignment с Sol-authored plain-language Decision Card,
   закрытым relevant Terminology Debt, Intent Demonstration, proportional
   comprehension evidence и open disconfirmation, затем в один Sol-approved
   worker-aware plan до реализации.
2. Давать каждому Worker одно непротиворечивое задание, выполнимое без
   повторного изобретения архитектуры.
3. Выполнять несколько Worker runs параллельно без общего writable source,
   `.git`, credentials, ports, databases или mutable caches.
4. Проверять каждую material работу тестами, дешёвой критикой другого provider
   identity и итоговой Sol adjudication.
5. Доставлять принятый результат без Git-babysitting пользователя, включая
   configured remote publication и только effects с доказанной compensation.
6. Повышать accepted value при non-dominated total lifecycle cost на
   сопоставимых данных, не превращая
   единичную ошибку в правило.
7. Переживать disconnect, restart и долгий model call без потери task identity,
   progress или результата.
8. Применять agent-native leverage не только к control plane, но и к target
   projects: находить high-impact improvements, переиспользовать зрелые
   механизмы раньше собственного кода и сохранять `NO_CHANGE` как допустимый
   evidence-backed результат.
9. Повышать эффективность точной связки model × harness, используя native
   capabilities только когда они доказуемо улучшают accepted outcome/cost
   vector.
10. Выбирать полный исполнимый plan/topology с учётом quota, machine resources,
   validation, integration, failure и effect cost, а не оптимизировать один call.
11. Обновлять перегруженный Sol context через проверяемый handoff, не теряя
    каноническое состояние и не создавая двух orchestration authorities.
12. Делать cost efficiency системной: каждый optional mechanism обязан
    доказать marginal accepted value выше полного marginal lifecycle cost при
    неизменных Quality Contract и safety floors.
13. Начать с local single-user project-scoped Evidence Archive, но использовать
    namespace и storage contracts, которые допускают export/delete,
    encryption, новые backends и team tenancy без смены artifact semantics.
14. Делать codebase пригодной для fresh Workers: собирать minimum-sufficient
    Context Capsules, проверять невидимые constraints executable contracts и
    улучшать boundaries по Context Friction evidence, а не по ceremony.
15. Давать одному local user полноценный project/session command center,
    который остаётся usable при 50–60 sessions, сохраняет closure knowledge,
    загружает raw transcripts только по запросу и предотвращает опасный
    provider-native deletion cascade.

### 3.2 Non-goals MVP

- собственная foundation model, IDE, универсальный agent framework или новый
  skill format;
- автоматическое обучение model weights;
- обязательный council нескольких дорогих моделей для каждого простого плана;
- общий mutable каталог skills, marketplace или автоматическое принятие
  upstream updates;
- переписывание GEPA, Graphify, RTK, Hermes или Scalens subscription bridge на Rust до
  доказанной product value;
- замена undocumented host compaction в Codex Desktop;
- cloud/mobile session sync, in-place editing canonical transcripts, vector
  search как обязательный MVP dependency или универсальное выравнивание
  provider session semantics;
- скрытая authority, irreversible production-data mutations, billing/account
  changes или credential exposure;
- автоматическое изменение текущего Scalens subscription bridge contract, где merge, push,
  PR и worktree cleanup остаются неавтоматическими.
- cloud sync, cross-user или cross-project learning, organization accounts и
  multi-tenant control plane в local MVP;
- универсальный scalar «качество за доллар», reward за количество calls,
  findings, tokens, tests, agents или строк кода.
- user vocabulary test, fixed «seven confirmations», reading-grade/term-count
  target или generic approval rate как доказательство понимания;
- crate/service/interface/layer на каждый Bounded Context или type; SOLID,
  Clean Architecture, DDD, TDD и property-test quotas как compliance goal;
- минимизация context bytes ценой потерянного contract или maximization
  generated cases/mutation score без downstream accepted outcome.

### 3.3 Authority invariants

| Actor или subsystem | Владеет | Никогда не владеет |
| --- | --- | --- |
| **Product Owner** | Принятием Product Alignment через recognizable scenario/consequence, consequential boundary, `real_required` product promises, material Intent Amendment и допустимого residual product effect | Доказательством runtime identity/sandbox/test result, терминологическим экзаменом, автоматическим принятием Sol interpretation |
| **Sol** | Единственной root/final authority: plain-language Decision Card/Product Intent Snapshot, Product Quality Baseline, Plan/Context Map, Delivery Route Portfolio, Worker/harness/topology selection, GateBundle acceptance, semantic conflicts, final acceptance/integration, policy/boundary promotion and effect intent | Принятием собственного Product Alignment, трактовкой jargon-only prose/generic assent как authority, закрытием `real_required` promise на fake, исполнением непроверенного shell как доказательством, выбором unproven backend, делегированием final authority, двумя concurrent authority holders |
| **Rust kernel** | Identity, state transitions, hashes, leases, capability intersection, Capsule/gate closure/evidence, deterministic gates, Integration Queue, effect preconditions и receipts | Product judgment, prose self-review, самостоятельным ослаблением policy |
| **Planner/Opus** | Candidate architecture, independent view или challenge | Принятием плана, live routing, code acceptance, Git effects |
| **Coordinator / Worker** | Bounded child coordination либо реализацией одного brief и actor-claimed evidence в frozen parent envelope | Расширением parent scope/budget/routes/authority, общим Git, remote credentials, принятием своей ветки, GateBundle или policy mutation |
| **Peer Critic** | Дешёвой evidence-backed критикой immutable Change Artifact | Acceptance, самостоятельным обучением Builder или active Critic Policy |
| **GEPA sidecar** | Offline proposal/search над frozen dataset | Live calls без Rust mediation, safety changes, routing live work, promotion |
| **Host Adapter** | Переводом typed invocation в конкретный harness и доказательствами capability/effective execution | Provider fallback, скрытой оплатой, расширением authority, canonical state или business policy |
| **Local application / Session Registry** | Нормализованной session identity/lifecycle, search, attention, closure/deletion receipts и вызовом только proven adapter operations | Product acceptance, слиянием intents, автоматической загрузкой raw history, вторым Sol lease или прямым destructive passthrough |

**Material Work** — любой Worker-authored Change Artifact, который может войти
в Integration Queue, любой artifact, используемый для promotion live policy,
или любая операция с external effect. Он всегда проходит authoritative tests,
real heterogeneous Critic и Sol adjudication. `FixtureOnlyAttempt` допустим для
раннего adapter/conformance slice с scripted Critic, но его Change Artifact
технически не может интегрироваться, публиковаться или служить Outcome/
Mechanism evidence для promotion. Поэтому слово «material» не является
свободной Sol/Worker классификацией, позволяющей удешевить quality floor.

## 4. Логическая архитектура

```mermaid
flowchart TB
    U["User"] --> APP["Local project / workstream / session application"]
    APP --> AL["Intent Demonstration + Product Alignment handshake"]
    AL --> IB["Planning Intent Builder"]
    RE["Repository evidence"] --> IB
    RE --> AN["Dual-scope agent-native leverage audit"]
    AN --> IB
    WP["Worker portfolio evidence"] --> IB
    IB --> SOL["Sol planning + authority"]
    DO["Scalens subscription bridge / optional strong planner"] --> SOL
    SOL --> PG["Mandatory Planning Gate"]
    PG --> PA["Accepted Plan Artifact + Slice DAG"]
    PA --> EP["Bounded delivery-route portfolio"]
    EP --> FG["Rust route-feasibility gate"]
    FG --> SR["Selected feasible delivery route"]

    subgraph RK["Rust Live Orchestration Kernel"]
      J["Run Journal + durable jobs"]
      SS["Session Registry + project-memory index"]
      PP["Policy and promotion store"]
      SC["Skill Resolver + immutable Capsules"]
      SE["Safety Envelope + capability engine"]
      WB["Workspace Broker + Execution Cell scheduler"]
      HI["Harness manifests + invocation validator"]
      HA["Host Adapter registry"]
      EV["Namespaced Evidence Archive"]
      V["Deterministic validation"]
      ECN["Quality Contract + Cost Ledger + Value Gate"]
      CX["Context map + Capsule compiler + fitness"]
      IQ["Single-writer Integration Queue"]
      FX["Git Autopilot + Effects Manager"]
    end

    PA --> J
    APP <--> SS
    SS --> IB
    J <--> SS
    PA --> CX
    PA --> SC
    PA --> SE
    PA --> WB
    PA --> HI
    SR --> WB
    SR --> HI
    CX --> HI
    WB --> HA
    HI --> HA
    HA <--> SS
    HA --> AS["Isolated Agent Shell"]
    AS --> L["Luna via approved OpenAI subscription route"]
    AS --> F["Flash via approved OpenCode Go route + proven harness"]
    AS --> EC["Brokered credential-free Execution Cell"]
    L --> EV
    F --> EV
    EV --> V
    EV --> AN
    V --> PC["Heterogeneous Peer Critic"]
    PC --> SOL
    V --> ECN
    PC --> ECN
    ECN --> AN
    ECN --> SOL
    SOL --> IQ
    IQ --> FX
    FX --> G["Commit / push / PR / merge"]
    FX --> D["Reversible deployment adapter"]

    SOL --> PER["Planning + Adjudication records"]
    PER --> PP
    PP --> LAB["Pinned Python GEPA offline laboratory"]
    LAB --> SH["Shadow Policy Candidate"]
    SH --> SOL
```

В MVP это один Rust package с cohesive modules, embedded state и внешними
process adapters. Диаграмма показывает ownership boundaries, а не требование
создать по service или crate на каждый прямоугольник.

## 5. Rust kernel: модули и контракты

| Logical module | Owning Domain Context | Ответственность MVP |
| --- | --- | --- |
| `application` | Presentation adapter outside domain authority | Local project/workstream/session, attention, search, artifact/effect and undo views; translates user actions into typed commands and receipts, never accepts product or bypasses Rust policy |
| `session_registry` | Identity and State Kernel | Provider/native identity map, Project→Workstream→Run→Session→Job/Artifact edges, execution/preservation state, liveness/reconciliation, adapter capabilities, full-text index and archive/delete plans |
| `project_memory` | Planning | Sol-reviewed closure summaries, accepted decisions, unresolved work and artifact selection for a fresh context; raw transcript retrieval remains explicit and provenance-bound |
| `planning` | Planning | Intent input, plain-language Decision Card, Terminology Debt and comprehension receipts, user-readable Plan Artifact, bounded Delivery Route Portfolio, deterministic Route Feasibility Gate, Slice DAG, acceptance coverage, replanning и Planning Evaluation Record |
| `context` | Planning | Domain Context Map/Manifest, language/invariant catalogs, Context Capsule assembly/requests и source-bound factual dimensions Agent-Native Project Baseline; Improvement получает только baseline/friction/candidate artifacts и не пишет live map |
| `portfolio` | Planning | Exact Worker identities, capability manifests, comparable cohorts, topology proposal и Sol-approved route |
| `briefing` | Planning | Сведение policy, Repository Context, slice и skills в один Worker Brief; typed Briefing Conflict |
| `skills` | Execution | Exact source resolution, quarantine, compatibility, immutable Skill Capsule и activation receipt |
| `safety` | Execution | Typed capabilities, least-authority intersection, sandbox manifest, Safety Friction Records и hostile receipts |
| `workspace` | Execution | Run Baseline, private Workspace, Shell/Cell split, backends, tool broker, leases/resources и cleanup |
| `hosts` | Execution | Harness Manifests/Invocation validation and Host Adapters with exact identity, subscription, lifecycle/degradation and activation proof |
| `journal` | Identity and State Kernel | Append-only mechanical event/state/lease identity, replay, heartbeat, retry/cancel/reconcile и schema migration |
| `evidence` | Identity and State Kernel | Canonical content identity, namespace-bound storage/retrieval/export/delete and provenance only; source context owns evidence meaning |
| `validation` | Verification | Sol-owned immutable GateBundles, test execution, frozen rubrics и source verification records |
| `review` | Verification | Critic assignment, Critique Artifact, finding attribution и Adjudication Record |
| `integration` | Delivery | Change Artifact capture, Integration Epoch, queue ordering, merge mechanics, conflicts/repair and last-known-good |
| `effects` | Delivery | Authority Profile, target-bound Git/PR/deploy effects, preflight/apply/verify/compensation receipts |
| `policy` | Improvement | Worker/Planning/Harness policies, task families, lessons, shadow lifecycle, promotion/rollback and maintenance |
| `economics` | Improvement | Quality/Cost/Outcome/Mechanism records, Agent-Native Project Baseline projection, Leverage Portfolio/value decisions, release expiry and Economics Reviews; Sol resolves trade-offs |
| `laboratory` | Improvement | Frozen GEPA/ACE-like export/import; sidecar never writes live state |
| `telemetry` | Identity and State Kernel | Canonical Rust receipt projection plus optional OpenTelemetry/OpenInference export; no product interpretation |

Baseline ownership does not create a write cycle. Each source context owns its
canonical receipt; `context` freezes Audit Scope, source coverage and staleness,
while `economics` joins immutable receipt IDs into the Baseline/Portfolio view
and computes comparisons. Neither module copies events, edits another context's
meaning or becomes a second evidence authority; Sol owns semantic attribution
and every candidate/lifecycle verdict.

Crate и embedded-store выбор фиксируется только после compatibility spikes.
Нужен один transactional local store с append-only semantics и один
content-addressed artifact directory; ни distributed workflow engine, ни
network service не являются условием MVP.

Kernel принимает type только когда его mechanical identity/state нужен минимум
двум business contexts и type не несёт product meaning. Slices имеют один
primary business context, но могут писать перечисленные Kernel artifacts через
published mechanical contracts. Эта таблица является вычислимым input для
`allowed_dependency_contexts` и Architecture Fitness; directory regex не
заменяет contract/import graph.

## 6. Canonical artifacts

| Artifact | Минимальный обязательный смысл |
| --- | --- |
| **Product Alignment Artifact** | ID/version/digest, Golden Sentence, customer/user useful outcome, proposed/non-proposed behavior, plausibility/operation/distribution chain, scenarios/states/modes/exceptions, observable done, scope/anti-goals, material projections/conflicts, plain-language Decision Card, Understanding/Terminology Debt, selected cheapest-sufficient evidence rung, open-question/disconfirmation evidence, technical-detail reference, external Product Owner handshake receipt reference and supersession state; the artifact cannot accept its own digest |
| **Product Owner Handshake Receipt** | External authority identity/time, exact Alignment/Card digest, presented contrast or observed reversible artifact, Product Owner correction/scenario choice/consequence prioritization/deliberate accepted unknown, recognized consequence, affected scenarios and evidence rung; generic assent, terminology recall and artifact self-reference are invalid |
| **Intent Amendment** | Prior/next Alignment identities, motivation, changed scenarios/promises, affected Plan/Slices/contracts/effects, preserved/invalidated work, compensation/cost impact, changed Decision Card/Understanding/Terminology Debt and reference to a new external Product Owner recognition receipt |
| **Plan Artifact** | ID/version/digest, accepted Product Alignment and external receipt digests, user outcome, scope/anti-goals, decisions, source evidence, acceptance, Slice DAG, topology intent, Sol acceptance |
| **Project + Workstream Record** | Stable project namespace and locator set; Workstream/Intent identity, purpose, accepted/superseded intent links, primary and related sessions, source epochs, attention and open obligations; folder/title are labels, not identity |
| **Session Record + Native Locator** | Canonical session ID, exact provider/harness/native ID and source, project plus optional accepted workstream/run ownership (`unassigned` for legacy discovery), closure state, parent/fork/dependency/supersession edges, execution and preservation states, liveness, usage/cost, raw transcript handle/ownership policy and adapter capability/effective-operation receipts |
| **Session Closure Receipt** | Session goal/outcome, accepted decisions, rejected alternatives, unresolved work, children/dependencies, artifacts/effects, next safe action, Sol semantic review and raw-history reference; completion alone cannot synthesize acceptance |
| **Session Deletion Plan + Receipt** | Exact requested operation (`forget_from_registry | move_to_system_trash | provider_delete`), native cascade, children/jobs/worktrees/effects/recorded-knowledge dependencies, unknown raw-content risk, stop proof, preserved/discarded owners, preview authority, observed adapter result, residuals and content-free durable deletion evidence |
| **Domain Context Map** | Versioned logical Planning/Execution/Verification/Delivery/Improvement boundaries, published relationships, language/invariant/trust rationale and allowed dependency direction; no implicit crate/service mapping |
| **Context Manifest** | Per-context/source-epoch language version, owned concepts, public contract digests, invariant catalog, module-to-contract/invariant map, allowed/forbidden dependencies, authoritative test portfolio, fitness and assembly-policy identities |
| **Invariant Catalog + Contract/Test Portfolio** | Requirement-linked behavioral/state invariants and their cheapest sufficient example, consumer-contract, property/model, architecture, effect or frozen-rubric gates, including authoritative owner and traceability |
| **Context Capsule** | Immutable minimum-sufficient contracts, invariants, explicit excluded-surface claims, coverage digest, test handles, allowed source, dependency views, repository facts, Skill Capsules, calibrated budget and request policy for one Work Packet |
| **Context Request + Policy** | Missing artifact/surface, blocked acceptance ID and smallest scope; finite request/surface/cumulative-addendum budgets, exact deterministic-supply allowlist, repeat/overlap rule, demand estimate and terminal Sol rebrief/replan action |
| **Delivery Route Candidate** | Full topology/harness/context/cell/validation/integration/effect path for one accepted Plan/Slice DAG; topology nodes/edges, logical parent and actual runtime host, relative actor role, exact model/harness/reasoning/skills, finite depth/descendant budget and subdelegation envelope; simplest admissible baseline, expected value, uncertainty/expiry, recomputed resource/quota/Sol-adjudication demand, latency/failure assumptions, decisive dimension, feasibility result and comparison evidence |
| **Open Product Decision** | Unresolved product alternatives, affected artifacts/effects, provenance, blocking scope и resolution authority |
| **Execution Slice** | Vertical outcome, dependencies, source epoch, write/output ownership, constraints, worker route, skills, tests, evidence output, replan triggers |
| **Worker Brief** | Один resolved objective с boundaries, exact inputs, done criteria, stop conditions и no competing policy fragments |
| **Work Packet** | Immutable Slice/Brief plus root/parent packet and attempt lineage, relative role, bounded subdelegation scope/routes/depth/descendant budget, unchanged root intent/Quality Contract/GateBundle digests, author-independent acceptance oracle, Context Capsule, finite Attempt budget, maximum blast radius, rollback/compensation plan, exact Worker/model/harness identity, declared Attempt authority, evidence-provenance policy, no-human-dependency proof and typed unexpected-dependency stop; optional `boundary_contracts` bind only stable contract ID, `consumes | provides | changes`, exact evidence handle and Sol-frozen consumer oracle |
| **Skill Capsule** | Exact approved bytes, source/materialized digests, compatibility, effect report, read-only run view и activation evidence |
| **Harness Capability Manifest** | Exact provider/model/harness/adapter/safety identities, demand-driven capability states, probe receipts, manifest digest и invalidation boundary |
| **Harness Invocation Plan** | Sol-selected typed native operation, reasoning, tools, skills, session/context/compaction, subagent, liveness, safety и required-receipt settings |
| **Safety Envelope** | Пересечение requested и permitted capabilities, backend identity, resource/time budget, denied capabilities и conformance result |
| **Shell Containment Profile** | Exact harness/provider endpoint, no-repository mount proof, credential/Keychain broker boundary, tool-broker coverage, redaction, process/resource limits и hostile receipts |
| **Orchestrator Handoff Capsule** | From/to Sol Epoch, authority lease state, objective, accepted artifact/policy identities, unresolved decisions, evidence links, rejected constraints, next safe action и source-verification result |
| **Worker Attempt** | Logical parent packet/attempt and actual runtime host; actor role, exact model/harness/reasoning/skills/policy/manifest/Invocation Plan identities; context supplied/requested, requested/effective invocation, degradation, checks, Critic/repair, complete cost, lease, heartbeat, terminal state and durable evidence links |
| **Change Artifact** | Kernel-captured tree/patch identity, baseline, changed outputs, raw validator evidence и Worker claims отдельно |
| **Critique Artifact** | Immutable target digest, finding IDs, evidence/location, severity, proposed check/fix и uncertainty |
| **Adjudication Record** | Sol verdict по работе и каждому finding: accepted, false, missed, unresolved; causes и Candidate Lessons |
| **Integration Epoch** | Ordered accepted prefix, exact tree, validators, conflicts, previous green epoch и provenance |
| **Effect Receipt** | Authority-profile version, actor, action, exact target/artifact, preconditions, idempotency key, result, verification, compensation и residuals |
| **Planning Evaluation Record** | Связь plan choices с clarification, defects, rework, critic performance, integration, unused detail, latency и cost |
| **GateBundle** | Gate provenance/author, acceptance IDs, evaluator/tests plus transitive helpers/fixtures/snapshots/config/environment/read-set, property seeds/generator/runtime/flake bounds, immutable digest and Sol-owned RED/final-validation receipts |
| **Policy Candidate** | Component delta, cohort, supporting/counter evidence, expected benefit, holdout, shadow boundary, rollback и Sol decision |
| **Evidence Namespace + Access Context** | Deployment, tenant/owner, project и policy scope, caller principal/purpose/grants, authorization boundary и storage-policy identity; local MVP использует one constant local principal/project без неявного global scope |
| **Product Quality Baseline + Quality Contract** | Versioned Sol-owned product guarantees; any weakening produces explicit ProductBaselineRelaxation/new cohort. Contract freezes outcome, criteria, GateBundles, heterogeneous criticism, Sol adjudication, severity and invariant floors; all comparison arms share one digest, while any hidden/typed relaxation cannot support promotion |
| **Cost Ledger** | Planning, Worker, Critic, Sol review as both cost and capacity demand, Verification Debt wait/expiry, quota opportunity, latency, machine/cell, retry/rework, integration, effects/failure/rollback и amortized maintenance cost с provenance |
| **Outcome Record** | Accepted scope, first-pass acceptance, defects/rework/rollback, late intent/terminology correction, comprehension evidence rung and user intervention, completed-but-unvalidated Verification Debt, time-to-usable result, observation window, provisional/closed state, later defect links и blinded/randomized/unblinded adjudication mode; proxy activity хранится отдельно |
| **Mechanism Value Record** | Optional mechanism including topology/delegation depth, scope, shared Product Baseline/Quality Contract, simplest admissible baseline, comparable cohort, causal hypothesis, complete marginal cost, outcome delta, uncertainty/counterevidence, ledger comparison, `keep | narrow | remove | bounded_experiment`, stale behavior, release expiry and rollback |
| **Adjudication Capacity Record** | Current Sol Epoch budget for plan/rubric/context-request decisions and per-artifact/per-finding verdicts, wait/backpressure, batch identity and handoff pressure; batching never removes individual verdicts |
| **Architecture Fitness Record** | Source/Change-bound dependency, contract compatibility, ownership, traceability, adapter conformance, Capsule integrity and authoritative-gate results; size/churn remain diagnostics |
| **Context Friction Record** | Provenance-bound required Context Request/out-of-bound read, unclear contract, cross-context edit, missing invariant, unused context or abstraction cost observation |
| **Boundary Evolution Candidate** | Comparable friction, hypothesized cause, boundary/contract/test delta, expected context/reliability value, lifecycle cost, counterexample, finite evaluation, migration/rollback and Sol decision |
| **Agent-Native Project Baseline + Validity Receipt** | `control_plane \| target_project`, derived/verified project source epochs, Product Baseline identity and frozen Audit Scope Manifest with trigger, sampled task families/surfaces, exclusions and selection method; separate context/executable-truth/change-surface/ergonomics/containment/human-interruption/improvement evidence vectors, unknowns, provenance and staleness; change-surface receipt proves reuse or a bounded delta, never a scalar readiness score |
| **Leverage Candidate + Portfolio** | Bounded observed problem and agent-property hypothesis; upstream strategy `reuse \| adapt \| build_thin \| not_applicable`; unchanged Quality Contract, counterfactual, downstream outcome, lifecycle cost, gate/holdout, finite decision boundary, removal/rollback and eventual verdict `keep \| narrow \| merge \| remove \| defer \| reject`; Portfolio has a review/resource budget and may end in evidence-backed `no_change`; both are views, not another store |

Все artifact digests используют canonical serialization. Model prose может
ссылаться на artifact, но не заменяет его identity или machine result.

## 7. Durable lifecycle

```mermaid
stateDiagram-v2
    [*] --> Draft
    Draft --> Aligning
    Aligning --> AlignmentBlocked: relevant understanding or terminology debt
    AlignmentBlocked --> Aligning: user evidence or narrower scope
    Aligning --> Planning: recognized scenario/consequence + external receipt + immutable digest
    Planning --> PlanBlocked: conflict or missing evidence
    PlanBlocked --> Planning: Sol resolves or replans
    Planning --> Dispatchable: Sol accepts + deterministic gate passes
    Dispatchable --> Executing
    Executing --> Reviewing: Change Artifact captured
    Reviewing --> Adjudicating: tests + peer critique complete
    Adjudicating --> Rework: Sol rejects but repair is bounded
    Rework --> Executing
    Adjudicating --> Integrating: Sol accepts
    Integrating --> Publishing: green Integration Candidate
    Publishing --> Completed: effects verified
    Publishing --> Compensating: effect or user rollback
    Compensating --> RolledBack: compensation verified
    Executing --> Failed
    Reviewing --> Failed
    Integrating --> Failed
    Draft --> Cancelled
    Aligning --> Cancelled
    Planning --> Cancelled
    Executing --> Cancelled
```

До запуска любого external process Rust записывает durable run/attempt/effect
identity. Disconnect клиента не отменяет run. После restart reconciler
сопоставляет journal с process, lease, workspace, remote ref и deployment state;
повторяет только доказуемо idempotent operation. Неясное external state
становится typed stop для Sol, а не optimistic retry.

Sol conversation также не является durable state. Один Sol Epoch держит
exclusive Orchestrator Authority Lease. При milestone, host compaction,
context-pressure signal или bounded control sample создаётся Orchestrator
Handoff Capsule; новый Sol проверяет его artifact IDs по Journal/Archive, и
только затем lease передаётся атомарно. Cheap compactor может предложить digest,
но не определить истину. Любой challenger работает read-only и никогда не
получает lease. Expiry создаёт `AuthorityVacant` и блокирует новые semantic и
effect decisions до verified Sol reattachment или явного user recovery;
Rust не выбирает преемника. В `AuthorityVacant` local application остаётся
recovery console: read/search/open/export и просмотр receipts разрешены;
запуск/resume/fork agent work, semantic grouping acceptance, dispatch,
destructive delete и external effects заблокированы. Quiescent session можно
скрыть из active view только с явным `closure_missing/knowledge_unknown`, не
выдавая это за semantic closure. Open Product Decisions существуют как
first-class journal artifacts и обязаны входить в проверку handoff.

### 7.1 Local application and Session Manager

The local application is a presentation adapter over typed Rust commands and
read models. Closing the window never owns process cancellation; every command
returns a durable job/effect receipt or a typed unsupported/refused result.

Canonical ownership is:

```text
Project 1─* Workstream/Intent 1─* Run 1─* Session 1─* Job/Artifact
Session *─* Session via parent/fork/depends_on/supersedes/related_to
```

An assigned Session has one primary Workstream/Intent, while legacy discovery
may persist `workstream = unassigned` and `closure = missing`. Cross-cutting
exploration uses typed `related_to` edges. A title, cwd or group name cannot
merge records. A model may propose grouping, but only Product Owner/Sol-owned
semantic acceptance changes canonical intent; its cost is visible.
Before material `session/new`, Rust performs duplicate-intent retrieval over
active/recent Workstreams and returns `continue | fork | start_distinct`
options. Sol decides meaning; similarity never silently blocks or merges.

Two orthogonal state machines are persisted:

```text
execution = queued | running | waiting | blocked | completed | failed | interrupted
preservation = open | resolved | archived | deletion_eligible | deleted
```

Adapter-native states map with an exact provenance receipt. `stale`,
`needs_attention`, `duplicate_intent` and `orphaned` are derived alerts with
evidence and may not overwrite the source state.

`SessionSourceAdapter` advertises each operation as
`proven | unsupported | unknown` and exposes discover/read plus the available
create/resume/fork/close/archive/unarchive/delete operations. ACP v2 is the
preferred common protocol; exact Codex app-server and OpenCode native adapters
retain stronger semantics. Parser/file adapters are read-only by default.
There is no fallback from refused/unknown native deletion to filesystem trash.

For isolated DeepSeek Harness cells, the connector may write
`.session-command-center-project.json` before any model dispatch. Version 1
contains the canonical source-project root and a visible workstream. Discovery
uses only the nearest valid receipt within the adapter root, requires an exact
match with the opened canonical project, and fails closed on missing,
malformed, wrong-version, foreign or path-escaping values. The adapter never
infers source-project membership from directory names or copied repository
content.

The Preview keeps the opened `ProjectRef` and the two configured provider roots
as immutable refresh inputs. A synchronous `Refresh sources` re-runs the two
read-only adapters, imports every successful result through the existing
registry upsert and reloads the current active/archived view. Adapter errors are
provider-named warnings; absence or failure never means deletion. Selection is
rebound by stable session ID, and registry archive/snapshot bindings survive
rediscovery.

The embedded registry uses local full-text search for titles, goals, decisions,
closure summaries, artifact handles and transcript text. Semantic/vector search
is optional and must pass a Marginal Value Gate. A Project Memory query returns
accepted artifacts, unresolved obligations and the smallest relevant closure
summaries; raw transcript snippets require an explicit query, carry native
provenance and never become accepted truth by retrieval alone.

The 2026-08-16 Preview implements the smallest local authoring seam:
`ClosureDraft` is structurally bound to one `StableSessionId`; every save
requires fresh explicit review plus nonblank goal, outcome and next safe
action. The registry remains the sole persistence and FTS owner, replaces old
indexed closure text on update, and reloads accepted decisions/unresolved work
after restart. The application caches the selected reviewed closure rather
than reading SQLite every frame. A decode failure marks that session's closure
unreadable and blocks editing/overwrite. Provider transcript bytes are never a
write target. Automated extraction and semantic acceptance remain outside the
Preview.

Archive is default cleanup. A live job is stopped through a proven operation or
remains visible in attention until completion; archive never hides it. A
verified Closure Receipt lets the Session become `resolved/archived`; a
quiescent legacy Session may leave the active view with
`closure_missing/knowledge_unknown` but cannot become deletion-eligible.
Unarchive does not auto-resume.

Raw-history preservation follows the Product Owner-selected ownership policy:
an immutable local Evidence Store snapshot or a provider reference with visible
availability risk. A native locator alone is never described as
provider-independent recovery. Until that decision is accepted, S00 may not
claim full raw-history preservation.

Delete requires a frozen Session Deletion Plan. The Rust gate verifies no live
process/job, enumerates native descendants plus Workstream/worktree/artifact/
effect dependencies, proves **recorded** useful knowledge has an independent
owner or is explicitly discarded, and treats missing Closure Receipt/unread
raw content as unknown loss rather than absence. It shows the complete cascade
and exact residuals and only then invokes the proven adapter. Codex descendant
deletion and OpenCode recursive removal must therefore never be direct UI
passthrough.

One Command/Supervisor Session may create and observe child Sessions. Its
mutating commands bind the current Orchestrator Authority Lease; it cannot
accept a plan, work, critique or effect without the same Sol/Rust gates. During
`AuthorityVacant` it provides only the recovery/read operations listed above.
A second active Supervisor is an ordinary read-only observer unless it receives
the verified Sol Epoch handoff.

## 8. Planning subsystem

### 8.1 Planning Intent Builder

Intent Builder получает:

- accepted Product Alignment digest, Golden Sentence, useful outcome,
  actions/non-actions, plain-language Decision Card, plausibility chain,
  scenarios/states/modes/exceptions, observable done, disconfirmation evidence,
  material conflicts, decision authority, selected evidence rung и
  resolved/accepted-unknown Understanding/Terminology Debt;
- пользовательский outcome и язык пользователя;
- принятые ADR и product constraints;
- exact repository findings или Graph Evidence Digest;
- current Domain Context Map, Ubiquitous Language, public contracts и
  Invariant Catalog;
- valid Agent-Native Project Baseline and relevant Leverage Candidates for the
  exact target/source epoch, without making unrelated audit candidates task
  prerequisites;
- available Worker identities, demonstrated strengths/weaknesses, context,
  tools, skills и safety capabilities;
- applicable planning/worker policies и comparable outcomes.

Он автоматически добавляет недостающую **delivery semantics**: требуемый
artifact, observable done, acceptance coverage, anti-goals, replan triggers и
требование сделать slices выполнимыми выбранными Workers. Он не может придумать
новую product feature или разрешить настоящий product conflict. В таком случае
Sol получает typed `PlanningIntentConflict`. Planning Intent Builder не
создаёт Product Alignment задним числом и не считает красивую переформулировку
user approval.

Decision Card является первой acceptance surface. Любой unfamiliar term,
влияющий на текущий product choice, получает `TerminologyDebt`; он закрывается
переводом в observable behavior/cost/constraint/scenario либо доказательством
`not_decision_relevant`, но не glossary-ссылкой или синонимом. Technical
appendix остаётся отдельным referenced artifact. Sol выбирает cheapest-
sufficient rung `explanation → contrast → reversible artifact →
post-observation confirmation → difficult-effect stop`; это ordered evidence
options, а не обязательный пятишаговый workflow. Rust валидирует schema/state/
digest, но не оценивает понятность prose.

Prompt Master полезен как diagnostic fixture для intent dimensions, scope,
format, starting/target state и stop conditions. Его текущее skill prose не
становится immutable product logic: model-specific рекомендации versioned и
оцениваются на наших downstream outcomes.

### 8.2 Adaptive Planner Topology

Sol планирует всегда. Дополнительный planner подключается только если novelty,
ambiguity, impact, repeated plan failure или bounded control sample обещают
добавочную информацию:

- Scalens subscription bridge `CHALLENGE` проверяет уже видимый plan;
- Scalens subscription bridge `INDEPENDENT` даёт de-anchored архитектуру;
- дешёвый Worker может собрать source-bound facts, но не выводы;
- будущая сильная модель добавляется тем же planning adapter contract.

Cross-provider diversity используется намеренно, но council не является
ритуалом. Sol принимает или отклоняет каждый contribution и замораживает один
Plan Artifact.

После принятия плана topology может иметь N bounded уровней. Actor получает
роль coordinator/executor/Critic/repair относительно packet; модель и harness
не кодируют роль. Coordinator создаёт child packet только через parent
subdelegation envelope и не может менять root intent, Quality Contract,
GateBundle, writable/output surface, cumulative budget или final authority.
Каждый исполняющий actor проходит adaptive Understanding Gate отдельно.

Новый уровень выбирается через existing Delivery Route + Mechanism Value
contracts: expected reduction of source search, context, rework or Sol review
либо accepted-quality gain должен превышать coordination, latency, integration
and failure cost. Sparse evidence даёт bounded fixture/shadow experiment, not
productive-route degradation. Release change делает affected depth claim stale.

`ContextRelay` как отдельный artifact отсутствует. Parent Work Packet и Context
Capsule передают frozen oracles, exact handles, relevant failures, skills и
explicit exclusions; typed Context Request использует один cumulative addendum
budget; Attempt Receipt возвращает structured result/cost/findings и durable
raw-evidence handles. Завершение actor освобождает live context, но не evidence.

### 8.3 Plan Gate и slicing

Gate детерминированно проверяет:

1. immutable accepted Product Alignment digest, complete Intent Demonstration,
   complete plain-language Decision Card, meaningful external Product Owner
   recognition receipt and absence of a superseding Intent Amendment; the
   artifact cannot accept itself, relevant Terminology Debt must not remain
   open, and a jargon-only surface, closed pseudoquestion, generic assent,
   emoji or silence cannot produce the receipt;
2. Sol acceptance и immutable source/policy identities;
3. отсутствие unresolved product, policy, skill и authority conflicts либо
   relevant open Understanding/Terminology Debt;
4. coverage versioned Product Quality Baseline и каждого frozen Quality
   Contract acceptance criterion;
5. acyclic Slice DAG и существование dependencies;
6. declared write/output ownership и ordered collision;
7. exact source epoch для каждого slice;
8. resolvability required Skill Capsules;
9. доказанность Harness Invocation Plan текущим Manifest и отсутствие implicit
   authority widening;
10. existence одного Context Manifest/Capsule recipe с module-to-contract map,
   explicit exclusions, allowed dependencies, finite ContextRequestPolicy и
   calibrated cumulative context budget;
11. traceability каждого Quality Contract criterion к cheapest-sufficient
    evidence class и discriminator; frozen Sol rubric обязан иметь
    non-machine-decidable rationale и capacity cost;
12. immutable GateBundle/provenance, Sol-owned RED и final-validation workspace,
    always-forbidden architecture/policy surfaces and full input closure;
13. невозможность silently mutate in-flight slice при replanning или Intent
    Amendment; affected Packet invalidates, unaffected one proves digest closure.
14. для material slice — наличие scoped Agent-Native Project Baseline и
    change-surface validity receipt на текущий source epoch; для leverage-
    improvement slice дополнительно evidence-linked candidate. Scalar readiness
    score, copied control-plane architecture или unproven framework
    recommendation блокируют audit claim, но не unrelated task; baseline
    projection itself reuses Planning evidence and cannot demand a second broad
    scan. Sparse `UNKNOWN` допустим вне current contract/route/safety/authority;
    relevant unknown возвращает typed blocker.
15. для каждого dispatchable slice — author-independent acceptance oracle,
    finite Attempt budget, maximum blast radius, rollback/compensation plan,
    exact Worker/model/harness identity, declared Attempt authority,
    evidence-provenance policy и отсутствие known human/product dependency
    внутри Attempt; unexpected dependency обязана завершаться typed stop, а не
    background wait.

Срезы преимущественно vertical tracer bullets: один небольшой observable
outcome проходит через все нужные layers и имеет самостоятельную проверку.
Каждый slice принадлежит одному primary Domain Context, но может потреблять
published contracts соседних contexts и писать explicitly named mechanical
Identity/State Kernel artifacts. Semantic write во второй business context
требует отдельный ordered slice. Это не разрешение создавать crate на каждый
context: physical boundary появляется только по Architecture Return.
Принципы research → plan → independent check и dependency-aware slicing
используются как reference для coverage, DAG и demoability. Их
фиксированные microsteps, обязательные частые commits и пользовательский quiz
не копируются как universal ceremony.

Material product behavior планируется как contract-first walking skeleton:
accepted scenarios сначала получают executable acceptance, затем минимальный
end-to-end path с явно помеченными boundary fakes. Consumer-owned conformance
фиксирует success/error, idempotency, ordering, effect/compensation,
observability и authority semantics. Каждый следующий slice заменяет
highest-risk fake реальным adapter/module, сохраняя тот же acceptance suite;
final eligibility требует все real boundaries, названные Quality Contract.
Product Owner принимает `real_required` eligibility этих promises в Product
Alignment/Quality Contract; Sol не может понизить её при acceptance.

Fake provenance входит в GateBundle/Execution Slice, а не создаёт отдельную
mock platform. Expectation-only mock, проверяющий private call order, не
считается contract. Repeated failure signature плюс рост spend/change surface
без нового green accepted scenario является evidence для Sol усилить
fake-first recovery и re-slice работу. Triage boundary калибруется по baseline
variance Work Packet, а не одним global числом; fake никогда не понижает
Quality Contract и не превращается в completion evidence для real effect.

Worker Brief описывает admissible outcome, contracts, forbidden behavior,
budget и gates, а не диктует implementation trajectory по привычке. Ordered
steps входят в Brief только когда порядок является observable requirement или
comparable evidence показывает, что конкретному Worker без такого procedural
support недоступен тот же accepted outcome.

H1 Plan Artifact остаётся bounded Slice DAG. Когда будущая программа живёт
дольше одного надёжного feedback window, масштабируется не размер линейной
очереди, а форма управления: versioned branch/continue/stop conditions,
intermediate observations и Sol checkpoints. Такой conditional program
появляется только после T13 evidence; MVP не маскирует долгий open-loop prompt
словом «автономность».

### 8.4 Planning evolution

Planning Evaluation Record связывает downstream outcome с конкретными policy
components. Сигналы включают missing clarification, defects, rework, unused
detail, wrong Worker, Safety Friction, false independence, merge/test conflict,
critic misses, Sol review time, Verification Debt/backpressure, latency и total cost. One run создаёт
observation, но не active lesson. Promotion требует Comparable Cohort,
counterexample, held-out/shadow evaluation и Sol decision. Удаление бесполезной
детализации является таким же улучшением, как добавление полезной.

Evaluation также связывает late product correction с exact Product Alignment:
какие useful outcome, actions/non-actions, plausibility и scenarios/done были
показаны, какую Decision Card и technical-detail split он получил, какие
decision-bearing terms остались/были переведены, какой evidence rung оказался
достаточным, что пользователь исправил до и после dispatch, какой
disconfirmation сработал или отсутствовал, какой debt остался и не
манипулировала ли policy быстрым approval. GEPA может предлагать форму Snapshot/
Card, перевод, open-question и disconfirmation policy на frozen intent, но не
выбирать product answer, принимать handshake, экзаменовать vocabulary или
оптимизировать долю «да».

Material goal change создаёт Intent Amendment и новый Alignment digest. Rust
invalidates только Work Packets, чьи scenarios/contracts/effects затронуты;
Sol доказывает closure unaffected packets и планирует compensation. Ни prompt
append, ни in-place Plan edit не являются amendment.

Context Requests, required out-of-bound reads, unexpected cross-context edits,
missing invariants и unused Capsule material дополнительно создают Context
Friction Records. Comparable recurrence может породить Boundary Evolution
Candidate, но только Sol меняет Domain Context Map/contracts после fitness,
migration, rollback и Marginal Value Gate. One miss не создаёт новый layer.

Agent-Native Leverage Audit соединяет эти records с Planning, Safety, Harness,
Critic, Integration, Effect и human-interruption evidence по run/slice/artifact
IDs. Первый target source epoch получает bounded baseline на frozen Audit Scope
Manifest из evidence, уже необходимого для Planning/dispatch; это не второй
repository scan. Обычные runs используют deterministic change-surface validity
receipt и обновляют только affected dimensions до declared stale condition.
Leverage Candidate не меняет current task или target architecture
самостоятельно: Sol либо делает его отдельным slice, либо доказывает, почему
без него текущий Quality Contract невыполним.

### 8.5 Resource-aware delivery-route selection

Сначала Sol принимает ровно один Plan Artifact и Slice DAG. Material task затем
может получить небольшой Delivery Route Portfolio. Candidate описывает весь
путь доставки этого же плана: Worker topology, exact harness/Invocation Plans,
context и Capsules, required Execution Cell properties, validation/criticism,
integration order, latency, cancellation, failure repair и external effects.
Он также фиксирует finite Context Request budgets, deterministic-supply path и
worst/planned Sol decisions вместо предположения, что addenda бесплатны.

Rust Route Feasibility Gate пересчитывает quota/resource/property needs из
typed Slice × route × Manifest × resource-ledger facts и отклоняет route,
который нельзя доказанно исполнить. Model estimate не является fact;
`feasible` не означает `authorized`, и каждый Attempt отдельно проходит Safety
Envelope. Unknown relevant quota блокирует exact route согласно ADR-0016.

Sol adjudication — отдельный ограниченный resource, а не только строка cost.
Каждый material slice объявляет per-artifact/per-finding review demand; текущий
Sol Epoch публикует bounded adjudication capacity и backlog. Route, который не
помещается в capacity/wait budget, ставится под deterministic backpressure или
отклоняется как currently infeasible. Один immutable Adjudication Batch может
сократить повторный context setup, но сохраняет отдельный verdict для каждого
Change Artifact и Critic finding и не меняет baseline quality floor.
Capacity demand включает frozen-rubric criteria и не-preauthorized Context
Requests. Preauthorized exact public contracts Rust может materialize только в
пределах cumulative request budget; exhausted/repeated requests требуют
rebrief/replan и не реконструируют repository «салями»-последовательностью.

Sol выбирает один candidate под hard quality/safety floors по non-dominated
accepted outcome/cost vector, записывая decisive dimension и evidence для
каждого rejected route.
Один scalar score не придумывается до baseline; простая задача может иметь один
route. Первый learned experiment допускается только для slice-level routes на
frozen corpus, где все alternatives реально исполнены и oracle headroom
измерим. Complete-plan observations остаются descriptive. Ranker не меняет
product intent/DAG, не принимает работу и не продвигает свою policy.

## 9. Worker Portfolio, execution и двухуровневая критика

Luna и Flash не имеют постоянных Builder/Critic ролей. Sol может выбрать:

- Builder + cross-provider Peer Critic;
- reciprocal role rotation;
- две independent implementations и Sol selection/synthesis;
- complementary slices с cross-review;
- cheap fact gathering перед planning;
- bounded repair после найденного defect.

Любая из этих форм может быть вложена через bounded coordinators, но minimum
material loop и final Sol authority не меняются. Дополнительная глубина не
является способом обойти independent Critic или скрыть self-review за parent.

Минимальный material loop:

1. выбранный Worker выполняет один Brief в private Workspace;
2. Rust материализует immutable Context Capsule; нехватка знания возвращается
   typed Context Request, а не blanket repository access;
3. Rust запускает authoritative example/contract/property/fitness tests и
   фиксирует raw evidence;
4. другой provider identity получает immutable Change Artifact, criteria и
   Critic Policy;
5. Sol проверяет implementation и critique, фиксируя valid, false и missed
   findings;
6. candidate improvements создаются отдельно для Builder Brief, Critic Policy,
   Planning Policy и Context/Boundary policy;
7. policy или boundary promotion происходит только пакетно по comparable
   evidence.

Таким образом, Flash может дешёво критиковать Luna и наоборот, но слабая модель
не «обучает» другую напрямую. Sol использует их выводы как labeled evidence и
одновременно улучшает постановку задачи и качество следующей дешёвой критики.

## 10. Harness-aware adaptive execution

### 10.1 Exact identity и Capability Manifest

Реальная единица исполнения — не marketing model name, а exact tuple:

```text
provider + subscription/account class + model release + reasoning
+ harness + harness release + Host Adapter version
+ Harness Capability Manifest digest + Safety Envelope/backend version
```

Rust хранит demand-driven Harness Capability Manifest. Capability имеет один из
статусов `proven`, `unsupported`, `declared_unproven` или `stale`. В effective
capability intersection попадает только `proven`: README, CLI help, model
self-report или наличие command в каталоге создают candidate probe, но не proof.
Смена harness или adapter release делает затронутые evidence stale и требует
повторных probes плюс небольшого подтверждающего corpus.

Probe vocabulary растёт от реальной потребности Plan Artifact, а не от желания
заранее описать все agent frameworks. Начальный набор повторяет уже полезные
seams Scalens subscription bridge: typed native command/workflow, reasoning/effort, tool
allowlist, Skill Capsule activation, fresh/resume/fork lineage, compaction
events, subagent budget, liveness, model/subscription attestation и effective
sandbox/network policy.

### 10.2 Harness Invocation Plan

Sol создаёт один structural plan внутри Worker Brief до model spend:

| Field group | Минимальный смысл |
| --- | --- |
| Identity | Exact provider route, model, reasoning, harness, adapter и manifest digest |
| Native operation | `plain` либо Rust-allowlisted command/workflow ID с typed parameters |
| Resources | Tool allowlist, immutable Skill и Context Capsule activation, exact context inputs, typed Context Request path и structured output contract |
| Lifecycle | Fresh/resume/fork только с run-owned lineage; compaction, timeout, heartbeat, interrupt и result retrieval |
| Parallelism | Разрешённые subagent roles, total/concurrent budget и inherited authority |
| Authority | Safety Envelope digest, filesystem/network/process/credential boundary и required receipts |

Host Adapter преобразует plan в native API/CLI/RPC. Неотображаемое поле даёт
`unsupported` до запуска, а не ближайший более широкий режим. Adapter может
сузить plan, но не расширить его; read-only нельзя заменить writable, offline —
networked, pinned model — fallback chain. Command ID берётся только из
Rust-owned allowlist, привязанного к Manifest. Slash text из prompt, repository,
skill или Worker output остаётся данными.

После attempt Rust фиксирует requested и effective invocation, включая
`refused`, `fallback_attempted`, `silently_degraded`, `compacted`, resume
lineage и фактический fan-out. Resume неизвестного происхождения и
незафиксированная lossy compaction запрещают использовать outcome для policy
promotion даже если код затем прошёл отдельную приёмку.

### 10.3 Harness Usage Policy и attribution

Capability truth и рекомендация разделены. Sol-owned versioned Harness Usage
Policy отвечает, когда конкретный proven mechanism — structured output,
workflow, skill preload, subagent, resume или fresh context — должен улучшить
accepted outcome/cost vector. Rust enforcement эту рекомендацию не трактует;
он только валидирует Invocation Plan и сохраняет policy version.

Полный identity key записывается всегда, но sparse evidence не усредняется
слепо. Сначала измеряется variance повторов одной конфигурации, затем
используются paired contrasts: одинаковая task/Brief при двух Invocation Plans
или двух harness releases. Promotion требует наблюдаемого механизма,
comparable outcomes, counterevidence/holdout и Sol decision. Negative events
`unsupported`, `refused` и `silently_degraded` являются полезными evidence.
Количество использованных native features не является reward.

GEPA может позже оптимизировать текст Harness Usage Policy на frozen evidence.
Она не меняет Capability Manifest, allowlist, Safety Envelope, exact identity
или live policy и не выбирает harness для live task.

### 10.4 Первые harness candidates

- **Luna:** current H0 уже доказал read-only Codex CLI `0.148.0` → exact
  `gpt-5.6-luna` → `max` с ChatGPT auth и durable rollout identity. Это основной
  current Worker route, но не доказательство будущего H1 writable Cell или
  durable Job transport. Любой Hermes/Pi route отдельно доказывает no-fallback
  subscription identity и Safety Envelope.
- **Flash:** current H0 уже доказал flat DSH RC7 → exact
  `deepseek-v4-flash` → `max`, включая один отклонённый missing-sequence attempt
  и принятую fresh rework. Это второй current Worker route, но H1 всё ещё
  сравнивает viable harnesses на одинаковых Brief/Capsule/Cell contracts.
- **Muse:** OpenCode CLI `1.18.23` → Zen
  `muse-spark-1.2-contributor-free` → `xhigh` доказан как третий current
  read-only route. `xhigh` — максимальный exposed variant. Route принимает
  только явно public input, потому что provider может использовать prompts и
  completions для обучения будущих Meta models; временная нулевая цена не
  является постоянной policy.
- Harness может выиграть для task family или Invocation Plan class, не становясь
  глобальной оболочкой. Rich feature count и minimal core сами по себе не
  являются outcome.

Подробное source comparison находится в
[harness-aware orchestration research](../research/harness-aware-orchestration.md).

## 11. Default Support Profile и portable skills

**Default** означает, что пользователю не нужно каждый раз вспоминать нужный
support mechanism. Это не означает загрузить весь каталог в каждый context.
Sol выбирает role-specific profile, Skill Resolver материализует только exact
active Capsules, а receipt доказывает activation.

| Mechanism | Default placement | Решение |
| --- | --- | --- |
| **Ponytail** | Planner `full`, coding Worker `full`, Peer Critic `lite`, если slice не требует явно более exhaustive method | Default active portable Skill Capsule. Он сокращает speculative scope и workaround-driven architecture, но его собственные boundaries не позволяют упростить security, data-loss protection или required validation. Ponytail также остаётся positive portability fixture. |
| **Graphify** | Planner/research support при architecture, dependency, state-machine, cross-document или multi-agent complexity; обычный Worker получает bounded graph query или digest | Available by default, conditionally activated. Полный semantic extraction не запускается на trivial task и не даётся Worker как неограниченный fan-out/tool authority. Graph JSON сохраняет EXTRACTED/INFERRED/AMBIGUOUS provenance. |
| **RTK** | Shell/evidence edge после successful benchmark конкретного filter class | Не Skill Capsule и не prompt. Это default-on `EvidenceCompressionAdapter` только для promoted command classes; raw output/exit stay canonical and failure returns raw. До S03 real heterogeneous quality loop любые S02/E4 records только shadow/fixture evidence и не могут promote. |
| **Planning Intent diagnostics** | Всегда до Sol planning | Нативная versioned Planning Policy, seeded идеями Prompt Master; не дополнительный каталоговый skill в каждом run. |
| **Adaptive grilling** | Planning Intent Builder до acceptance Plan Artifact | Выявляет только настоящие unresolved product choices и заканчивается user-readable development-ready document. Не спрашивает то, что можно доказать из repository/capability evidence, и не превращает простой task в обязательное интервью. |
| **Plan checker и slicing discipline** | Всегда в Planning Gate; дополнительный model checker адаптивно | Borrowed behavior из phase-based research/plan/check и dependency-aware slicing, а не обязательная внешняя runtime dependency. |
| **Scalens subscription bridge** | Опциональный strong planning/challenge module | Host-bound skill, доступен только Sol-compatible surface; правильно отклоняется для Luna/Flash Builder и Peer Critic. |
| **Guardrail skills из davidondrej/skills** | Fixture/evidence layer | Dangerous-command corpus, handoff fields, read-only audit discipline и weakest-model testing входят в conformance suite. Regex hook никогда не считается sandbox или authorization. |

Skill Capsule использует Agent Skills как portable authoring format, exact
revision, private quarantine, complete referenced-file inspection, digest-bound
approval, host compatibility, read-only materialization и activation proof.
Ни presence в global catalog, ни symlink, ни model claim не доказывают
activation или immutability.

## 12. GEPA: место максимального impact

### 12.1 Приоритет surfaces

GEPA впервые подключается к **planning policy**, потому что upstream planning
ошибка размножает расходы всех Workers, Critics, tests и integration. Порядок
расширения лаборатории:

1. `PlanningIntentPolicy` — какие delivery constraints и acceptance dimensions
   добавить к неполному запросу, не меняя product intent;
2. `PlanPromptPolicy` и `SlicePolicy` — как получить minimum-sufficient план,
   исполнимый текущим Worker portfolio;
3. `ContextAssemblyPolicy` — какие approved contracts, invariants, test handles
   и source нужны slice без whole-repository preload; GEPA не меняет саму
   Domain Context Map или acceptance;
4. `WorkerBriefPolicy` — как формулировать exact assignment конкретному Worker;
5. `CriticPolicy` — как повысить precision/recall дешёвой cross-provider критики;
6. `HarnessUsagePolicy` — как использовать proven native operations exact
   model × harness combination; только после paired E0 evidence;
7. `PortfolioTopologyPolicy` — только после достаточного числа сопоставимых
   outcomes, потому что search space и attribution существенно сложнее.

Для `ContextAssemblyPolicy` context bytes/files не входят в GEPA reward.
Размер может только break tie после одинакового Product/Quality Contract,
eligible downstream outcome и всех relevant cost dimensions. Holdout обязан
содержать insufficient-Capsule negative cases, excluded-surface coverage и
late escaped defects; evaluator, повторяющий только train gates, недостаточен.

### 12.2 Offline protocol

Rust экспортирует frozen dataset manifest: trace IDs, policy components,
deterministic outcomes, Sol labels, costs, train/holdout split и evaluator
digest. GEPA запускается в pinned Python environment без credentials и live
state access. Если GEPA требует model proposal, вызов проходит только через
Rust-mediated approved Host Adapter и попадает в laboratory budget/receipt;
sidecar не знает API keys и не может выбрать billing route.

Output — textual component deltas плюс experiment manifest. Rust валидирует
schema, сохраняет candidate digest и выполняет regression/shadow evaluation.
Capability Manifest, native allowlist и safety facts не являются optimizer
input для mutation. Sol один выбирает promote или reject.

### 12.3 Shadow не может стать постоянным

Каждый experiment до старта получает конечные:

- comparable evidence/run boundary;
- wall-time и resource budget;
- holdout manifest;
- `decision_due` condition;
- target policy component и rollback version.

Числа не hardcoded глобально: они калибруются по baseline variance, но для
конкретного experiment всегда конечны и immutable. При достижении любой
границы state machine требует terminal `PROMOTED` или `REJECTED`. Продолжение
набора evidence создаёт новый experiment version, а не продлевает shadow
навсегда.

Rust-port GEPA остаётся post-MVP Value-Gated Rust Convergence candidate. Он
начинается только при наличии parity corpus и доказательства, что ownership
улучшит security, cost, latency, control или maintenance больше полной цены
порта.

## 13. Safety Envelope и friction learning

Effective authority — пересечение Plan Artifact, Slice, Worker Brief, active
policy, Skill/Context Capsules, ContextRequestPolicy, Harness Invocation Plan,
proven Capability Manifest,
Host Adapter и immutable product invariants. Worker не может расширить его
prompt-ом или локальным config.

Accepted ADR/foundation, Domain Context Map/Manifests, active policy и
GateBundles находятся в always-forbidden Worker write surface. Final validation
идёт в Sol-owned workspace over frozen source epoch + allowed Change Artifact,
а не доверяет test execution внутри Worker Workspace.

Envelope покрывает filesystem, processes, commands/tools, network,
credentials, CPU/RAM/process/disk/time budgets и external effects. Unknown
enforcement fail-closed. Codex/Luna и каждая Hermes/Pi/native OpenCode/Flash
combination проходят отдельные hostile probes; marketing sandbox label не
принимается как proof.

Runtime разделён на Agent Shell и Execution Cell. Shell держит exact harness и
approved subscription transport под отдельным Shell Containment Profile:
provider-only egress, no repository mount, no arbitrary tool/deploy access, no
unrelated Keychain access и evidence redaction. Rust broker направляет
file/process/build/test operations в Cell без provider и remote credentials. Sol
объявляет required isolation/workload properties; Rust выбирает самый дешёвый
proven backend, не ослабляя их: P0 process cell (`nono` — ведущий spike), P1
VM-backed OCI cell (Apple `container` — ведущий normal-code spike на текущем
macOS 26/arm64), P2 Lima/Tart-class dedicated VM только для
kernel/daemon/macOS/full-machine requirements.

Если harness должен жить внутри Cell, он видит только destination-bound egress
proxy, который добавляет provider authorization снаружи и не возвращает bearer
material. Не-брокеруемый built-in host tool или unproven provider transport
блокирует route; preferred native Codex не получает более слабое обещание.

Каждый denial, timeout, unreadable required file, missing tool, resource
exhaustion или sandbox failure создаёт Safety Friction Record. Sol различает:

1. правильное containment;
2. over-broad capability policy;
3. adapter/environment defect;
4. плохой plan/route, попросивший не того Worker сделать не ту работу.

Policy может стать уже или точечно шире только после comparable recurrence,
hostile regression probes и Sol promotion. Credentials, primary-workspace
protection, subscription billing, remote control и final authority не могут
быть «выучены прочь». Liveness использует heartbeat, observable progress,
inactivity и absolute resource budget, а не один короткий opaque timeout.

## 14. Workspaces, concurrency и integration

Run Baseline фиксирует разрешённое текущее source state, включая selected dirty
changes, не выполняя stash/reset/checkout в пользовательской директории. Каждый
Worker получает independent writable Git administration, temp, port namespace,
service state и result area. Полный clone является correctness fallback;
Ephemeral Sandbox или copy-on-write backend принимается только после parity
tests. Workspace storage и Execution Cell — разные seams: частный clone не
заменяет process/network/credential containment, а VM не определяет Git
integration semantics.

Scheduler использует leases, backpressure и measured resource limits. Цель
`10 Luna + 10 Flash` — stress test, а не стартовый default. Масштабирование
останавливается, если ухудшаются host quota, machine pressure, integration
latency, failure attribution, Sol review или total accepted cost.

Backpressure охватывает не только Worker/Cell resources, но и Adjudication
Queue. Dispatch не создаёт material work быстрее, чем текущий или заранее
запланированный fresh Sol Epoch может принять с per-artifact/per-finding
verdicts. Размер backlog, wait time, review-context pressure и batch setup
попадают в resource/cost ledgers и могут инициировать verified epoch handoff,
но не передачу authority Critic-у.

Worker-authored commits не являются результатом. Kernel захватывает Change
Artifact, Sol принимает его, а один Integration Queue writer применяет accepted
artifacts к последнему green Integration Epoch. Clean merge может вычисляться
native `git merge-tree`; conflict/regression не повреждает предыдущий green
epoch. Rust решает mechanics, Sol — semantic collision.

## 15. Evidence, RTK и compaction

Kernel независимо захватывает stdout, stderr, exit status, timings, structured
test artifacts, tree hashes и command identity. RTK может создать compact view,
но не запускает command, не выдаёт authority и не служит acceptance evidence.
Worker получает recovery handle; verifier читает raw/structured truth.

Archive работает через `EvidenceStore` contract, а не через знание локального
пути. Каждая запись обязана иметь `EvidenceNamespace`, content identity,
provenance, retention-policy version и redaction receipt. Local MVP реализует
один local tenant и один project namespace в embedded metadata store плюс
content-addressed artifact directory. Network sync и cross-project queries
отсутствуют. Contract уже включает manifest-bound export, dependency-aware
project deletion с receipt и optional encryption-key reference, чтобы team
backend не менял смысл Run/Policy artifacts.

Context Capsule payload, excluded-surface claims, Context Requests и friction
telemetry являются отдельным sensitive repository-structure redaction class.
Archive не сохраняет bearer/secret material и не экспортирует payload только
потому, что его digest нужен для provenance. Retained bytes, redaction/recovery
и storage growth входят в Cost Ledger и deletion dependencies.

Каждая операция получает `AccessContext { principal_id, deployment_id,
granted_namespaces, purpose }`; в MVP это одна constant local principal и
namespace check, а не user/account subsystem. Logical artifact digest считается
по canonical cleartext bytes. Encryption или keyed physical object names —
storage transforms: после authorized read backend обязан вернуть те же bytes и
проверить тот же logical digest, поэтому включение team encryption не меняет
Run/Policy identities.

Delete запрещён, пока active Run, accepted policy или unresolved audit ссылается
на evidence. Rust возвращает exact dependencies и разрешающий путь: close/cancel
run, retire/rollback/re-derive policy либо provenance tombstone с удалением
content. Tombstone сохраняет digest/namespace/retention/redaction identity,
помечает affected value claims `STALE` и применяет их predeclared stale
behavior; promoted policy не может молча продолжать опираться на удалённое
content. После снятия dependencies backend обязан завершить и проверить delete.
В H1 project deletion также retire/delete project-scoped derived policies;
перенос generalized lesson в другой namespace запрещён, потому что cross-
project learning выключен.
Никакой optimizer, compactor или storage adapter не может расширить
tenant/project/policy scope. Bearer credentials в Archive не попадают.

Никогда не lossy-compress:

- model/subscription/billing/quota proof;
- sandbox/capability/credential receipts;
- source, patch и artifact identity;
- authoritative test/security result;
- Git publication и deploy receipts.

Policy Memory имеет Working Set, Evidence Digests и recoverable Archive. Luna
или Flash могут дешёво предложить digest; Rust сохраняет ordering, provenance и
source IDs, Sol принимает policy-relevant meaning. Host context compaction
добавляется только как proven Host Adapter capability и оценивается на реальной
subscription economics, а не на чужом API прайсе.

Context Capsule не является ещё одной lossy compaction. Его Manifest сохраняет
public contracts, invariants, gate handles и source identities; dependency
implementation просто не preload-ится, пока published view достаточен. Typed
Context Request добавляет новый digest-bound addendum или инициирует replan.
Capsule payload, requests, unused material и accepted outcome записываются для
Context Friction/Architecture Return, но минимальный token count не является
reward.

## 16. Git Autopilot и внешние эффекты

### 16.1 Default authority

Project registration создаёт visible versioned Autopilot Authority Profile.
Первичный profile без per-action confirmation разрешает trusted Sol/Rust plane:

- branch/ref operations только в run/integration domain;
- coherent commits и safe compensation commits;
- compare-and-swap push на configured run/PR refs;
- create/update PR и merge после required checks и fresh branch-protection
  state;
- deploy через adapter, который возвращает prior deployment identity либо
  exact disposable target identity, health result и valid compensation handle.

Credentials доступны только effect adapter. Worker workspace не видит remote,
token, authenticated CLI state или deploy control socket.

### 16.2 Effect protocol

Каждый adapter реализует логический contract:

1. `inspect` — прочитать exact current target state;
2. `plan` — связать action с accepted artifact и authority profile;
3. `preflight` — проверить freshness, permissions, checks и compensation;
4. `apply` — выполнить один idempotent effect;
5. `verify` — независимо подтвердить target state;
6. `compensate` — применить заранее записанную обратную операцию;
7. `verify_compensation` — проверить восстановленный operational state.

| Effect | Default compensation |
| --- | --- |
| Unpublished run commit | Move/delete только run-owned ref; artifact остаётся в archive |
| Pushed commit | New revert commit и compare-and-swap push |
| PR create/update | Close, supersede или restore recorded head/base state |
| Remote merge | Checked revert PR/commit, затем полный gate |
| Disposable preview target | Delete exact deployment ID и verify unavailability |
| Promoted deployment target | Roll back к recorded prior deployment ID и health-check; post-MVP adapter class |
| Notification already sent | Необратимый residual явно остаётся в receipt |

Force-update чужой branch, release/package publication, billing/account/ACL
change, secret mutation и destructive shared data не получают default
«reversible» label. Они требуют отдельного product decision либо permanently
refused invariant.

### 16.3 Undo semantics

Команда пользователя «отмени последний commit/изменение» адресуется не к
случайному `git reset`, а к последней completed Effect Chain. Sol определяет
semantic scope, Rust строит reverse dependency order, выполняет compensation,
повторяет gates и объясняет product result и residuals. Для published history
используется revert, не скрытое переписывание истории.

### 16.4 Первый deployment adapter

Первый MVP adapter — Vercel Preview в отдельном test account/team и project без
production alias, production environment variables и production data. Пока
project-scoped credential enforcement не доказан, account/team separation
остаётся обязательной outer boundary. Adapter deploy-ит exact accepted artifact на уникальный preview, записывает
team/project/deployment ID и URL, проверяет artifact marker/health, а
compensation удаляет именно этот deployment и подтверждает, что URL больше не
обслуживается. Это проверка `create_disposable_target`, не разрешение production
promotion и не доказательство `promote_existing_target`. Для non-web project
capability просто отсутствует.

## 17. Open-source reuse и Rust convergence

| Capability | Initial strategy | Почему |
| --- | --- | --- |
| ACP v2 Rust SDK/schema | Preferred common SessionSourceAdapter protocol after exact capability conformance | Stable list/resume/close/delete/usage operations reduce adapter invention; ACP delete semantics are intentionally incomplete, so canonical registry and cascade policy remain ours |
| CatheadOwl/session-manager | Spike reuse of MIT Rust provider parsers, normalized read types, fork-tree fixtures and validated trash primitives | Closest cross-provider Rust code for Codex/OpenCode/Hermes/Pi; React UI and provider-file authority are excluded |
| Goose SessionManager | Spike extraction of Apache-2.0 Rust/SQLite migration, paging, search and cost seams | Mature embedded store reference; Goose conversation/domain types do not replace Workstream, closure or effect contracts |
| Codex app-server / OpenCode native sessions | First authoritative native SessionSourceAdapters | Native list/read/resume/fork/archive/status are stronger than file scraping; recursive/cascade delete remains Rust-gated |
| Agent Deck / Nimbalyst | Fleet, attention, workstream, search, archive and application UX fixtures | Mature interaction patterns without importing Go/tmux conductor authority or a large Electron/cloud surface |
| Memory Forge / termem | Narrow cross-provider browse/index references only | In-place transcript edits violate immutable evidence; termem had no declared reuse license at audit time |
| Agent Skills / skillfile / agnix / SkillSpec | Adopt format; spike crates/adapters и conformance fixtures | Не изобретать format/resolver, но сохранить Rust-owned trust и activation contract |
| Hermes Agent | First-class Flash harness candidate и source of fixtures | Богатый typed gateway, skills, subagents и sessions; fallback, mutable state, compression и agent-level policy требуют явного ограничения |
| Pi | First-class minimal Flash comparator | Прямой OpenCode Go/Flash Max source support и строгий RPC при небольшом core; нет встроенной permission boundary, поэтому outer sandbox обязателен |
| Native OpenCode | Direct Flash baseline | JSON events, commands, agents и exact advertised route без дополнительной оболочки; run-owned config и effective permissions должны быть доказаны |
| Native Codex | First Luna candidate | Structured output, JSONL, sessions, skills, subagents и sandbox controls; subscription/model/safety attestation остаётся E0/E1 gate |
| AOrchestra / LLMRouter / OpenFugu / MTRouter | Complete-plan, decomposition, routing и benchmark fixtures | Borrow `Instruction × Context × Tools × Model`, oracle-headroom и budget-aware evaluation; не импортировать API-oriented planner/router stack или его authority |
| ParetoBandit | Pinned offline/shadow slice-route ranker after frozen all-arm evidence | Useful budget pacing, forgetting и hot registry; API-dollar live exploration не моделирует subscription quota и не получает live authority |
| Phase-based research/plan/check workflows / Spec Kit / OpenSpec / Aider architect-editor | Planning behavior references | Borrow artifact/checker/split patterns, не импортировать fixed ceremony |
| GEPA | Pinned Python offline sidecar | Максимальная prompt/policy optimization value без Python live authority |
| ACE | Memory semantics и optional later offline experiment | Useful Generator/Reflector/Curator deltas; online curator слишком авторитетен |
| RTK | Pinned adapter benchmark, затем promoted filter classes | Богатый Rust filter/test corpus; global hooks, fail-open и lossy raw retention не подходят |
| Graphify | Conditional planning/research support и persistent evidence graph | Полезен при сложных связях; не нужен как всегда-on graph engine в kernel |
| nono / Apple `container` / Lima / Tart / native Codex sandbox | Tiered Agent Shell и Execution Cell candidates | P0/P1/P2 properties проверяются на машине; secrets не копируются в VM, ни один label не достаточен |
| Vercel CLI preview | First disposable remote deployment fixture | Только separate test account/team/project, unique preview ID, health proof и exact deletion; production promotion вне MVP |
| Native Git `merge-tree`, Worktrunk, Jujutsu | Git primitives, UX/undo fixtures, later backend comparison | Single-writer contract остаётся нашим; untrusted Worker не получает shared Git authority |
| Temporal / Restate / Gas City | Durability semantics и crash fixtures | Embedded journal проще MVP; external runtime добавляется только при measured multi-host need |

Любой последующий Rust port начинается с Convergence Candidate: exact licensed
sources, frozen parity tests, measurable improvement, lifecycle cost, abort и
rollback. Upstream monitor создаёт review candidate, но никогда автоматически
не меняет Rust behavior.

В MVP не портируется ни один router framework. Rust сразу владеет только
product-specific Feasibility Gate и resource/quota ledger. Первые post-MVP
Convergence Candidates — authority-adjacent deterministic seams: tool broker,
workspace/COW backend, journal и evidence index. Learned ranker остаётся
Sol-owned offline policy laboratory even if its execution implementation later
uses Rust; перенос алгоритма не переносит product judgment в kernel. RTK уже
написан на Rust и остаётся pinned upstream adapter, пока собственный fork не
даст измеримой lifecycle value.

## 18. Экономическая модель и измерения

### 18.1 Objective и порядок решений

Главная цель — **maximize accepted useful outcome while selecting the lowest
non-dominated total lifecycle cost, subject to immutable quality and safety
floors**. Это constrained optimization, а не деление двух выдуманных scalars,
не награда за минимальный call и не абстрактная максимизация качества.

Для route или mechanism `x` Rust сначала вычисляет допустимость:

```text
admissible(x) = QualityContract(x).passed
             && SafetyEnvelope(x).passed
             && authority_and_durability_invariants(x).passed
```

`admissible = false` исключает вариант независимо от низкой цены. Для допустимых
вариантов Rust строит outcome/cost vectors и
`LedgerComparison = dominates | dominated | unknown | sol_trade`. `dominates`
требует, чтобы ни одна declared relevant dimension не была хуже и хотя бы одна
была materially лучше. Unknown relevant dimension даёт `unknown`, если её
нерелевантность не была обоснована Sol до experiment. `sol_trade` обязан назвать
decisive dimension. Universal scalar не вводится до появления domain evidence.

### 18.2 Почему выбран multi-objective contract

| Вариант | Преимущество | Цена/сбой | Решение |
| --- | --- | --- | --- |
| Минимизировать cost после простого pass/fail | Просто реализовать и объяснить | Стимулирует слабые acceptance criteria и переносит дефекты в rework/rollback | Не использовать как product objective |
| Один weighted utility score | Удобно ранжировать автоматически | Веса выдумываются до baseline, скрывают quota/quality trade-offs и легко game-ятся proxy metrics | Допустим позже только внутри узкого calibrated Task Family |
| Hard floors + outcome/cost vectors + marginal-value gates | Сохраняет качество, показывает цену и допускает честное `unknown` | Требует paired evidence, Sol judgment и более богатого ledger | **Canonical strategy** |

### 18.3 Canonical measurement artifacts

1. **Product Quality Baseline + Quality Contract** замораживаются до route
   comparison и model spend. Baseline — versioned Sol-owned source minimum
   guarantees. Его ослабление/удаление guarantee создаёт
   `ProductBaselineRelaxation` с motivation, authority, affected criteria и
   expected result, начинает новый product cohort и делает затронутые value
   comparisons `UNKNOWN`; legitimate scope change возможно, скрытая экономия —
   нет. Contract содержит observable user outcome, acceptance criteria,
   immutable GateBundles,
   cross-provider Critic, Sol adjudication, severity boundary и immutable
   safety/authority/durability conditions. Он выводится из accepted Plan и
   Task Family floor; без established family действует product baseline, а
   family может только добавить требования. Criterion coverage связывается с
   discriminating evidence class; frozen rubric требует rationale и расходует
   Sol capacity. Все arms одного Mechanism Value Record используют один digest.
   Сужение даёт `QualityContractRelaxation`, делает comparison `UNKNOWN`
   и исключает run из promotion evidence.
2. **Cost Ledger** фиксирует planning, Worker, Critic, Sol review, subscription
   capacity/cooldown/opportunity, wall latency, machine/Cell, retries, rework,
   integration, effects, failure/rollback и amortized maintenance. Sol review
   также фиксируется как finite adjudication capacity/backlog. Quota не
   конвертируется в фиктивную API-dollar цену.
3. **Outcome Record** хранит accepted scope, first-pass acceptance, escaped
   defects по severity, clarification/rework/rollback, late intent/terminology
   correction, selected comprehension rung, user technical intervention,
   time-to-verified-usable result, observation window и
   `provisional | closed` status. Поздний defect ссылается на originating
   record. Subjective comparison фиксирует `blinded | order_randomized |
   unblinded` adjudication mode.
4. **Mechanism Value Record** связывает один optional mechanism с baseline,
   shared Quality Contract, cohort, causal hypothesis, полным marginal cost,
   outcome delta, uncertainty/counterevidence, `LedgerComparison`, scope,
   stale behavior, expiry и Sol decision.

Activity proxies — tokens, prompt bytes, lines of code, tests executed,
Critic findings, agent count, graph nodes и raw model scores — остаются
diagnostics. Они не считаются accepted value без downstream outcome.
То же относится к Capsule size, числу interfaces/contexts, generated cases и
mutation score: они помогают объяснить cost/coverage, но не доказывают
Architecture Return.

### 18.4 Cost ledger dimensions

- Planner/Sol/Opus/Luna/Flash calls, effective reasoning, subscription quota,
  cooldown, opportunity cost, Sol adjudication capacity, backlog и
  Verification Debt wait/expiry;
- Agent Shell/Execution Cell startup, cache, CPU/RAM/disk/process/network и
  broker overhead;
- Worker clarification, timeout, retry, repair и discarded implementation;
- Critic valid/false/missed findings и дополнительное Sol review time;
- plan detail used/unused, replanning, source retrieval и Sol Epoch handoff;
- Context Capsule preload/request/unused material, out-of-bound reads,
  cross-context churn, abstraction/API/compile/migration и contract/test
  maintenance; request/addendum storage/redaction and Sol decisions;
- GateBundle preparation, independent negative-fixture authorship, generator/
  mutation/model runs, flake diagnosis/quarantine and final validation workspace;
- RTK/Graphify/Skill Capsule preparation, raw recovery и maintenance;
- integration conflicts, queue wait, validation, publication, compensation и
  failure recovery;
- policy experiment, holdout, audit, release revalidation и Rust/upstream
  maintenance;
- distribution/tails and failure probability, не только average.

### 18.5 Marginal Value Gate

Для optional mechanism применяется один алгоритм:

1. Зафиксировать hypothesis: какой downstream outcome должен измениться и
   почему именно этот mechanism способен его изменить.
2. Зафиксировать simplest admissible baseline, Quality Contract, comparable
   cohort, attribution method, uncertainty/equivalence margin, budget и
   terminal decision condition.
3. Выполнить paired run или другой заранее обоснованный comparison. Для learned
   routing MVP разрешён только frozen slice corpus, где реально исполнены все
   arms; complete-plan counterfactual claims запрещены.
4. Посчитать полный marginal ledger, включая Sol review, maintenance и failure,
   а не только model call.
5. `PROMOTE`, если material accepted outcome вырос больше uncertainty и
   marginal cost оправдан, либо baseline получает `dominated` при equivalent
   outcome по заранее frozen dimensions.
   `NARROW`, если эффект существует только в scoped cohort. `REJECT`, если
   baseline доминирует или headroom отсутствует. `UNKNOWN` может продолжаться
   только до immutable experiment boundary.
6. Привязать решение к exact model/harness/adapter/policy/environment releases.
   Record заранее задаёт `stale_behavior = hold_active_bounded |
   narrow_to_scope | disable_until_reconfirmed`. Material change переводит его
   в `STALE` и требует terminal `revalidate | pin_prior_proven_release | retire`.
   Identity/billing/quota/safety/capability evidence при stale всегда fail-
   closed независимо от value-policy behavior.

`PROMOTE` требует closed observation window либо deterministic outcome signal.
Если outcome остаётся provisional или subjective delta размечена unblinded Sol,
такое evidence самостоятельно даёт только `NARROW`/`UNKNOWN`; promotion требует
дополнительного independent evidence или randomized/blinded comparison.

Hard safety, authority, durability и baseline quality mechanisms не удаляются
по этому gate. В частности, authoritative tests, heterogeneous cheap Critic и
Sol adjudication обязательны для каждой material работы. Gate управляет
добавочным planner/challenge, числом Workers, extra Critic pass, native harness
feature, delegation depth, Graphify activation, RTK filter, GEPA candidate и
более тяжёлым, чем требует Envelope, backend.

### 18.6 Quality saturation, а не maximum-quality ritual

Качество выше floor имеет product value только когда оно доказанно снижает
escaped defect/rework/rollback/user effort, ускоряет accepted delivery,
закрывает дополнительный accepted scope или уменьшает consequential
uncertainty. Дополнительная проверка останавливается, когда эти outcomes больше
не меняются за пределами uncertainty. Higher model score или более длинный
review без такого эффекта не оправдывает cost.

Один universal «risk mode» не заменяет базовый loop: tests + heterogeneous
Critic + Sol остаются всегда. Risk/impact влияет только на optional evidence —
например, нужен ли второй strong planner, independent implementation,
дополнительный security gate или P2 Cell.

### 18.7 Mechanism hypotheses, которые обязаны быть проверены

| Mechanism | Полезный outcome | Полная цена, которую нельзя скрыть | Первый value gate |
| --- | --- | --- | --- |
| Strong planner / Opus | Меньше plan defects, replan и Worker waste | Strong quota, latency, Sol fusion/review | Paired accepted plans на comparable tasks; scope trigger либо no gain |
| Heterogeneous cheap Critic | Меньше escaped defects и Sol search | Critic call, false findings, extra review | Valid/missed/false severity + Sol time против no/additional-critic control |
| Ponytail | Меньше unused scope и overengineering | Skill/context/possible under-design | Accepted scope and rework with unchanged Quality Contract |
| Graphify | Быстрее/точнее relational planning | Extraction, storage, retrieval, semantic error | Conditional graph vs source-only planning on relational cohort |
| RTK | Меньше context/quota/latency без потери truth | Filter runtime, recovery, maintenance, compression errors | Raw vs compact per filter class, exact recovery, Worker/Sol outcome |
| GEPA | Better planning/brief/critic policy | Dataset, proposal calls, holdout, Sol promotion, drift maintenance | Frozen component-level experiment ending `PROMOTED` or `REJECTED` |
| Native harness feature | Better structured outcome or lower lifecycle cost | Sparse cohorts, adapter/probe/upgrade maintenance | Same exact model/Brief with paired Invocation Plans |
| Extra Worker / route portfolio | Accepted speed/quality or lower failure cost | Quota, Cell, integration, Critic/Sol review | Stepped topology; stop at non-positive marginal accepted value |
| Delegation level / coordinator | Меньше source search/context/rework либо больше accepted quality | Coordination calls, relay assembly, waiting, descendant integration and Sol review | Same Quality Contract against the simplest admissible shallower topology; keep, narrow, remove or bounded experiment |
| Context boundary / contract / property suite | Меньше context search, blast radius, defects и Sol rework | Manifest/trait/API/compile/migration, generator/triage и maintenance | Same Quality Contract: Context Capsule + fitness path против simpler concrete/source baseline; keep, merge or remove by Architecture Return |

### 18.8 Economics Review

Economics Review объединён по evidence, но не authority, с Policy Maintenance
Review. Trigger — накопленный mechanism signal, unexplained cost drift,
release change, repeated quality regression или backstop по relevant runs/time.
Review обязан закончиться `KEEP`, `NARROW`, `REMOVE` или новым конечным
experiment. Yield — подтверждённая экономия или product outcome, а не число
сгенерированных предложений. Repeated release revalidation cost принадлежит
ledger самого mechanism и может закончиться pin still-proven prior release или
retirement вместо вечного confirmation backlog.

Каждый adaptive gate хранит statistical readiness method, observable noise,
target uncertainty/interval либо sequential stop rule, counterevidence и
maximum resource boundary. Конкретные числа появляются после baseline
distribution и затем неизменяемы внутри experiment version.

## 19. Контракт перехода: planning baseline → MVP → полный продукт

Архитектура развивается по capability horizons. Переход определяется
доказательствами, а не количеством написанных модулей.

| Horizon | Что реально работает | Что остаётся выключено | Exit evidence |
| --- | --- | --- | --- |
| **H0 — Accepted spine + current Preview/P00/learning proofs (сейчас)** | Accepted v4/IA-0001–0003, ADR, current Scalens substrate, Session Command Center Preview, accepted real repeat через bounded `scalens p00`, P00 evidence/review/local-Git contracts и namespaced current-Scalens `record/select/prepare/settle/evaluate` seam с bounded Candidate Lesson trials | Durable H00 transport, autonomous model/Worker execution inside `scalens p00`, Rust scheduler/AccessContext, full S08 lifecycle/Active Policy/GEPA/routing promotion, full Git Autopilot and deploy | P00 repeat и current learning gates приняты; Product Alignment/model/Critic/Sol stages остаются внешними, H1 требует отдельной authority, а bootstrap proofs не заменяют H00/S00–S10 |
| **H1 — Session-aware local closed-loop MVP** | Ранний Scalens subscription bridge hardening; один local user/project with Workstream/Session command center; две exact heterogeneous E0-proven routes без навечно закреплённых model roles; accepted plan; Context Capsule; Shell + Cell; tests + heterogeneous Critic + Sol; journal; integration; Git/PR + disposable preview; closure/project memory; namespaced Archive; terminal GEPA decision | Cloud/team/mobile sync, cross-project learning, production deploy, automatic Sol rotation, universal harness, automatic framework ports | E3 + H00, E10 + S00, S01–S10 and required E0–E2/E4–E9; Battleship external pilot; Quality/fitness/session lifecycle contracts pass; no zero-tolerance event; one complete Economics/Architecture Return Review |
| **H2 — Reliable local product** | Installer/upgrades/migrations; several project namespaces without shared learning; richer search/activity/economics UI; proven additional adapters/task families; adaptive but bounded policies and recovery | Organization tenancy and implicit cross-project learning; unproven production effects | Repeated real-user cohorts, archive/delete/recovery drills, release revalidation, positive mechanism records and support burden within budget |
| **H3 — Team product** | Authenticated multi-user deployment adapter, tenant-isolated storage/keys, roles/audit/export/deletion, policy namespaces, optional explicit cross-project cohorts, multi-host scheduling and separately approved production effect adapters | Default sharing of private evidence, optimizer authority, automatic unsafe convergence | Threat model, tenant isolation and deletion proofs, migration rehearsal, admin/user product decisions and per-adapter compensation gates |
| **H4 — Continuous convergence** | Valuable upstream mechanisms may be wrapped, combined or ported to Rust with parity and lifecycle advantage; new Workers/harnesses compete by evidence | Rust rewrite quotas, automatic upstream merge, permanent model roles | Per-candidate Convergence Gate and continuing marginal-value evidence |

### 19.1 H1 boundaries and their current consumers

`Boundary` здесь не означает обязательный Rust trait. Concrete module/function
остаётся default, если current isolation/test/substitution need не требует port.

| Boundary | Current H1 consumer и rule-5 value | Minimum H1 physical form |
| --- | --- | --- |
| `SessionSourceAdapter` | S00 must normalize ACP/Codex/OpenCode discovery/lifecycle while preserving native cascade and unsupported states | Consumer-owned Rust port, two real native adapters and deterministic fake/parser fixtures |
| `ProjectMemoryQuery` | S00/S01 must retrieve accepted closure knowledge without automatic raw-transcript preload | Concrete Planning API over immutable registry/evidence views; no vector/plugin seam in H1 |
| `ApplicationPresentation` | Product Owner chose a full local application while product/domain authority must remain in Rust | Replaceable typed command/read-model boundary and one Rust-native presentation implementation; non-Rust UI needs explicit approval |
| `HostAdapter` | E0-selected exact heterogeneous routes isolate volatile harness/provider identities and require substitution contracts | Consumer-owned port plus real route adapters |
| `ContextAssembler` | S02 must assemble/prove one Capsule independently of harness prompt loading | Concrete Planning module API; trait only after second implementation or deterministic fake need |
| `ExecutionCellBackend` | Credentials/trust containment and hostile fake must not leak into Slice semantics | Narrow consumer-owned containment port, one real backend plus test double |
| `EvidenceStore` + Namespace | Restart/export/delete/migration fixtures need storage substitution and provenance isolation now | Narrow storage port, one local backend plus deterministic test backend |
| `EffectAdapter` | Git and Vercel test targets require target-specific apply/verify/compensate conformance | Effect contract with scoped concrete adapters |
| `PolicyLaboratory` | Python GEPA process is an authority/trust boundary from live Rust policy | Process protocol/adapter; no optimizer plugin framework |
| `SkillResolver` | Same approved Capsule must activate/refuse across viable harnesses | Concrete resolver plus host activation adapters/contracts |
| `EconomicsEvaluator` | S01/E9 need canonical ledger calculation, but no second evaluator exists | Concrete Improvement module, **no trait/plugin seam in H1** |

H1 implements only the physical separation justified in the last column.
Agent-Native Project Baseline assembly and Leverage Portfolio evaluation start
inside the concrete `context`/`economics` modules; ADR-0032 does not justify a
new audit service, plugin framework or trait in H1.
Conformance fixture or current trust boundary is a real consumer; a future-only
alternative is not. S10 applies Architecture Return and may inline/merge a seam
when containment and tests survive more cheaply. A second implementation is
added only after evidence; interface stability is proved by consumers, not
empty abstractions.

### 19.2 Compatibility rule

Later horizons may add adapters, namespaces, policy components and stronger
receipts. They may not reinterpret an existing artifact digest, grant a Worker
authority, let an optimizer promote itself, make archived evidence globally
visible, or weaken a frozen Quality Contract. Schema evolution uses explicit
versions and migrations; an unsupported old artifact stops with a typed error.

Полная разбивка по агентам, write ownership, demos, stop/replan и economic
hypotheses находится в
[Worker Orchestration executable build plan](worker-orchestration-executable-plan.md).

## 20. Evidence gates до dependency или policy promotion

Эти gates уменьшают риск и завершаются executable conformance evidence, а не
README comparison. Большинство проходят до соответствующего runtime dependency;
E7b намеренно идёт после S03, потому что real all-arm routing evidence не может
существовать раньше двух доказанных Worker paths:

| Gate | Доказательство | Решение после gate |
| --- | --- | --- |
| **E0 — Host + harness identity/capability** | Current exact route candidates from the dispatch-time manifest; model/release/reasoning/quota/billing, no silent API-or-fallback, structured control, common minimal invocation subset (`plain`, tool allowlist, Capsule activation, receipts), requested/effective plan и degradation | Выбрать exact Worker A/Worker B routes + common subset или отказать комбинациям; current Luna/DeepSeek/Ox evidence остаётся candidate evidence, а не навсегда закреплённой ролью |
| **E1 — Shell + Execution Cell** | Отдельные hostile probes Shell Containment (provider-only egress, no repo mount, Keychain isolation, redaction, tool broker) и Cell filesystem/network/credential/process/mount/resource/crash probes; nono P0 и Apple `container` P1 source candidates, startup/cache cost | Promote один доказанный Shell+Cell route; второй backend/P2 реализуется только по measured requirement либо slices сужаются |
| **E2 — Durable journal** | Sol-owned GateBundle with generated crash/interleaving properties, independent seeded illegal transitions, replay/flake policy, heartbeat loss, duplicate delivery, cancellation and artifact recovery | Подтвердить embedded design and discriminating state model or show need for another runtime |
| **E3a/E3b — Scalens subscription jobs** | E3a deterministic credential-free fixture уже доказывает durable identity/state; E3b требует один отдельно разрешённый real ChatGPT.app same-job disconnect/reconnect record с app/build/config/rollback digests и Sol verdict | Только accepted E3b открывает R04; H00 всё равно требует отдельной scope authority. Synthetic client и longer synchronous timeout не проходят |
| **E4 — RTK quality/economics** | Frozen raw-vs-compact tasks, exact recovery, Worker quality, Sol effort, latency и real quota evidence | Promote отдельные filter classes или оставить raw |
| **E5 — Autopilot effects** | Test remote + separate Vercel test account/team/project, unique preview identity, credential scope, race/freshness, idempotency, exact deletion compensation и residual reporting | Зафиксировать `create_disposable_target` capability либо оставить deploy disabled; production promotion остаётся отдельным adapter class |
| **E6 — Harness utility/economics** | Paired runs одной exact model identity через viable harness candidates и common minimal subset; затем mechanism-specific variants только для viable winner, repeated-run variance, accepted quality, Sol effort, latency, quota и maintenance cost | Принять scoped harness/operation policy или оставить несколько routes; provider/model names остаются manifest data, не source roles, и три полных adapters заранее не строятся |
| **E7a — Manual Sol handoff** | Embedded journal, two scripted Sol Epochs, source-verified Capsule, lease/vacancy and omitted-decision control cases; no real Worker route required | Freeze manual exclusive handoff for S01; automatic rotation trigger remains post-MVP policy |
| **E7b — Slice routing evidence** | After S03: frozen slice corpus where every viable Worker × harness × Cell × validation route is actually executed, deterministic feasibility rejection, oracle headroom and conservative baseline vs shadow ranker | Keep Sol baseline or promote only scoped slice ranking for S08/T13; complete-plan observations stay descriptive |
| **E8 — Local Evidence Archive contract** | Namespace + AccessContext isolation, lifecycle properties, export/delete/migration, logical digest transform, negative cross-project query, plus Context Capsule/friction payload redaction/retention/storage-cost class | Promote one local backend behind `EvidenceStore`; cloud/cross-project remain unsupported without team gates |
| **E9 — Economic contract** | Product Quality Baseline/relaxation, shared Quality Contract digest, complete Cost/Outcome/context/architecture records, LedgerComparison, observation/bias/expiry, compile/API/migration/storage maintenance and one removal case | Freeze schema/decision algorithm; reject proxy-only, hidden baseline/contract relaxation, provisional outcome or context/test/interface reward |
| **E10 — Session-source lifecycle** | Pinned ACP/Codex app-server/OpenCode schemas and parser fixtures; list/read/resume/fork/close/archive/delete capability matrix; parent/descendant, active-job, worktree/effect/recorded-knowledge/unknown-content cascade, forget-registry/system-trash/provider-delete and adapter-drift negative cases | Freeze common SessionSourceAdapter and two native adapters for S00; unsupported/unknown stays visible and no destructive fallback is inferred |

## 21. MVP roadmap: вертикальные slices

Численные thresholds не угадываются заранее. Каждый slice сначала фиксирует
baseline distribution, затем freezing конкретного bounded policy становится
частью его exit gate.

H00–S02 bootstrap-ят ещё не существующий kernel через Sol-owned immutable files,
digests and deterministic gates outside Worker writes. Scope/authority,
Quality Contract, acceptance, source epoch, blast radius, budget and provenance
retain full semantic force; missing runtime enforcement is recorded as
`bootstrap_external` with an exact verifier, never as a relaxed
`not_applicable`. Another provider challenges material work and Sol manually
adjudicates it. These runs are not retroactively represented as kernel-enforced
after S01/S02 migrate the artifacts.

### P00 — One real Proof Slice to a checked local commit

`risk: high` · `depends: [accepted v4, current qualified Scalens substrate]` ·
`does_not_satisfy: [H00, S00–S10]`

Before model spend a trusted host captures Git/source status and creates an
immutable isolated baseline of HEAD plus admissible tracked, staged and
nonignored untracked state. It proves the primary checkout remains unchanged.
The initial implementation reuses the already tested legacy isolated-worktree
snapshot semantics and dirty-tree cases as evidence for one thin provider-
neutral seam; it does not import Scalens subscription bridge authority or create a second
workspace framework.

Sol completes a proportional Product Alignment and accepted plan, then chooses
the smallest economically justified finite topology. Each coordinator,
executor and Critic receives the current required `ponytail` and `orch-worker`,
minimum-sufficient Context Capsule, relevant failure/lesson handles, exact
identity and bounded authority. Triggered actors produce Understanding
Receipts before execution. One real repository task produces a Change
Artifact, external deterministic checks and a cheap independent Critique.
One confirmed defect may enter one bounded repair; all affected checks rerun
before Sol adjudication.

After Sol acceptance the trusted Git stage creates a collision-safe local
`codex/...` ref and one checked commit above the immutable snapshot baseline.
It never pushes, opens/merges a PR, deploys, edits the primary checkout or asks
the user to choose Git mechanics. Closure records result, commit, checks,
Critic findings, repair, unresolved work, complete cost and one learning
Observation. A typed terminal failure with durable evidence is honest failure,
not successful proof.

**После этого:** one current Scalens path has delivered accepted useful work to a
local commit without user Git babysitting. No H1 runtime or depth policy is
promoted from this single observation.

### H00 — Scalens subscription job hardening

`risk: high` · `depends: [E3]` · `precedes: [S00]`

Current TypeScript bridge получает durable delegation ID before spawn,
queued/started/progress/heartbeat/completed/failed/cancelled states, bounded
log/result retrieval, reconnect, reconciliation and versioned liveness policy.
All exact Opus 5, Claude.ai Max subscription-only, quota, sandbox, worktree and
Sol-validation gates remain unchanged. Crash/disconnect tests prove that the
same completed result is retrieved without resubmission. This slice may be
released separately after explicit planning-only scope permission; it does not
pull Worker Orchestration runtime into current Scalens subscription bridge.

Bridge-owned storage records content class, byte usage, integrity, redaction
and explicit cleanup. It never stores credentials/OAuth or a redundant raw
prompt, never silently expires an unretrieved terminal result, and fails closed
or requests reviewed cleanup at its bounded quota. Exact long-term retention is
not silently chosen by H00.

**После этого:** planning/challenge work is observable and recoverable; a Rust
rewrite remains a later Convergence Candidate.

### S00 — Local application and cross-harness Session Manager

`risk: high` · `depends: [H00, E10]`

One Rust local application opens a project, imports/discovers real Codex and
OpenCode sessions through proven native adapters, and normalizes
Project/Workstream/Run/Session/Job/Artifact identity plus typed lineage. A
deterministic adapter proves unsupported/unknown behavior. The app supplies
active/attention/archived views, local full-text search, read/resume/fork/close,
duplicate-intent options, Session Closure Receipt and selective Project Memory.

Legacy records begin `workstream = unassigned, closure = missing`; grouping is
a reviewed proposal and unknown knowledge blocks provider delete. Discovery/
search can span parser-backed Hermes/Pi/Claude sources, while each mutation remains
disabled until its exact adapter proves it. During `AuthorityVacant` the app is
a read/search/export recovery console rather than a second orchestrator.

Archive follows the accepted raw-history ownership choice and never
auto-resumes. Delete fixtures include a
Codex descendant cascade, an OpenCode recursive child, live job, dirty
worktree, effect dependency and sole unresolved-decision owner. Rust blocks
unsafe cases, shows exact cascade/residuals and distinguishes
`forget_from_registry`, `move_to_system_trash` and `provider_delete`. The
presentation uses a replaceable typed boundary and one Rust-native
implementation; any non-Rust UI is a separately approved decision.

**После этого:** one user can manage 50–60 sessions without transcript preload;
Product Alignment and Worker execution still begin only in S01/S02.

### S01 — Durable aligned and planned run

`risk: high` · `depends: [S00, E2, E7a, E8, E9]`

Пользовательский task сначала получает Sol-authored Intent Demonstration:
plain-language Decision Card, useful outcome, actions/non-actions, plausibility,
scenarios/states/exceptions, observable done, disconfirmation и secondary
technical detail. Jargon-only, open decision-bearing Terminology Debt и generic
assent fixtures остаются blocked; meaningful Product Owner correction,
scenario/consequence choice, deliberate accepted unknown или response после
reversible artifact создаёт внешний receipt, связанный с accepted Alignment
digest. Fixtures доказывают cheapest-sufficient evidence ladder: simple
reversible change не проходит длинную ceremony, difficult-to-reverse effect не
проходит на одном объяснении.
Затем adaptive grilling/Intent Builder строит user-readable one-slice Plan
Artifact, Gate замораживает его, Run Journal
создаёт reconnectable run и scripted no-op Worker Attempt. Source-verified
Handoff Capsule вручную передаёт authority fresh Sol Epoch без split brain;
challenger не может получить lease, а expired lease создаёт `AuthorityVacant`.
Disconnect/restart не теряет status или result. Journal использует scripted
control-process fake, не Worker Attempt; S01 выпускает non-dispatchable Work
Packet Draft, а первый Worker packet/Capsule появляется в S02.
Slice создаёт provisional Domain Context Map v0, но замораживает только реально
потребляемые S01 Planning + Identity/State Kernel contracts, Invariant Catalog
и GateBundle. Manifest/Capsule будущего Execution Context не создаются до S02.
На той же реально потребляемой поверхности S01 создаёт первый bounded
`control_plane` Agent-Native Project Baseline, Audit Scope Manifest и validity
receipt; он не сканирует весь будущий продукт и не выводит readiness score.
Generated state-machine properties проверяют replay, exclusive lease и handoff
interleavings против независимо frozen seeded bad transitions.

**После этого:** Product Alignment и plan переживают restart/handoff; первый
real Worker всё ещё не dispatch-ится до S02 и отдельного окончания
planning-only phase.

### S02 — One real Worker proves a contained fixture path

`risk: high` · `depends: [S01, E1]`

Одна доказанная Luna или Flash route получает common minimal adapter subset,
private Workspace и credential-free Execution Cell, one Brief in a disposable
fixture repository,
minimal Skill Capsule, proven Harness Capability Manifest, typed Invocation
Plan и Safety Envelope, меняет узкое поведение, проходит authoritative test,
возвращает effective/degradation evidence, Change Artifact, Quality Contract,
Cost Ledger/Outcome Record и получает Sol verdict. Пока второй real route не
готов, Peer Critic заменён scripted fixture, поэтому Attempt обязательно имеет
`fixture_only/critique_substituted` и технически не может войти в Integration
Queue, publication или policy/economic promotion evidence. Это conformance
proof path, а не исключение из material quality floor.
Worker получает только Context Capsule; HostAdapter и ExecutionCell ports
имеют consumer-owned common-subset contract tests, а недостаток contract
возвращается typed Context Request.
Work Packet имеет author-independent acceptance oracle, finite Attempt budget,
maximum blast radius, rollback/compensation, exact Worker/model/harness
identity, declared Attempt authority, evidence-provenance policy и
no-known-human-dependency proof; unexpected decision возвращает typed stop, а
не background wait или Worker guess.
Negative insufficient-Capsule fixture с пропущенным mapped invariant обязан
быть отклонён coverage/fitness до доверия Worker; GateBundle и final validation
живут вне Worker Workspace. S02 также сохраняет paired descriptive baseline
Capsule path vs whole-module source path при одном fixture contract; promotion
возможно только после real S03 quality loop.
До первого fixture Worker dispatch Sol/Rust проецируют из уже нужных source
facts fixture-scoped Agent-Native Project Baseline, Audit Scope и validity
receipt, которыми Work Packet удовлетворяет общий dispatch contract.
Та же fixture доказывает audit schema на over-engineered Leverage Candidate и
на case, где `NO_CHANGE`/narrower action является правильным решением; audit не
может превратить fixture-only outcome в promotion evidence.

**После этого:** один дешёвый Worker доказанно доставляет реальное изменение
fixture, не касаясь пользовательского checkout и не принимая себя сам; первый
material product Change Artifact становится допустим только после S03.

### S03 — Heterogeneous work and peer criticism

`risk: high` · `depends: [S02, E0, E1]`

Подключается второй provider route. Luna и Flash меняются Builder/Critic ролями
на frozen cases; tests, Critique Artifact и Sol Adjudication Record различают
valid, false и missed findings. После corpus fixtures один narrow real project
Change Artifact впервые проходит полный material loop и становится eligible
для Integration Queue. Portfolio registry умеет добавить новый exact Worker
без изменения kernel semantics.
Один conformance portfolio доказывает substitution общего typed route surface;
Critic видит immutable contracts, gates и artifact, но не Builder workspace или
private implementation соседнего context.
Для real source epoch из уже нужного Planning/dispatch evidence до material
Work Packet создаются первый `target_project` Agent-Native Project Baseline и
Audit Scope/validity receipt; bounded Leverage Portfolio может завершаться
рядом с loop. Они не переносят control-plane contexts в target, не требуют
второго broad scan и не блокируют narrow requested change, если Quality
Contract не доказывает structural prerequisite.

**После этого:** каждая material работа получает дешёвый cross-provider second
view, а Sol видит, насколько эта критика действительно помогла.

### S04 — Parallel isolation and single-writer integration

`risk: high` · `depends: [S03]`

Несколько independent slices получают leases и private Git administration.
Kernel captures Change Artifacts, Integration Queue создаёт ordered green
Epochs, а conflict/regression оставляет last-known-good неизменным. Scripted
stress подтверждает отсутствие shared mutable state; real concurrency растёт
только по resource evidence.
Generated interleavings проверяют lease/ownership, dependency ordering,
idempotent replay и невозможность advance non-green Epoch; minimal seeds
сохраняются как evidence.

**После этого:** параллельные Workers сходятся в один проверенный candidate без
branch/worktree вопросов пользователю.

### S05 — Default Git Autopilot to PR

`risk: high` · `depends: [S04, E5]`

Sol принимает Integration Candidate, Effects Manager создаёт coherent commits,
push-ит compare-and-swap ref, создаёт/обновляет PR и выполняет check-governed
merge по default Authority Profile. Activity/receipts видимы; plain-language
undo выполняет проверенную compensation chain.
State/sequence contracts покрывают duplicate keys, stale refs, crash boundaries
и compensation без предположения, что published history можно стереть.

**После этого:** нетехнический пользователь получает merged change без Git
диалогов и может попросить систему отменить его.

### S06 — Reversible deployment

`risk: high` · `depends: [S05, E5]`

Vercel Preview adapter в separate test account/team/project реализует inspect, plan,
preflight, apply, verify, compensate и verify-compensation для exact unique
deployment ID. Production alias/data/secrets исключены; deletion receipt и
health/unavailability check обязательны.
Model/property scenarios генерируют допустимые apply/retry/failure/compensate
последовательности и требуют exact-target operational result.

**После этого:** accepted change автоматически доходит до проверяемого
окружения и возвращается к предыдущей версии по одной product-команде.

### S07 — Default Support Profile

`risk: medium` · `depends: [S03, E4]`

Skill Capsule path доказывается на Ponytail (portable success) и Scalens subscription bridge
(host-bound rejection). Planner получает conditional Graphify evidence, Worker
— только role-relevant exact skills. RTK работает shadow на promoted-candidate
command classes, сохраняя raw recovery.
RTK, Ponytail и Graphify представлены отдельными Leverage Candidates с exact
reuse boundary, upstream strategy и lifecycle verdict, а не одним Default
Support Profile adoption score. Portfolio-wide `NO_CHANGE` допустим, если ни
один candidate не доказал actionable headroom.
Property suites проверяют immutable Skill/Context Capsule и round-trip exact raw
evidence для каждого RTK filter class; compact output не является oracle.

**После этого:** Sol просит skill по имени, fresh Worker получает exact approved
method без пересказа и без всего глобального каталога.

### S08 — Reversible learning memory

`risk: medium` · `depends: [S03, S04, E6, E7b, E8, E9]`

Run outcomes создают Planning Evaluation и Adjudication Records, namespaced
local Archive с export/delete receipts, three-level
Worker/Planning/Harness Usage Policy, Candidate Lessons, comparable-cohort
queries, Working Set/Digests/Archive и Sol Promotion Gate. One run не меняет
live behavior.

Lifecycle policy использует durable states
`candidate → trial → default → guard → retired` и computed flag `stale`.
`default` требует независимых accepted attempts и holdout без lesson.
`guard` допустим только для safety/correctness invariant с deterministic
counter-probe. Один success не продвигает lesson, а Worker/optimizer не может
продлить собственный expiry.

Каждый lesson связывает applicability predicate, evidence epoch, dependencies,
expiry, revalidation oracle и stale behavior. Stale prompt/default перестаёт
выбираться до revalidation. Stale safety guard fail-closed блокирует
затронутую operation/route до atomic replacement или повторного доказательства.

Generated namespace/provenance/lifecycle sequences доказывают, что Worker,
Critic, compactor или optimizer не могут accept/promote, а deletion/expiry не
оставляют активную policy на потерянном evidence.

**После этого:** повторяющиеся Builder, Critic и planning patterns видны и
могут улучшать будущие задания без cargo cult.

### S09 — First bounded GEPA decision

`risk: medium` · `depends: [S08]`

Pinned Python GEPA получает frozen cohort и holdout для первого
`DecisionCardPolicy` component: translation, disconfirmation и proportional
evidence selection при неизменном intent. Corpus содержит понятное recognition,
jargon-only accidental assent и unnecessary-ceremony cases. Approval rate,
term count и reading score не являются promotion outcomes без downstream late-
correction/rework/friction evidence. Experiment имеет конечные evidence/time/
resource boundaries, проходит shadow/regression и заканчивается записанным Sol
promote/reject.
Properties фиксируют credential/live-state isolation, holdout immutability и
невозможность change-product-meaning, vocabulary exam, generic-assent reward,
self-extension или self-promotion лаборатории.

**После этого:** продукт доказал не просто накопление traces, а полный путь от
реальных outcomes до обратимого улучшения planning policy.

### S10 — Measured portfolio scaling

`risk: medium` · `depends: [S04, S08, E9]`

Scheduler, adapters, workspace backend, journal и integration проходят
failure-injection и stepped concurrency. Stress target доходит до scripted
`10 + 10`; real Workers увеличиваются только пока marginal accepted value
превышает quota, machine, integration и Sol-review cost. Кривые отдельно
показывают Sol adjudication capacity/backlog, review-context pressure и цену
verified epoch handoff; scheduler применяет к ним тот же backpressure.

Первый Economics Review также обязан найти хотя бы один optional mechanism и
закончить его `KEEP`, `NARROW` или `REMOVE` на полном ledger, доказав, что
экономический контур способен уменьшать ceremony, а не только добавлять её.
Тот же review группирует Context Friction, считает Architecture Return хотя бы
одной boundary/abstraction/property suite и принимает `KEEP | NARROW | MERGE |
REMOVE | finite experiment`; context/test volume не считается yield.
Для H1 release хотя бы один кандидат с complete paired baseline заканчивается
`KEEP | NARROW | MERGE | REMOVE`; новый finite experiment сам по себе не
доказывает способность убирать ceremony.
Тот же review завершает хотя бы один dual-scope Leverage Candidate по paired
downstream evidence; internal dogfood не считается доказательством target-
project generality. Portfolio `NO_CHANGE` допустим только на frozen inspected
scope с visible unknowns, evidence отсутствия actionable headroom и reopen
condition.

**После этого:** система знает свою доказанную concurrency envelope и не
подменяет эффективность количеством агентов.

## 22. Definition of MVP complete

MVP завершён, когда H00, S00 и S01–S09 проходят end-to-end с двумя реальными
heterogeneous E0-proven routes там, где slice требует Worker, а S10 либо даёт измеренную
безопасную границу выше single-worker baseline, либо честно доказывает, что в
текущем cohort один Worker доминирует и остаётся default. Наличие router или
parallelism headroom не является release requirement. Дополнительно обязательны:

1. ни один Worker не видит remote/deploy credentials или shared writable Git;
2. никакой dispatch не существует без accepted
   Plan/Route/Brief/Skill+Context Capsule/Manifest/GateBundle/Invocation/
   Envelope/Shell digests;
3. каждое material изменение имеет authoritative tests, cross-provider Critique
   Artifact и Sol Adjudication Record;
4. disconnect/restart не теряет durable job или accepted artifact;
5. default Autopilot публикует и компенсирует change в test remote, а Vercel
   preview adapter удаляет exact deployment и проверяет компенсацию;
6. false timeout/denial создаёт friction evidence и не приводит к blanket
   policy widening;
7. GEPA experiment обязательно заканчивается promotion или rejection;
8. raw evidence восстанавливается после любого compact view;
9. current Scalens subscription bridge invariants не изменяются неявно;
10. dashboard/receipt позволяет объяснить итоговую стоимость, exact
    model/harness, requested/effective invocation, degradation, tests,
    criticism, Sol decision, Git effects и rollback.
11. paired E6 заканчивается хотя бы одним scoped harness/operation decision или
    доказанным `no_material_difference`, а не бесконечным сравнением.
12. Sol Epoch handoff не создаёт concurrent authority, а Delivery Route
    candidate не может обойти deterministic Feasibility Gate или per-Attempt
    authorization.
13. каждый accepted material result связан с versioned Product Quality
    Baseline, frozen Quality Contract, complete Cost Ledger и Outcome Record;
    proxy activity не может дать promotion.
14. local Archive не допускает cross-project query, умеет manifest export и
    dependency-aware delete/refusal receipt через backend-neutral contract.
15. хотя бы один optional mechanism проходит полный Marginal Value Gate, а
    Economics Review способен `NARROW` или `REMOVE` бесполезную сложность.
16. все arms одного value comparison имеют один Baseline/Quality Contract
    digest; ProductBaseline/QualityContract relaxation даёт `UNKNOWN`/new
    cohort, а fixture-only S02 не может интегрироваться или продвигать claim.
17. promotion опирается на closed observation window, deterministic outcome
    либо evidence, которое контролирует unblinded Sol adjudication bias.
18. Archive operations получают AccessContext, logical digest переживает
    storage encryption transform, а deletion после dependency retirement или
    tombstone реально завершается.
19. Feasibility/backpressure учитывают Sol rubric/Context Request/adjudication
    capacity и сохраняют отдельный verdict на каждый material artifact/finding.
20. каждый material Work Packet связан с Context Manifest, Invariant Catalog,
    surface coverage/exclusions, Contract/Test Portfolio и immutable Context
    Capsule; finite cumulative ContextRequestPolicy предотвращает blanket и
    salami repository reads.
21. property/state-machine release gates имеют deterministic replay, bounded
    evaluator-bound generators/shrinkers/event classes/flake policy и
    independently frozen representative bad implementation/mutation;
    generated case count не является outcome.
22. Architecture Fitness Record проходит для каждого material Change Artifact,
    а первый Architecture Return review заканчивает хотя бы один complete
    paired candidate `KEEP | NARROW | MERGE | REMOVE`, не только experiment.
23. implementation Worker не author-ит GateBundle; final validation использует
    immutable input closure в Sol-owned workspace, а ADR/foundation/Context Map/
    active policy всегда запрещены Worker write authority.
24. существуют scoped source-bound `control_plane` и первый real
    `target_project` Agent-Native Project Baselines с Audit Scope/validity
    receipts без scalar readiness score; обычный task не блокируется unrelated
    audit backlog или отдельным broad scan.
25. хотя бы один Leverage Candidate связывает observed problem, agent-property
    hypothesis, exact upstream strategy, unchanged Quality Contract,
    counterfactual, lifecycle cost и terminal Sol lifecycle decision;
    evidence-backed Portfolio `NO_CHANGE` и candidate removal остаются
    полноценными outcomes.
26. technical planning связан с accepted Product Alignment, complete Intent
    Demonstration, plain-language Decision Card, open disconfirmation и
    meaningful external Product Owner recognition receipt; artifact не
    принимает собственный digest, relevant Terminology Debt, jargon-only
    acceptance surface, generic assent, emoji, silence и closed pseudoquestion
    остаются blocked, а evidence rung остаётся proportional to consequence.
27. каждый dispatchable Work Packet содержит author-independent acceptance
    oracle, finite budget, maximum blast radius, rollback/compensation, exact
    Worker/model/harness identity, declared Attempt authority,
    evidence-provenance policy и typed stop для unexpected human/product
    dependency; completed-but-unvalidated artifacts видимы как Verification
    Debt и получают backpressure.
28. local application выдерживает fixture минимум с 60 sessions, сохраняет
    `unassigned/closure_missing` legacy state и typed Workstream/lineage/
    attention state, ищет across harnesses и возобновляет exact native session
    только для proven adapter без автоматической загрузки всех raw transcripts.
29. каждая закрытая material session имеет Sol-reviewed Closure Receipt;
    archive выполняет accepted raw-history ownership policy, а delete не
    проходит без остановки jobs, полного descendant/worktree/effect/recorded-
    knowledge/unknown-content cascade preview, exact adapter receipt и verified
    residual state.
30. ACP/native/parser capabilities versioned; unsupported/unknown operation
    остаётся видимой и не вызывает destructive fallback.
31. первый внешний pilot — узкий CPU-only Battleship Work Packet под тем же
    Quality Contract; Entropy/Netstead не используются раньше их entry gates.

## 23. Открытые и отложенные решения

Product intent принят в v4. Raw-history ownership и Preview lifecycle depth
закрыты решениями 2026-08-16. Отдельная authority 2026-08-22 покрыла только
bounded P00 proof components; H1 остаётся запрещён без отдельной Product Owner
authority. Ни toolkit, ни adapter не могут переоткрыть или молча расширить эти
promises.

До evidence gates намеренно не фиксируются:

- конкретный embedded database crate и workspace COW backend после Apple
  `container`/nono compatibility spikes;
- exact Rust-native presentation toolkit, embedded full-text implementation и
  licensed code-reuse boundary CatheadOwl/session-manager/Goose after S00
  compatibility and maintenance-cost evidence; non-Rust UI requires Product
  Owner approval;
- numeric concurrency, heartbeat, timeout, task-family, maintenance, GEPA,
  sampling и promotion thresholds;
- всегда ли второй strong planner окупается для конкретного task family;
- какой Flash harness и какие native operation classes выигрывают paired E0;
- какие RTK filter classes пройдут real-quality benchmark;
- поддержка production deployment targets помимо Vercel Preview test adapter;
- момент, когда GEPA/ACE/Graphify/RTK/ParetoBandit mechanism выгоднее владеть на Rust;
- exact Rust property/model/mutation toolchain и physical crate boundaries
  после S01/S02 compatibility, compile-cost и defect-yield evidence;
- exact retention durations, at-rest encryption provider, team authorization и
  opt-in cross-project learning после принятого local-first namespaced MVP;
- Rust rewrite Scalens subscription bridge. Durable-job hardening текущего bridge идёт до
  S00; rewrite остаётся отдельным Convergence Candidate после parity/lifecycle
  evidence.

Эти пункты не являются скрытым отсутствием архитектуры: для каждого уже
определены owner, evidence gate, fallback и условие принятия решения.

## 24. Связанные решения и evidence

- [ADR-0003: bounded offline GEPA](../adr/0003-gepa-offline-policy-laboratory.md)
- [ADR-0012: immutable Skill Capsule](../adr/0012-give-each-run-an-immutable-skill-capsule.md)
- [ADR-0014: isolated Worker Workspaces](../adr/0014-isolate-worker-runs-and-integrate-through-one-writer.md)
- [ADR-0015: adaptive Safety Envelope](../adr/0015-adapt-the-safety-envelope-without-learning-away-protection.md)
- [ADR-0017: embedded durable Run Journal](../adr/0017-persist-runs-in-an-embedded-rust-journal.md)
- [ADR-0019: worker-aware evolutionary planning](../adr/0019-make-planning-worker-aware-and-evolutionary.md)
- [ADR-0020: heterogeneous Worker portfolio](../adr/0020-route-a-heterogeneous-worker-portfolio.md)
- [ADR-0021: default Git Autopilot](../adr/0021-make-git-autopilot-the-default-experience.md)
- [ADR-0023: harness-aware adaptive orchestration](../adr/0023-optimize-the-model-harness-combination.md)
- [ADR-0024: complete resource-aware delivery routes](../adr/0024-select-complete-resource-aware-execution-plans.md)
- [ADR-0025: verified Sol Epoch rotation](../adr/0025-rotate-sol-context-through-verified-epochs.md)
- [ADR-0026: tiered split-plane Execution Cells](../adr/0026-use-tiered-split-plane-execution-cells.md)
- [ADR-0027: local-first namespaced Evidence Archive](../adr/0027-keep-evidence-local-first-with-namespaced-growth.md)
- [ADR-0028: quality floors and marginal-value economics](../adr/0028-govern-economics-with-quality-floors-and-marginal-value.md)
- [ADR-0029: bounded agent context](../adr/0029-design-for-bounded-agent-context.md)
- [ADR-0030: executable requirement contracts](../adr/0030-translate-requirements-into-executable-contracts.md)
- [ADR-0031: evidence-governed boundary evolution](../adr/0031-evolve-boundaries-from-context-friction.md)
- [ADR-0032: dual-scope agent-native leverage](../adr/0032-apply-agent-native-leverage-to-target-projects.md)
- [ADR-0033: deliberate Product Alignment](../adr/0033-require-deliberate-product-alignment.md)
- [ADR-0034: contract-first walking skeleton](../adr/0034-build-through-a-contract-first-walking-skeleton.md)
- [ADR-0035: version material goal changes](../adr/0035-version-material-goal-changes.md)
- [ADR-0036: session-aware local application](../adr/0036-make-the-mvp-a-session-aware-local-application.md)
- [ADR-0037: staged Rust-project pilots](../adr/0037-prove-portability-through-staged-rust-project-pilots.md)
- [ADR-0038: early Delegate Opus hardening](../adr/0038-harden-delegate-opus-before-worker-runtime.md)
- [ADR-0040: economic delegation depth and context relay](../adr/0040-govern-delegation-depth-by-economic-value.md)
- [Agent-native engineering foundation](agent-native-engineering-foundation.md)
- [Accepted Product Alignment](../product/worker-orchestration-product-alignment.md)
- [Intent Amendment 0001: plain-language decisions](../product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md)
- [Intent Amendment 0002: session-aware local product](../product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md)
- [Intent Amendment 0003: Proof Slice and economically adaptive delegation](../product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)
- [Product Alignment and autonomous execution source synthesis](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md)
- [Product Alignment Opus challenge and Sol adjudication](../research/product-alignment-opus-challenge-2026-08-08.md)
- [Agent-native leverage audit](../research/agent-native-leverage-audit-2026-08-08.md)
- [Opus challenge and Sol adjudication of the agent-native foundation](../research/agent-native-foundation-opus-challenge-2026-08-08.md)
- [Executable build plan](worker-orchestration-executable-plan.md)
- [Resource-aware routing, context, and Execution Cell research](../research/resource-aware-routing-context-and-execution-cells.md)
- [Opus challenge and Sol adjudication of economics/executable-plan defects](../research/worker-orchestration-economics-opus-challenge-2026-08-08.md)
- [Harness-aware orchestration research](../research/harness-aware-orchestration.md)
- [Evolutionary planning and slicing research](../research/evolutionary-planning-and-slicing.md)
- [Portable skills research](../research/skill-portability-and-reuse.md)
- [Worker guardrails research](../research/worker-execution-guardrails.md)
- [Parallel workspace and integration research](../research/parallel-worker-workspaces-and-integration.md)
- [Heterogeneous portfolio and RTK research](../research/heterogeneous-worker-fusion-and-token-efficiency.md)
- [Session management and pilot selection](../research/session-management-and-pilot-selection-2026-08-09.md)
