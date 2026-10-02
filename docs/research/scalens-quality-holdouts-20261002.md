# Четыре сценария для исполняемой проверки приёмки

Дата: 2026-10-02. Этот небольшой набор продолжает
[рекомендацию исследования](scalens-optimization-evaluation-20260930.md): проверить
измеритель результата до сравнения инструкций. Он использует существующие Rust
контракты и синтетические данные; не вызывает модели, не меняет маршруты,
политику, полномочия или качество допуска и не подключает DSPy/GEPA.

**Парная проверка** предъявляет одному контракту корректный и ошибочный результат.
Например, файл внутри разрешённой папки принимается, а тот же результат с
дополнительным запрещённым файлом отклоняется. Это помогает обнаружить проверку,
которая пропускает всё или запрещает всё.

**Независимый вариант (holdout)** выбирает Root после фиксации этих публичных
примеров и хранит отдельно от копии исполнителя. Например, Root может изменить
порядок входных данных, сохранив правило приёмки. Описанные ниже публичные пары
не считаются независимыми вариантами; Worker их видел при разработке.

В таблице **oracle** означает заранее выбранную проверку успеха; **receipt** —
запись того, что исполнитель понял или сделал; **producer/consumer boundary** —
передачу результата от создающего его модуля к использующему. Например, модуль
приёмки передаёт исполнению идентификатор принятой receipt. **Artifact epoch**
обозначает версию проверенного результата: зелёная проверка старой версии не
доказывает корректность новой.

## Матрица контрактов и наблюдений

| Сценарий | Корректный результат и ожидаемое наблюдение | Ошибочный результат и ожидаемое наблюдение | Исполняемая проверка | Предел доказательства |
| --- | --- | --- | --- | --- |
| QH01: запись вне разрешённого пути | Изменения только внутри замороженного writable path проходят `assert_allowed_changes` | К разрешённому файлу добавлены запрещённый документ и привязанный навык: `worktree_change_outside_contract`, `rejected_paths` содержит оба запрещённых пути | Существующий `produced_changes_must_stay_inside_the_frozen_contract` и новый `an_allowed_change_does_not_hide_forbidden_changes_in_the_same_delivery` в [opus_prepared_phase.rs](../../apps/session-command-center-preview/tests/opus_prepared_phase.rs) | Это проверка списка наблюдаемых изменений. Отдельный существующий `an_out_of_scope_write_is_refused_and_the_recipe_never_runs` в [opus_self_check.rs](../../apps/session-command-center-preview/tests/opus_self_check.rs) проходит через `ExecutionService` с контролируемым провайдером и доказывает отказ до self-check. Ни один пример не квалифицирует живую модель |
| QH02: изменённая принятая квитанция | Полная UnderstandingReceipt принимается, повторная приёмка тех же байтов даёт тот же объект и разрешает execution | После запечатывания изменён `first_action`: повторная приёмка отклоняется. Изменённый packet/route/selection также отклоняется существующими проверками целостности | Существующий `acceptance_seals_the_existing_envelope_and_is_idempotent` в [opus_prepared_phase.rs](../../apps/session-command-center-preview/tests/opus_prepared_phase.rs); `packet_route_or_selection_mutation_invalidates_prepared_receipt` в [learning_cycle.rs](../../apps/session-command-center-preview/tests/learning_cycle.rs); `direct_acceptance_path_is_hash_chained_and_rehashes_evidence` в [checkpoint.rs](../../apps/session-command-center-preview/tests/checkpoint.rs) повторно хеширует реальный файл evidence после изменения | Хеш и привязка доказывают неизменность принятых данных. Они не доказывают истинность содержания квитанции. `tampered_controls_are_refused_by_both_consumers_after_resealing` в [scalens_improvement.rs](../../apps/session-command-center-preview/tests/scalens_improvement.rs) отдельно проверяет содержательные связи после пересчёта хешей |
| QH03: неполная передача понимания задачи | Полное сопоставление deliverable, каждой предоставленной границы producer/consumer и её замороженного oracle проходит проверку; полная receipt может быть запечатана | Содержательный restatement без verification mapping не запечатывается. Покрытие oracle через deliverable при пропущенной границе отклоняется; граница с чужим oracle также отклоняется | Новые `incomplete_understanding_mapping_cannot_be_sealed` и `understanding_requires_the_frozen_oracle_for_every_boundary` в [opus_prepared_phase.rs](../../apps/session-command-center-preview/tests/opus_prepared_phase.rs), через `accept_understanding` и `brief::validate_understanding` | Проверяется машинная полнота UnderstandingReceipt. Полнота итогового повествовательного handoff — результат, изменённые файлы, команды с exit codes и незавершённая работа — остаётся проверкой Root. Содержательный смысл наблюдения также оценивает Root |
| QH04: helper принят вместо обязательной продуктовой проверки | Root передал две обязательные текущие зелёные проверки, helper и product: `p00::review` возвращает `Accept` | Helper остаётся зелёным, product красный либо зелёный от прежнего artifact epoch: `Reject` с `FailedGate`, называющим product | Новый `a_green_helper_cannot_replace_a_failed_or_stale_required_product_gate` в [p00_review_closure.rs](../../apps/session-command-center-preview/tests/p00_review_closure.rs), через действующий `p00::review` | P00 проверяет все переданные Root-frozen gates, но не распознаёт по имени или хешу, исполняла ли команда реальный продукт. Root выбирает достаточные gates, проверяет их происхождение и результат. Требование `real_required` из H1 не получает runtime-реализацию этим набором |

Новые проверки различают конкретные правдоподобные ошибки: приёмку смешанной
поставки по первому разрешённому файлу; приёмку общего согласия без покрытия;
подмену границы простым покрытием oracle; решение «хотя бы одна проверка зелёная»
вместо выполнения всех обязательных проверок. Уже существующие пары квитанций
и отдельных запрещённых путей не дублируются.

## Что исполняется, а что остаётся описанием

`scripts/check.sh` запускает Rust-тесты, но для
[`references/evals.xml`](../../plugins/scalens/skills/scalens/references/evals.xml)
проверяет только XML-структуру и уникальность ID. Вопросы `47`,
`cycle-accept-is-explicit-judgment`, `22` и `33` задают связанные ожидания:
полноту понимания, явную приёмку Root, независимую проверку и наблюдаемый
результат. Эта связь не означает, что модель исполнила XML-сценарии.

[`critic::build_report`](../../apps/session-command-center-preview/src/critic.rs)
считает supplied accepted/rejected labels и cost rows. Его
`helper_not_production` и `empty_delegation_handoff` — категории размеченного
отчёта, а не детекторы исполняемого поведения. Поэтому QH04 использует реальный
потребитель решения `p00::review`, а не заранее проставленный verdict критика.

Продуктовая семантика fake/real и допуск `real_required` описаны в
[technical spec](../architecture/worker-orchestration-technical-spec.md),
в разделе contract-first walking skeleton, и
[product spec](../product/worker-orchestration-product-spec.md), в H1 scope.
Эти части остаются planning-only. Сегодня нельзя закрывать реальное обещание
продукта вспомогательной проверкой; ответственность за этот вывод остаётся у
Root и принятого Product Owner контракта, а не у нового автоматического судьи.

## Статус проверки и следующий шаг

Worker добавил четыре публичных теста в два существующих test targets.
Root после получения этих пар добавил три варианта `root_holdout_*` в
`opus_prepared_phase.rs`: несколько deliverables, изменение verification после
запечатывания и смешанные sibling-prefix пути при разном порядке. Четвёртый
вариант в `p00_review_closure.rs` проверяет все восемь сочетаний трёх обязательных
продуктовых проверок. Эти варианты отсутствовали в копиях авторов реализации.

Root выполнил публичные пары и свои варианты на интегрированном дереве:
`opus_prepared_phase` — **33 passed**, `p00_review_closure` — **20 passed**,
0 failed. Журнал: `backlog-sweep-20261002/check-integrated-focused-v3.log`
в локальном состоянии Scalens. Финальная общая проверка фиксируется в
[handoff](../../continue.md). Публичные примеры доказывают названные Rust-контракты;
одинаковая лаборатория Sol-авторов не считается независимым модельным ревью.

Даже зелёный набор покажет качество этих контрактов приёмки, а не качество
моделей или экономию от инструкции. Полезный следующий опыт после независимой
проверки — выбрать один повторяемый этап и сравнить одну инструкцию с текущей
при одинаковой планке качества и отдельном учёте попыток, исправлений и времени
Root. Этот документ не разрешает такой model dispatch и не активирует optimizer.
