# Scalens в T3 Code — совместимость, 6 октября 2026

## Результат и граница проверки

Установленный T3 уже обнаруживает публичный Scalens skill для обоих backend:
Claude — `scalens`, Codex — `scalens:scalens`. Нужна инструкция выбора
существующего внешнего маршрута, а не повторная установка или новый общий
адаптер. Claude Root может вызывать Codex через `scalens worker luna`;
Codex Root — Claude через существующий Scalens MCP/CLI. Эти команды сохраняют
Scalens admission, модель, оплату подпиской, квоты, изоляцию и окончательное
решение Root. Сам вызов другого провайдера не делает внешний job нативным
подагентом T3.

Root выполнил provider-free проверки существующего release: route selection,
MCP initialize/tools/list и E3 fixture через три отдельные stdio connections.
Повтор одного request key вернул тот же job и `spawn_count=1`; вызовов модели
не было. Это проверка транспорта и восстановления идентичности, не живого
запуска skill внутри T3, авторизации Worker или качества модели. Opus не
запускался. Исследователь не менял установки, signed bundle или конфигурацию.

## Источники и версии

| Объект | Проверенная версия / факт |
| --- | --- |
| Scalens baseline | `169e8e97e2bf1f87ec57456745f73901c52dbd8f` плюс сохранённые Pro/WebSearch изменения; полный baseline gate: 980 passed, 1 ignored, 154 XML evals |
| Установленный T3 | `/Applications/T3 Code (Alpha).app`, `com.t3tools.t3code`, Alpha `0.0.45`; `t3codeCommitHash` из package.json в ASAR: `6c8fed35dded9ff71c5b46807125457acbb76be6` |
| Upstream main | `7bf6de174171ffcf0215bf55556f0e3ee7e6d78f`, обновлённое чтение 6 октября; уже содержит V2 и `OrchestratorMcpService` |
| Прежнее исследование | Main `54084ae1e6c32809db040e4fa571c80fdf2d8ae4`, V2 `66a91077f9abf6e171aad0ceab2519d7272f3ff3`; различение веток в отчёте 2 октября исторически верно, но не описывает новый upstream main |

Установленный Alpha не содержит orchestration-v2. Upstream V2 уже умеет
собственное делегирование между провайдерами: [resolveTarget](https://github.com/pingdotgg/t3code/blob/7bf6de174171ffcf0215bf55556f0e3ee7e6d78f/apps/server/src/mcp/OrchestratorMcpService.ts#L1060),
[capability](https://github.com/pingdotgg/t3code/blob/7bf6de174171ffcf0215bf55556f0e3ee7e6d78f/apps/server/src/mcp/OrchestratorMcpService.ts#L1703),
[target dispatch](https://github.com/pingdotgg/t3code/blob/7bf6de174171ffcf0215bf55556f0e3ee7e6d78f/apps/server/src/mcp/OrchestratorMcpService.ts#L1763).
Следовательно, ограничение «только подагенты своего провайдера» нельзя
приписывать всем версиям T3. Нативное делегирование T3 не проходит автоматически
через защиту Scalens; использовать его как qualified Scalens Worker нельзя.

## Обнаружение и минимальное решение

Без чтения credentials или разговоров проверены public metadata в
`~/.t3/caches`: Claude skill enabled, Codex namespaced skill enabled,
internal `scalens-worker` disabled. Последнее правильно: внутренний исполнитель
должен получать явно связанный packet, а не глобальную роль Root. Native
Claude/Codex регистрации `scalens` уже используют absolute Rust binary и
`opus mcp`; canonical symlinks доступны в их homes.

Installed-source [Claude skill roots](https://github.com/pingdotgg/t3code/blob/6c8fed35dded9ff71c5b46807125457acbb76be6/apps/server/src/provider/Drivers/ClaudeSkills.ts#L318)
и [settingSources](https://github.com/pingdotgg/t3code/blob/6c8fed35dded9ff71c5b46807125457acbb76be6/apps/server/src/provider/Layers/ClaudeAdapter.ts#L4996)
объясняют native user/project loading. Codex читает native
[skills/list](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/provider/Layers/CodexProvider.ts#L449),
а [shadow home](https://github.com/pingdotgg/t3code/blob/54084ae1e6c32809db040e4fa571c80fdf2d8ae4/apps/server/src/provider/Drivers/CodexHomeLayout.ts#L22)
может разделять skills/plugins при отдельной auth. Проверять нужно effective
home и enabled path, а не только короткое имя skill.

Сильнейший кандидат — существующий CLI/MCP плюс
[короткий host reference](../../plugins/scalens/skills/scalens/references/t3-code.md).
Копия skill для T3 создала бы второго владельца инструкций. Новый generic MCP
router дублировал бы CLI и увеличил поверхность полномочий. Автоматическое
обновление T3 не требуется и не выполнено. Root должен иметь обычный
разрешённый shell/MCP; skill сам эти полномочия не выдаёт.

OpenCode CLI установлен, но старый Alpha использует прежний adapter. Наличие
OpenCode 2.x и Claude-compatible skill root не доказывает его загрузку в T3.
Discovery OpenCode2 требует отдельного smoke; это не мешает двум уже найденным
Claude/Codex маршрутам. Источник paths — [официальное описание skills](https://opencode.ai/docs/skills/).

## Что действительно проверено

| Проверка Root | Исход | Предел свидетельства |
| --- | --- | --- |
| `scalens route select`, public simple_checked request, текущий manifest | Exit 0 | Selection не dispatch и не qualification |
| Fresh stdio `initialize` + `tools/list`, отдельное состояние | Семь production tools, включая durable Claude start/get; без generic Codex tool | Транспорт Rust server; не фактическая загрузка user MCP новым T3 SDK |
| E3 start, same-key start на другом connection, get на третьем | Одинаковый job ID, spawn_count=1 | Simulated transport, без provider/network/credentials |
| Public picker metadata Claude и Codex | Публичные skills enabled по canonical paths | Кеш discovery, не исполнение skill |

Private raw smoke records сохранены вне Git под
`~/.codex/state/scalens/t3-upgrade-20261006/`. Runtime telemetry и credentials
в репозиторий не переносились. Прочитанные upstream тесты не запускались.

## После обновления T3

Current V2 Claude [query options](https://github.com/pingdotgg/t3code/blob/7bf6de174171ffcf0215bf55556f0e3ee7e6d78f/apps/server/src/orchestration-v2/Adapters/ClaudeAdapterV2.ts#L865)
и [MCP injection](https://github.com/pingdotgg/t3code/blob/7bf6de174171ffcf0215bf55556f0e3ee7e6d78f/apps/server/src/orchestration-v2/Adapters/ClaudeAdapterV2.ts#L982)
отличаются от installed adapter: явный `settingSources` не найден в новом
query options. Это гипотеза проверки SDK loading, не установленный дефект.
Перед утверждением совместимости новой установки нужно отдельно проверить
native user/project skills и coexistence `t3-code` + `scalens` MCP. Если
credential-free adapter fixture воспроизведёт потерю загрузки, исправлять
конкретный adapter, сохраняя native settings; сейчас приложение не менялось.

Ожидаемый результат текущей небольшой правки: Root выбирает Scalens в T3 и
использует существующий защищённый внешний маршрут другого провайдера.
Проверка артефактов остаётся у Root. Sidebar projection, auto-wake, silent
provider fallback, route qualification и H1 не добавляются. Живой end-to-end
в T3 остаётся отдельной проверкой с разрешённым provider invocation; текущие
fixture данные не заменяют его.

## Проверка окончательного release, 7 октября

После интеграции пакетов полный локальный Mac gate прошёл: **1048 тестов,
2 ignored, 167 XML evals**, Clippy, release и activation. Свежий бинарник
`160c0e8cfc86f6445ce9ed9265b98699e719570c4e1883c1f510b124e2f429f6`
повторно прошёл provider-free smoke: route selection, семь production MCP tools
и один fixture job на трёх соединениях с `spawn_count=1`.
Вызовов модели, сети и credentials не было. Это подтверждает новый release
Scalens; границы живой проверки T3 и OpenCode2 выше сохраняются.
Исходники доставлены в [draft PR #3](https://github.com/Matrix6892/scalens/pull/3).
