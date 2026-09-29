# Space Bunny через OpenCode CLI

> Исторический срез пилота. Допуск Scalens закончился **29.09.2026 в 00:00
> по Москве**; инструкции и цены ниже относятся к проверке 26 сентября.
> Сохранённые результаты можно разбирать, новые вызовы этим пилотом не разрешены.

Проверено **26.09.2026**, macOS, **OpenCode v2.0.18**. Model ref — это
`провайдер/модель`; `#effort` выбирает вариант глубины рассуждения.

| Провайдер | Base URL фактического каталога | Model ref | Efforts + дефолт | Free | Особенности и лимиты, токены |
|---|---|---|---|---|---|
| OpenCode Zen (`opencode`) | `https://opencode.ai/inference/openai/v1` | `opencode/space-bunny-free` | `low`, `medium`, `high`, `xhigh`, `max`; без суффикса — `default` | Сейчас input/output/cache = 0; временная акция. Сам Zen — pay-as-you-go | Context **1 048 576**, input **524 288**, output **524 288**. Документация обещает zero retention и отсутствие обучения на данных для Bunny |
| OpenCode Go (`opencode-go`) | `https://opencode.ai/zen/go/v1` | `opencode-go/space-bunny-free` | Те же пять; без суффикса — `default` | Bunny сейчас 0 и «Unlimited limited time»; **сам Go — $10/месяц** | Те же лимиты, что Zen. Нужна сессия: OpenCode сам передаёт `x-opencode-session` |
| OpenRouter (`openrouter`), upstream **Stealth** | `https://openrouter.ai/api/v1` | `openrouter/stealth/space-bunny-alpha` | Те же пять; без суффикса — `default` | Endpoint сейчас prompt/completion = 0; **не считать постоянным бесплатным тарифом** | Context **1 000 000**, output **524 288**; отдельный max input не указан. Единственный upstream — Stealth. Провайдер анонимный; данные могут сохраняться, но не использоваться для обучения |

`opencode models` перечислил все три ref. В `opencode api get /api/model`
у всех трёх `enabled: true`, пять перечисленных `variants[].id` и нулевой
`cost`. Zen/Go передают `reasoningEffort`; OpenRouter использует
`reasoning.effort` и в этой пользовательской конфигурации также
`reasoning_effort`. Варианты OpenRouter частично заданы локальным конфигом:
это проверка данной машины, а не обещание одинакового каталога на чистой установке.

**Фактическая проверка:** 18/18 новых сессий — три провайдера × пять усилий
и запуск без суффикса — вернули ровно `OK`, `finish: stop`, `cost: 0`.
В сохранённых assistant messages совпали provider/model/variant;
вызовы заняли 4,15–11,13 с. Без суффикса сохранено именно `variant: "default"`.
Конкретное числовое/именованное усилие серверного дефолта источники не сообщают:
называть его `high` или `medium` было бы догадкой. Приём всех пяти значений
подтверждён; их влияние на качество/объём рассуждения короткий `OK` не измеряет
(`reasoning: 0` в этих ответах). `cost` — отчёт OpenCode, не выписка счёта.

**Окно бесплатности:** ориентир пользователя для OpenRouter — примерно
**29–30.09.2026**, затем возможна тарификация провайдера. Точную дату окончания
доступные endpoint и страница модели на момент проверки не подтвердили.
Для временного использования Scalens выбран консервативный предел:
**никаких новых запусков с 29.09.2026 00:00 Europe/Moscow**; перед каждым
пакетом повторно проверить нулевую цену. Это правило допуска Root,
а не встроенная дата отключения OpenCode.

## Запуск

```sh
opencode run --standalone -m 'opencode-go/space-bunny-free#max' 'Reply with exactly: OK'
```

```sh
opencode run --standalone -m 'openrouter/stealth/space-bunny-alpha#max' 'Reply with exactly: OK'
```

```text
opencode
/models
→ выбрать Space Bunny Free у OpenCode Zen или OpenCode Go,
  либо Space Bunny Alpha у OpenRouter
```

Для Zen в первой CLI-команде заменить ref на `opencode/space-bunny-free#max`.
Наш рабочий стандарт по решению пользователя — явный `#max` для всех трёх
провайдеров; другой уровень допускается только как обоснованное исключение.
Это правило запуска, а не утверждение о серверном `default` без суффикса.
`#effort` подтверждён справкой `opencode run --help`; отдельного `--variant`
в v2.0.18 нет. `/models` подтверждён документацией Go; TUI вручную не проверялся.
`--standalone` запускает сервер текущей версии: на машине остаётся более старый
фоновый процесс OpenCode. Все smoke-вызовы выполнены через сам OpenCode.

Go не ограничен исключительно программой OpenCode: официальная документация
допускает другие подходящие coding clients со стабильной идентичностью сессии.
Голый HTTP-запрос без неё может получить `503 missing x-opencode-session`;
Cloudflare `1010` тоже не доказывает недоступность модели. Эти ошибки здесь
специально не воспроизводились. Большой вывод `/api/model` иногда обрывается
в pipe, а `opencode models` иногда пуст при exit 0: пустоту нельзя считать
успешной проверкой или автоматически заменять другим ref.

## Scalens и локальный конфиг

[Временный пилот, результаты и очередь задач](docs/experiments/space-bunny-pilot-20260926.md):
два изолированных пакета через `scalens worker opencode`, таймаут 4 часа,
предварительная критика Flash/max и окончательная проверка Root.
Постоянные production-маршруты не менялись; журнал опыта сохраняется после
удаления временных настроек и после раскрытия модели.

Перед изменениями глобального конфига сделаны резервные копии
`opencode.json.bak-20260926-214829-space-bunny` и
`opencode.json.bak-20260926-215647-bunny-effective-options`.
Для Bunny/OpenRouter в **model-level** `options.provider` добавлены
`data_collection: "deny"`, `max_price: {prompt: 0, completion: 0}` и
`allow_fallbacks: false`; v2 нормализует их в `settings.provider`.
Эффективное значение проверено через `opencode debug config` без вывода прочего
конфига; дополнительный `#max` smoke с этими настройками вернул `OK`.
Прямая запись `settings` в старый формат этого файла не применялась — поэтому
проверять следует эффективный конфиг. Ключи не выводились, auth.json не менялся.
Для отката удалить только добавленные поля Bunny, сохранив последующие правки
пользователя; не восстанавливать весь старый конфиг вслепую.

## Источники

- Локально: `opencode --version`, `opencode models`, `opencode run --help`,
  `opencode api get /api/model`; сохранённые записи новых сессий.
- [OpenRouter endpoints](https://openrouter.ai/api/v1/models/stealth/space-bunny-alpha/endpoints)
  — Stealth, цены, лимиты, поддержка reasoning.
- [Страница Space Bunny Alpha](https://openrouter.ai/stealth/space-bunny-alpha)
  — бесплатность на момент проверки, анонимность и политика данных.
- [OpenCode Zen](https://opencode.ai/docs/zen/) — PAYG, временно бесплатный Bunny,
  zero retention. Документация публикует `/zen/v1/chat/completions`, тогда как
  фактический каталог v2.0.18 для Zen использует `/inference/openai/v1`.
- [OpenCode Go](https://opencode.ai/docs/go/) — $10/месяц, временно бесплатный
  Bunny, лимиты, `/models`, требования к сессии и допустимые клиенты.
