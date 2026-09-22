Область: только инспектированный пилот `llm-deepseek` / chat-completions, не DSH в целом.

## Поправки к предыдущему выводу
1. Отсутствие поля в сериализаторе не доказывает его отсутствия в запросе: `protocols/chat-completions/adapter.ts → ChatCompletionsAdapter.request()` добавляет заголовки, `common/request-extensions.ts → prepareRequestExtensions()` домешивает top-level поля плагинов. Прежняя формулировка «DSH не шлёт ничего кэш-связанного» была шире фактов.
2. `stream_options.include_usage:true` запрашивает usage, но не гарантирует полей кэша: в `protocols/chat-completions/types.ts → WireUsage` и `prompt_cache_hit_tokens`, и `prompt_tokens_details.cached_tokens` опциональны. Отсутствие поля ≠ 0.
3. `cache_write` в wire-типе отсутствует вовсе, а значение 0 у провайдера может быть легитимным, а не признаком поломки.
4. Таймаут не обнуляет прогон: уже выданные дельты — известные данные, а usage/finish цензурированы (в `translate.ts` они отложены до `[DONE]`). Прежняя формула «арм бракуется» неверна.

## Шов transport/extensions
Заголовки `request()`: `authorization`, `content-type`, `accept`, `attributionHeaders()`, `x-deepseek-harness-user-id`, при `options.sessionId` — `x-deepseek-harness-session-id`, при `purpose==='compaction'` — `x-deepseek-harness-compact`. Идентичность сессии у харнесса есть и уже уходит на провод, но под вендорным именем.
`prepareRequestExtensions(body, {signal, sessionId?, purpose?}, config.prepareExtensions)`: контрибьютор получает тело, sessionId и purpose; мерж `{...body, ...fields}`; коллизия с полем протокола → `REQUEST_EXTENSION`; `accept()` вызывается только после 2xx. `WireRequest` не содержит `session_id`, `prompt_cache_key`, `cache_control`, `provider` — значит такие поля через расширение не коллидируют. Зарегистрирован ли сегодня такой контрибьютор, из поставленного неизвестно.

## Условия sticky (официальная дока Prompt Caching)
Ключ sticky = body `session_id` ИЛИ заголовок `x-session-id` (тело приоритетнее), fallback — `prompt_cache_key`; иначе ключ выводится хэшем первого system и первого не-system сообщения. Гранулярность аккаунт+модель+разговор, TTL простоя 10 мин. С `session_id` sticky включается с первого успешного запроса, без него — только после зафиксированного попадания. Ручной `provider.order` sticky отключает.
В пилоте `x-deepseek-harness-session-id` в этот список не входит, поэтому ключ идёт от хэша начала диалога (содержимое `attributionHeaders()` не поставлено; assumption: `x-session-id` там нет — не проверено).

## Стабильный префикс: что уже работает
`serialize.ts → serializeRequest()` ставит `system` первым, дальше append-only историю; `serializeAssistant()` всегда пишет строку (null-ветка `WireAssistantMessage` из этого пути недостижима); `reasoning_content` реплеится дословно; текстовый user схлопывается в строку. Рендер детерминирован: тот же вход → тот же байтовый префикс.
Конфигурация из доступных native-кнобов, обоснованная пилот-патчем: оставить `system-prompt.includeRuntimeContext:false`, `includeHarnessIdentity:false` и фиксированный `personaPrefix`; динамику (таймстемп, jobID, состояние задачи) держать в последнем user-сообщении; `provider.order` не вводить. Правок в исходник для этого не требуется, и выигрыш здесь не заявляется — это условие кэша, а не его доказательство.

## Наши фактические вызовы GMICloud
worker: 6.915s, prompt 1281, completion 212, cached 0, reported cost 0.000149075. critic: 96.73s, reported 0.0014859 (состав токенов не поставлен). Маршрут — прямой response-only харнесс, а не инспектируемый chat-completions адаптер, поэтому на форму DSH-запроса эти цифры не переносятся. `cached 0` на первом уникальном промпте одинаково совместим и с «implicit caching нет», и с «первый вызов — промах/запись»: одним вызовом это не различается. Повтор идентичного worker-запроса меряется отдельно, исход — unknown; никакого прироста не заявляется.

## Последующая проверка

Два одинаковых запроса к GMICloud FP8 (1281 входной токен) выполнены с промежутком около шести минут: оба вернули явный cached_tokens=0. Это проверка небольшого prompt, не доказательство отсутствия кеша у провайдера. Повтор стоил по usage.cost $0.000146325.

Дополнительно проверен `packages/llm/llm/src/attribution.ts`: attributionHeaders возвращает только user-agent. `llm-deepseek/src/index.ts:prepareExtensions` использует сервис deepseekLlmApiExtensions; полный реестр активных плагинов этим чтением не проверен.

В действующем пилоте сохранены уже включённые стабильные system-настройки DSH, без правок его исходника. GLM работает через прямой response-only OpenRouter-пилот: only=gmicloud/fp8, allow_fallbacks=false, quantizations=[fp8], require_parameters=true, max_price=$0.075/$0.25 за миллион. Этот полный набор параметров подтверждён успешным HTTP200 GMICloud. Непроверенные запасные endpoint из предложения Opus не включены. Квалифицированного производственного маршрута из этого не следует.
