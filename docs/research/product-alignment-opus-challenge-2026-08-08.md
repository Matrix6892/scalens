# Product Alignment v1 — Sol adjudication of Opus challenge

**Статус:** completed review evidence; не самостоятельная product authority
**Дата:** 2026-08-08
**Delegation:** `f289eb94-2416-41a1-8280-f7d965cb9ab5`
**Route:** candidate-visible `CHALLENGE` → Sol `INTEGRATE`
**Execution:** exact `claude-opus-5`, Claude.ai Max subscription, effective
effort `high`, read-only, workflow/fan-out/web disabled, 313,917 ms. Локальная
оценка list-price `$1.117531` является telemetry Claude Code, а не API billing.

## 1. Frozen object and question

Opus видел только:

- Product Alignment v1 candidate;
- canonical PRD;
- source synthesis по Бюро и «Ночной смене»;
- ADR-0033, ADR-0034 и ADR-0035.

Задача была ограничена максимум десятью локализованными findings: найти пути
self-acceptance, случайного handshake, cargo-cult ceremony, расхождения между
source/ADR/product wording и границы, которые новый planner может понять
неверно. Opus не получал write authority и не менял документы. Ни одно finding
не считалось принятым до отдельной проверки Sol по исходным файлам.

## 2. Sol adjudication

| ID | Finding | Sol verdict | Интеграция |
| --- | --- | --- | --- |
| 1 | Alignment §11 выглядел как самовыданный acceptance receipt | **Accepted** | Authority привязана к содержательным действиям Product Owner в task transcript; раздел лишь сохраняет provenance. Future runtime receipt живёт вне digest в Run Journal. |
| 2 | Первый artifact мог закрыть маленький handshake без реакции Product Owner | **Accepted** | Artifact теперь только несёт disconfirmation; handshake закрывает correction/choice/deliberate accepted unknown Product Owner. |
| 3 | `accepted_unknown` можно было получить обычным «да» | **Accepted** | Receipt обязан назвать принятое `consequence_if_wrong` и `resolution_owner`; generic assent не подходит. |
| 4 | PRD делал walking skeleton обязательной ceremony для любой правки | **Accepted** | Default ограничен material behavior; маленькой обратимой правке достаточно executable acceptance и одного artifact. |
| 5 | Alignment блокировал только необратимый, но не труднообратимый effect | **Accepted** | Восстановлена граница `difficult-to-reverse`, уже принятая ADR и PRD. |
| 6 | Product summaries теряли Worker authority, exact identity и evidence provenance Work Packet | **Accepted** | Поля возвращены в Alignment/PRD/ADR и technical summaries; normative Packet связывает exact provider/model/release/harness, requested/effective authority и provenance requirements без нового сервиса. |
| 7 | Не был назначен владелец `real_required` eligibility | **Accepted** | Product Owner принимает real-required product promises в Alignment/Quality Contract; Sol не может закрыть их fake-ом. |
| 8 | Фраза «Fake не считается progress» отрицала пользу walking skeleton | **Accepted** | Green fake skeleton считается integration/contract progress, но не выполненным real-required promise. |
| 9 | «Проверяется без автора» не имело bounded-Attempt смысла | **Accepted** | Oracle исполняется без автора внутри Attempt; финальная semantic acceptance остаётся у Sol. |
| 10 | PRD обещал нетехническое чтение, хотя инженерные §§11–13 его нарушали | **Accepted** | Шапка теперь задаёт продуктовый reading path и честно помечает инженерную детализацию. |

Один proposed replacement был адаптирован к текущей стадии. Runtime-журнала
ещё нет, поэтому manual v1 receipt не объявлен отсутствующим: authority остаётся
у содержательных сообщений Product Owner в задаче, а документ хранит их
provenance. Это сохраняет уже состоявшуюся приёмку и одновременно запрещает
будущему Alignment принимать самого себя.

## 3. Result

Все десять findings подтверждены в substance и закрыты локальными изменениями.
Не добавлено ни одного обязательного вопроса, повторного подтверждения,
универсального risk score или числового порога. Маленькая обратимая задача
остаётся лёгкой; защита усиливается только в точках, где смысл мог быть принят
без Product Owner либо fake мог быть выдан за real result.

После deterministic/cold-read validation этот пакет может оставаться
`accepted v1` для planning. Он по-прежнему не разрешает runtime implementation
до отдельного решения Product Owner закончить planning-only phase.
