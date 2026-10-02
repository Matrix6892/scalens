# Q02: публичное сравнение Sol и Luna, 2 октября 2026

**Вывод:** исходный критерий Q02 остаётся открытым. В проверенных официальных источниках не найдены сопоставимые числовые результаты Sol/low и Luna/max. Обновление справочных фактов завершено; отсутствие данных не считается успешным benchmark или экономической победой.

Исходный критерий из локального manifest очереди: “Cited public benchmark rows with model/effort/date/metric/price provenance; incomparable rows rejected.” Эта сверка не изменяет его и не выдаёт локальные D/W за публичное сравнение. Durable queue остаётся `blocked_public_sources`; это статус отсутствующего свидетельства, а не недоступности интернета.

## Проверенные первичные источники

Страницы получены 2026-10-02 через официальный OpenAI Docs поиск и fetch. Точные версии здесь — датированные свидетельства; действующими версиями управляет modelFamilies.

| Источник | Подтверждённый факт | Граница |
| --- | --- | --- |
| [Sol model page](https://developers.openai.com/api/docs/models/gpt-6.1-sol) | gpt-6.1-sol; low/medium/high/xhigh/max; default medium | Поддержка усилия не является оценкой качества при этом усилии |
| [Luna model page](https://developers.openai.com/api/docs/models/gpt-6-luna) | gpt-6-luna; none/low/medium/high/xhigh/max | Числового benchmark при max нет |
| [Compare models](https://developers.openai.com/api/docs/models/compare?model=gpt-6.1-sol&model2=gpt-6-luna) | Одинаковые context 1,050,000 и max output 128,000; interfaces | Страница сравнивает возможности, а не качество на задачах |
| [Model selection](https://developers.openai.com/api/docs/guides/model-selection#when-to-consider-gpt-61-sol) | “Treat the guidance on this page as a starting point”; сравнивать одинаковые входы | near-Astra и рекомендации по ролям не дают Sol/low–Luna/max score |
| [Weekly announcement](https://learn.chatgpt.com/docs/whats-new/september-28-october-2-2026) | near-Astra at lower cost than Astra | Сравнивается с Astra; effort, метрика и выборка отсутствуют |
| [API pricing](https://developers.openai.com/api/docs/pricing#text-tokens) | Standard short-context тарифы ниже | Тариф не равен цене принятой задачи или расходу подписки |
| [Codex pricing](https://learn.chatgpt.com/docs/pricing#token-rates) | Standard credit тарифы ниже | “Credit prices alone don't determine included subscription usage” |

Дата запуска 2026-09-29 получена из поисковой выдержки [changelog](https://learn.chatgpt.com/docs/changelog#codex-2026-09-29-gpt-61-sol). Fetch полной Markdown-страницы вернул 404; дата не выдаётся за полученную полную страницу или дату benchmark. Поисковые запросы Sol benchmark, Luna benchmark, GPT-6.1 Sol evaluation и GPT-6 Luna evaluation вернули справочные/методические страницы, без нужной пары результатов. Поиск ограничен проверенными официальными доменами; отсутствие нужных строк в них не доказывает отсутствие публикации в интернете вообще.

## Сопоставимость

| Поле исходного критерия | Что есть | Чего нет |
| --- | --- | --- |
| Model | Обе точные модели в справочнике | Модели в двух scored rows одной публикации |
| Effort | Нужные уровни поддерживаются | Фактически использованное усилие в scored rows |
| Date | Дата чтения источников; поисковая дата запуска | Дата измерения |
| Metric | Нет числовой общей метрики качества | Определение, значение, выборка и task-set/version для обеих моделей |
| Price provenance | Официальные тарифы | Привязка расхода к этим benchmark runs; полная стоимость принятия |
| Условия сравнения | Справочные возможности известны | Одинаковые задачи, инструменты, полномочия, ограничения и проверка результата |

Standard API, до 272K входных токенов, USD за миллион:

| Model | Input | Cached input | Cache write | Output |
| --- | ---: | ---: | ---: | ---: |
| Sol | 2.00 | 0.10 | 2.50 | 10.00 |
| Luna | 0.10 | 0.01 | 0.125 | 0.50 |

Standard Codex, credits за миллион:

| Model | Input | Cached input | Output |
| --- | ---: | ---: | ---: |
| Sol | 50 | 2.5 | 250 |
| Luna | 2.5 | 0.25 | 12.5 |

Эти строки не измеряют активные минуты Root, расход лимита конкретной задачи или фактическую плату. Более низкое усилие может изменить число токенов и исправлений; тариф сам по себе не доказывает полную экономию.

## Связанные результаты и следующий шаг

[Адаптация D/W](../experiments/model-adaptation-20260930.md), [отрицательный контроль review](../experiments/reviewer-negative-control-20260930.md) и Q07/Q08/Q09 сохраняют ранее принятую область. Новых вызовов для повторного закрытия этих пакетов не требуется. [Исследование DSPy/GEPA](scalens-optimization-evaluation-20260930.md) уже обосновывает сохранение Rust-продукта и отсутствие автоматической оптимизации; его четыре пары хороших/плохих сценариев остаются отдельной исполняемой работой.

Следующее действие Q02: принять только опубликованную пару с общим набором задач и указанными model/effort/date/metric/price provenance, отклонив несопоставимые строки. Пока таких данных нет, сохранять blocked_public_sources. Новые источники не меняют маршруты без независимой проверки Root.

## Незавершённые живые проверки маршрутов

Источник — [capability manifest](../../plugins/scalens/assets/capability-profiles.json), поля pendingQualification и pendingHarnessObservation; [route policy](../../plugins/scalens/skills/scalens/references/route-policy.md). Эти поля описывают отдельные условия допуска и не являются Q02 benchmark.

| Маршрут / условие | Требуемое свидетельство |
| --- | --- |
| codex-luna-review-max / pendingQualification | Живой read-only запуск через Scalens Luna runner на заданном model/effort (в текущем датированном поле gpt-6-luna/max), durable rollout и CLI release, наблюдавшийся при dispatch |
| opencode-go-deepseek-flash-review-max / pendingQualification | Живой read-only запуск с --agent plan, текущей заявленной идентичностью opencode-go/deepseek-v4.1-flash#max и durable session на наблюдавшемся OpenCode CLI |
| opencode-go-glm-flash-review-max / pendingQualification | То же для opencode-go/glm-5.3-flash#max |
| opencode-go-mimo-review-high / pendingQualification | Живой read-only запуск opencode-go/mimo-v2.6-pro#high с --agent plan; до запуска effective config подтверждает high; durable session |
| openrouter-mimo-review-high / pendingQualification | Завершённый read-only OpenRouter запуск при high, durable evidence и model-level settings.provider.data_collection: deny; маршрут сейчас выключен |
| codex-luna-isolated-write / pendingHarnessObservation | Принятый живой write запуск через Scalens Luna runner с durable rollout на наблюдавшемся Codex release. Предыдущие accepted deliveries были на 0.153.4. Каждой write cell нужна собственная WriteQualification, связанная с текущим observed release; после обновления старое свидетельство отказывается, нужен новый ограниченный probe |

Точные идентичности выше отражают прочитанные датированные поля; действующие модели разрешает modelFamilies, retirements и текущий adapter. Эта заметка не разрешает запуск старого ID после изменения реестра. Полученное свидетельство должно пройти независимую проверку Root; успешное завершение процесса не равно приёмке.

Offline можно проверить read-only profiles, exact identities, запрет writes до подготовки, required CLI flags, vendor digest, соответствие rollout release, конфигурацию MiMo и запрет сбора данных OpenRouter. Соответствующие tests: [independent_review](../../apps/session-command-center-preview/tests/independent_review.rs), [luna_codex_pin](../../apps/session-command-center-preview/tests/luna_codex_pin.rs), [harness_observation](../../apps/session-command-center-preview/tests/harness_observation.rs), [mimo_route](../../apps/session-command-center-preview/tests/mimo_route.rs). В этой сверке они прочитаны, не запущены; fake harness не доказывает живое качество, биллинг или containment.

pendingHarnessObservation принадлежит isolated-write; reviewer использует отдельное pendingQualification. [Read-only requalification](../experiments/luna-requalification-20260927.md) доказывает только свой scope и не закрывает write условие. Исторический MiMo recovered без полного связанного свидетельства и Root-приёмки также не закрывает pendingQualification. Пользовательская пауза Opus и разрешение Sol subagents задают исполнителей текущей работы; квалификацию маршрутов они не предоставляют.

Дополнительный provider/model dispatch, установка зависимостей и внешние сообщения в этой сверке не выполнялись; допуски, полномочия, конфигурация и закрытые Q-решения не изменялись.
