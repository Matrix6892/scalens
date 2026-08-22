# Intent Amendment 0003 — Proof Slice and economically adaptive delegation

**Статус:** accepted; переводит Product Alignment v3 в v4
**Дата:** 2026-08-21
**Предыдущая версия:** `worker-orchestration-product-alignment:v3`
**Следующая версия:** `worker-orchestration-product-alignment:v4`
**Implementation authority at acceptance:** none; P00 и H1 оставались
planning-only до отдельного разрешения Product Owner

**Operational note (2026-08-22):** последующая отдельная authority покрыла
только bounded P00 proof components. Она не разрешает H1 и не меняет принятую
историю этого amendment.

## Причина

H1 MVP правильно сохраняет почти всю платформу: управление sessions, Product
Alignment, Workers, Git Autopilot, preview deployment, portable skills,
обучение, GEPA и measured scaling. Но такой широкий первый release gate слишком
поздно отвечает на главный вопрос: способен ли основной механизм уже сейчас
замкнуть одну настоящую пользовательскую задачу в полезный проверенный
результат без Git-вопросов и ручного управления агентами.

Одновременно текущие документы описывали Sol, planner topology, Worker
portfolio и Context Capsules по отдельности, но не фиксировали общую границу
для произвольной глубины делегирования. Product Owner уточнил, что уровни нужны
не ради красивого дерева, а ради большей принятой пользы на полную стоимость:
следующий уровень имеет смысл, только если подготовленный ему контекст экономит
больше поиска, ошибок и дорогого review, чем добавляет coordination cost.

## Принятое продуктовое решение

### Сначала один Proof Slice, затем широкий H1

Перед дальнейшими инвестициями в H1 появляется **P00 Proof Slice**. Он проходит
один реальный путь:

`user request → Git/source preflight → immutable isolated snapshot → Product
Alignment → accepted plan and route → isolated effective workspace → Worker
Understanding Gate → execution → deterministic checks → cheap independent
Critic → bounded repair when needed → Sol acceptance → checked local commit →
Closure and learning evidence`.

P00 заканчивается именованной локальной `codex/...` веткой и проверенным
commit. Он не выполняет push, PR, merge или deploy, не меняет основной checkout
и не задаёт пользователю вопросы про stash, rebase, conflicts или выбор Git-
команд. Допустимое dirty/untracked состояние сначала попадает в immutable
isolated baseline; task delta фиксируется поверх него.

P00 является evidence rung, а не урезанным MVP. Он не закрывает H00 или ни один
из S00–S10 contracts и не разрешает назвать готовыми будущий Rust control
plane, Session Manager, полный Git Autopilot, deploy, GEPA или scaling.

### H1 не сокращается

После P00 H1 по-прежнему обязан дать:

- session-aware single-user local application и selective project memory;
- deliberate Product Alignment и Worker Understanding Gate;
- real Workers, deterministic gates, independent cheap criticism и Sol
  adjudication;
- isolated execution, parallel integration и полный default Git Autopilot;
- один compensable preview-deploy route;
- portable skills, reversible learning, один конечный GEPA decision и measured
  economics/scaling review.

P00 может показать, что цепочка работает, но не подменяет all-real H1 contracts
тонкими proof-specific seams.

### Экономическая цель и глубина делегирования

Продукт оптимизирует не дешевизну вызова и не количество уровней, а:

> **максимум принятого полезного результата на полную стоимость при
> неизменяемой планке качества, безопасности, authority и durability.**

Оркестрация model- и harness-agnostic. Actor является coordinator, executor,
Critic или repair Worker относительно текущего Work Packet, а не навсегда по
названию модели. Sol остаётся единственным root orchestrator, verifier,
integrator, policy promoter и acceptance authority. Подчинённый coordinator
может создавать детей только внутри frozen scope, route set, cumulative
budget, authority и acceptance parent packet.

Фиксированного числа уровней нет. Новый уровень добавляется, когда есть сильное
основание ожидать, что он снизит поиск/context, rework или Sol review либо
повысит accepted quality больше своей полной coordination cost. При недостатке
данных проводится конечный fixture/shadow experiment. Изменение model, harness,
reasoning, skills или toolchain делает затронутое evidence stale и требует
`revalidate | pin_prior_proven_release | remove`.

### Проактивная передача контекста

Нового сервиса или artifact `ContextRelay` не появляется. Передача между
уровнями собирается из существующих Work Packet, Context Capsule, Context
Request, Attempt Receipt и recoverable Evidence handles.

Родитель передаёт ребёнку minimum-sufficient outcome, constraints, frozen
acceptance oracles, exact source/evidence handles, required skills, explicit
exclusions и только релевантные прошлые failures/lessons. Недостающая деталь
возвращается typed Context Request и входит в один finite cumulative addendum
budget. Уровень не реконструирует repository серией мелких запросов.

После завершения actor его рабочий context не живёт бесконечно. Durable raw
evidence остаётся локальным, immutable и доступным по provenance handles;
родителю возвращаются structured result, costs, findings и ссылки, а не полный
шумный transcript. Важное evidence нельзя безвозвратно заменить кратким
пересказом.

### Два reverse brief и единый Worker-протокол

Продукт различает две проверки понимания:

1. **Product Alignment:** Sol обычным языком возвращает пользователю полезный
   результат, границы, рекомендацию и consequence if wrong до planning.
2. **Understanding Gate:** каждый исполняющий actor своими словами возвращает
   родителю observable effect/use, deliverables, constraints и соответствие
   frozen acceptance oracles до execution.

`orch-worker` — host-neutral протокол любого подчинённого actor, включая
coordinator. Он не означает конкретную модель и не добавляет filesystem,
network, product или acceptance authority. `ponytail` — anti-overengineering
Skill Capsule и отдельная value hypothesis. Оба остаются обязательными для
каждого actor до текущей real-comparable cohort boundary; затем Sol обязан
принять evidence-backed `keep | narrow | remove`, а не сделать ritual вечным.

### Ошибки как сырьё, а не пользовательская цена

Каждый adjudicated run связывает ошибку и repair с exact Brief, context,
model, harness, reasoning, skill, route, Critic и downstream outcome:

`Raw Evidence → Observation → Candidate Lesson → Validated Lesson → Active
Policy/Solution`.

One run не меняет live policy. Основную пользовательскую работу нельзя
намеренно ухудшать ради получения failures; менее доказанные routes и topology
исследуются в bounded fixture/shadow runs. Пользователь P00 видит результат,
checks, commit и unresolved problems. Отдельный UI «эволюции ошибок» отложен до
момента, когда comparable evidence сможет честно показать заметный прирост.

В H1 raw evidence и policy остаются project-scoped. Post-H1 перенос между
проектами или пользователями допускает только очищенные validated lessons с
явной authority, provenance, deduplication, counterevidence, staleness и
эффективным поиском. Приватный raw content не становится общим знанием.

## Что сохраняется и что меняется

Сохраняются accepted v3 session-aware local product, Preview boundaries,
external Rust pilot ladder и H00 как обязательный gate полного H1. P00 может
работать на текущем Orch substrate независимо от недоступности H00 transport,
но не засчитывает его.

Меняется только порядок получения evidence и полнота topology/context
контракта. Никакой runtime, provider adapter, UI или cross-project learning не
авторизуется этой поправкой.

## Внешний Product Owner receipt

Поправка принята содержательными решениями Product Owner в текущей задаче
Codex от 2026-08-21, а не собственным текстом документа. Product Owner:

- потребовал сначала доказать один замкнутый путь и отдельно сохранить широкий
  H1 со всей платформой;
- поставил Git/source safety до model work и выбрал полезную локальную доставку
  без технических вопросов пользователю;
- определил N уровней как средство проактивного progressive context management,
  качества и полной экономической эффективности, а не геометрическую цель;
- выбрал bounded experiments при недостатке данных и повторную калибровку при
  обновлениях model/harness/reasoning;
- определил ошибки как сырьё для улучшения постановки задач при условии
  attribution, безопасного repair и отсутствия деградации основной работы;
- принял локальное полное evidence и структурированный high-signal relay без
  потери важных данных и без мусорного log dump;
- разрешил будущий перенос validated lessons при privacy, provenance и
  организованном поиске, но не общий raw evidence.

Эти действия различают observable consequences и создают внешний manual
receipt до появления digest-bound Run Journal. Полный transcript хранится вне
репозитория; здесь сохранены дата и точный смысл решений.

## MVP-проверка изменения

- P00 должен закончиться real accepted task delta и локальным commit либо
  typed terminal failure с сохранённым evidence; потраченные токены без
  проверяемого результата не считаются proof.
- Primary checkout и remote state остаются неизменными.
- Добавочный уровень не может расширить intent, Quality Contract, authority,
  blast radius или cumulative budget.
- P00 не удовлетворяет H1 release gate и сам по себе не снимает H1
  planning-only.
- H1 остаётся широким closed loop, перечисленным выше.

## Связанные решения

- [Product Alignment v4](worker-orchestration-product-alignment.md)
- [IA-0002: accepted session-aware local product](worker-orchestration-intent-amendment-0002-session-aware-local-product.md)
- [PRD](worker-orchestration-product-spec.md)
- [ADR-0040: economic delegation depth and context relay](../adr/0040-govern-delegation-depth-by-economic-value.md)
- [ADR-0028: quality floors and marginal-value economics](../adr/0028-govern-economics-with-quality-floors-and-marginal-value.md)
- [ADR-0034: contract-first walking skeleton](../adr/0034-build-through-a-contract-first-walking-skeleton.md)
- [Technical specification](../architecture/worker-orchestration-technical-spec.md)
- [Executable plan](../architecture/worker-orchestration-executable-plan.md)
