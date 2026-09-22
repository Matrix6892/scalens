# Полезный пилот Scalens: Opus и Flash

2026-09-20. Выполнен после явного разрешения владельца чинить Opus и использовать оплаченный OpenRouter на полезных ограниченных задачах. Направление — [адаптивная архитектура](../../architecture-adaptive.md); решения — [реестр](../../architecture-decisions.md).

## Полезный результат

1. Исправлена реальная блокировка Opus: новый `seven_day_breakdown` содержит доли клиентов, а не квоту. Ранее Rust parser ошибочно требовал у него `utilization`. Теперь исключает ровно этот описательный ключ; настоящие модельные окна и ограничения сохраняются.
2. Opus 5/high выполнил поручение по подготовке продуктовой заметки из уточнений владельца. Содержание использовано в обновлённых решениях, с редактурой языка Root.
3. DeepSeek Flash 4.1/max через OpenCode/OpenRouter выполнил отдельный reverse brief, review реального исправления и исправленное review в той же сессии.
4. Проверка Rust-first расширена на собственные `apps` и `src` и перемещена до Cargo. Случайный Python-файл в `apps` теперь отклоняется сразу. Никакой Python/JS product runtime не добавлен.

Это небольшой полезный пункт Scalens из P1. Backlog Shifter/Deep Legal найден, но чужие текущие пакеты не запускались: у них есть актуальные M1/волновые планы, которые нужно учитывать перед следующим сравнением. В Shifter старый `11_BACKLOG_AND_ACCEPTANCE.md` содержит исторические TODO и не является безопасным источником задания без текущего M1-контекста.

## Проверяемые изменения

- `apps/session-command-center-preview/src/opus/claude.rs`: фильтр модельных окон исключает `seven_day_breakdown`; ошибке нечислового окна дана рекомендация проверить схему вместо безусловного login.
- `apps/session-command-center-preview/tests/opus_claude.rs`: `client_share_breakdown_is_not_a_subscription_quota_window` повторяет наблюдённую структуру. A: общая квота 51%, доля Claude Code 100% → используется 51%, допуск. B: настоящее модельное окно 96% → блокировка. C: неизвестное значение настоящего окна → ошибка.
- `scripts/check.sh`: ранняя проверка собственных исходных деревьев на Python/JS/TS, с исключением build/dependency directories. Временный неисполняемый `.py` probe был отклонён и удалён; итоговое дерево его не содержит.

Регрессионный тест сначала упал с тем же `subscription_usage_unknown`, затем все 20 tests `opus_claude` прошли. Реальный authenticated usage GET показал `seven_day=51`, `seven_day_breakdown.rows[claude_code].percent=100`, `extra_usage.is_enabled=false`. Credential передан непосредственно штатному endpoint, не печатался и не сохранён в evidence.

Свежий экземпляр того же Rust MCP через `scalens opus mcp` прошёл preflight: Claude Code 2.1.278, Claude.ai subscription, exact Opus 5. Затем выполнен настоящий job. Это не прямой запуск Claude в обход bridge. Уже запущенный MCP в приложении может оставаться на прежнем executable до reconnect; для сегодняшнего запуска использован новый процесс стандартного MCP.

## Наблюдения моделей

| Поручение | Связка | Результат Root | Время провайдера/harness | Денежное наблюдение |
|---|---|---|---|---|
| Подготовить понятную продуктовую заметку | `claude-opus-5`, high, Claude Code 2.1.278 | Содержание использовано после редактуры формулировок; provider correction не понадобился | 48.084 s | $0.153305 local list-price estimate; подписка, не API charge |
| Reverse brief к quota parser | `deepseek/deepseek-v4.1-flash`, max, OpenRouter, OpenCode 1.18.31 | A/B/C поняты правильно, разрешено review в той же сессии | 8.415 s | $0.000777 по OpenCode |
| Первое review | та же сессия/связка | Находка о выдуманном будущем поле отклонена; потребовался точный diff | 33.339 s | $0.00240963 по OpenCode |
| Review после diff и уточнения контракта | та же сессия/связка | Ошибочная находка снята, подтверждённых регрессий не найдено; в отчёте осталась неточная завершающая фраза, отмеченная Root | 16.076 s | $0.001110066 по OpenCode |

Flash: всего три model turns, 57.830 s по message timestamps и **$0.004296696**, сообщённых harness. Это не независимо сверенное списание OpenRouter. Сохранены raw usage fields: input 4,948, cache read 5,632, non-reasoning output 918, reasoning 4,978, total 16,476. Модель и variant подтверждены session metadata OpenCode; upstream serving identity не наблюдалась и не выдумывается. Эти поля не сопоставляются механически с метриками Anthropic.

Opus: input 2, cache creation 4,610, cache read 540, output 4,277, из них thinking 1,288. Не прибавлять thinking к output повторно. Account quota до запуска 51% — не расход этой задачи. Root tokens/time не выделены надёжно; пока unknown.

Opus job `d9e8d905-1173-4370-8a4f-fde1cd225822`, delegation `2707b517-4aac-49ee-89c7-6f3db5d08a55`. Feedback `f7a29896-9738-4e1a-b64d-a68a7a432e3e` записан стандартным `record_opus_feedback`, outcome `revised`, score 4, revision_count 0: Root редактировал язык, новых correction turns Opus не было. Вызов legacy response-only, без prepared cohort; он остаётся историей, не автоматическим основанием для смены routing.

Flash session `ses_f40d1686bffeyXU0IDsoeZc61N`. Все model tools запрещены в агенте этой пробы; материал передан текстом/вложением. Это подтверждает inference, текстовое продолжение сессии, review и запись usage. Это **не** подтверждение file tools, sandboxed editing, полного coding Worker или production qualification старого `dsh-flash-beta-native`. Глобальные provider credentials и catalog не изменялись.

## Ошибки и проверяемые гипотезы

| Наблюдение | Причина / что изменили | Что проверять дальше |
|---|---|---|
| Opus не запускался при рабочей подписке | Ошибка schema parsing в нашем bridge, не ошибка модели; закреплена детерминированным тестом | Новый описательный объект не смешивается с настоящим лимитом; future schema drift остаётся отдельной диагностикой |
| Первая CLI-команда Flash восприняла prompt как второй файл | Ошибка Root в использовании variadic `--file`; переставлен positional prompt. До inference, расход модели не записывается | Фиксировать проверенный порядок аргументов в будущем Rust adapter |
| Flash верно прошёл RB, но предложил ложный finding о `seven_day_breakdown_v2` | Root не дал baseline diff; Worker дополнительно приписал неизвестному полю неподтверждённый контракт | Давать review exact delta и правило «новый дефект vs старое поведение vs гипотеза»; испытать на новом patch |
| После diff Flash снял finding | Уточнение в той же сессии оказалось полезным в этом случае | Это не доказывает, что fresh session хуже: нужен отдельный сопоставимый опыт |
| Исправленный ответ содержит «единственное реальное изменение — текст ошибки», хотя выше правильно описывает фильтр | Оставшаяся неточность Worker в финальной формулировке; Root не повторяет её в итоговом заключении | Проверять вывод на согласованность с перечисленными изменениями; ещё один платный retry ради этой фразы не нужен |
| Opus употреблял «когорта», «конверт» | Недостаточная адаптация языка к пользователю | Просить привычные слова и проверять понятность; не считать это неспособностью модели к технической работе |
| Flash каждый раз объявлял достижение лимита шагов | Влияние настройки harness `steps=1`, не факт исчерпания контекста модели | Проверить менее навязчивую настройку при неизменном запрете tools на следующей текстовой пробе |

Кандидат урока: exact diff + строгая атрибуция review уменьшат ложные findings и работу Root. До проверки на новом patch величина эффекта неизвестна. Снятие находки после уточнения не позволяет отделить вклад diff от уточнённого контракта — поменялись оба. Урок не продвигается автоматически из одного случая.

Это разные полезные поручения, не трёхстороннее сравнение одной задачи Astra/Opus/Flash. Экономия Астры, превосходство max/high, преимущество DSH и полезность обязательного критика **не установлены**. Содержание raw результатов сохраняется, включая неудачный review; первый правильный RB не маркируется как правильная работа целиком.

## Где накоплены данные и как их использовать

Raw requests, тексты, stderr и export находятся в `/Users/mshkurat/Documents/Codex/2026-09-20/yfc/work/pilot-20260920/`. Opus feedback дополнительно находится в штатном локальном profile store bridge. Flash evidence пока exploratory: новый route не подменяется старым qualified route ради записи формально принятого packet. Следующий исполнитель читает краткую таблицу выше и только нужный raw handle.

Следующий schema-пакет должен добавить к существующему learning store импорт именно exploratory observations с exact model/effort/harness и явным уровнем доказательств. До него нельзя приписывать raw JSON автоматическую память, которой runtime ещё не пользуется. Обобщённый контракт AdaptationTrial описан в адаптивной архитектуре; полезный опыт текущей пробы Root уже применил в исправленном review prompt.

Итоговый `./scripts/check.sh` завершился с exit 0: **435 passed, 0 failed, 1 ignored**, Clippy/release/activation и 92 XML eval definitions GREEN. Штатно ignored один host-only test; новая read-only проба Flash не превращает его в пройденную write qualification. Проверены `zsh -n scripts/check.sh`, `git diff --check`, существование ссылок и согласованность новых продуктовых решений. Лог: `/Users/mshkurat/Documents/Codex/2026-09-20/yfc/work/scalens-adaptive-final-check.log`.
