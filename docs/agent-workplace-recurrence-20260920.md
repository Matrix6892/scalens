# Рабочее место агента: повторяющийся недостаток исходников

Задание владельца 2026-09-20: Scalens должен создавать эффективное место работы
агента. Недостаточно просить Астру вручную прикладывать ещё больше файлов.
Нужны достаточные источники, понятная навигация, доступные инструменты/проверки,
механизм получения недостающего факта и применение прошлого опыта.

## Проверенные случаи для recurrence review

| Наблюдение | Причина/граница | Что уже менялось и чего не доказало |
|---|---|---|
| Setter/critic не получили constants/helpers; выдумали schema и отсутствующие source | Ручной неполный source slice | Правило exact-contract добавлено; само правило полноту не обеспечило |
| P02 попросили separate feedback adapter, дали experience.rs/mod.rs без фактического MCP parser | Ошибка подготовки | Во второй ход передан parser; Opus теперь запросил его parse_mutation_evidence и FailureCause::parse. Это решаемая зависимость, а не необходимость полного dump всей БД |
| P08 дали store.rs + legacy SQLite tests, не дали lib/offline model/types | Ошибка подготовки | Opus запросил источники, но успел предложить private-module import. Второй ход исправил импорт после lib.rs |
| P08 второй ход не видел текущий tests/offline_withdrawal.rs | Повтор после предыдущего context repair | Заявление «этих тестов нет» неверно. Новый файл частично дублировал существующий; интегрирована только полезная reopen-проверка в старый тест |
| P01 native Read разрешён, worker изолирован; часть интеграционных проверок потребовала Root-owned path | Capability/check ownership | Denied read не обходили; проверку выполнил Root. Дать путь в сообщении об ошибке не значит дать доступ |
| Root twice used /var temp alias as state-root | Ошибка контроллера/канонизации | Runtime справедливо отказал; canonical root исправляет fixture. Повтор после первого знания означает необходимость механизма в подготовке |
| P01 FIFO source blocks ordinary open | Реализация читателя | Root добавил nonblocking/no-follow open; actual consumer check прошёл |
| Opus admission preflight429, успешный status затем снова429 | Provider availability, не качество модели | Новые jobs нужно разрежать/останавливать, существующие получать по ID. Проверка доступности не резервирует следующий вызов |

Canonical evidence: `docs/archive/2026-09-waves/ten-pods-wave-results-20260920.md`,
`docs/working-rules-20260920.json`, `docs/working-rules-catalog.json`,
`docs/audits/scalens-opus-interaction-memory-20260910.md`.
Raw receipts сохранены в chat work/ten-pods-run; этот путь сам по себе не
разрешает worker читать файлы вне выданного workspace. Root передаёт нужные
наблюдения в context; конкретный недостающий факт можно запросить.

SQLite observation IDs:
- tenpods-20260920-p02-contract-draft
- tenpods-20260920-p08-tests-draft
- tenpods-20260920-p08-v2-coverage-gap
- tenpods-20260920-root-canonical-temp-repeat
- tenpods-20260920-p01-execution
- tenpods-20260920-p06-admission-v3-429
Older curated incidents are in the interaction-memory audit above. Unknown
cause remains unknown; don't group all failures under one model's name.

## Реализованная граница

`worker pilot-prepare` validates ONLY caller-declared files/hashes and required
experience. It does not discover missing dependencies, verify semantic
completeness, provide access, qualify a harness or dispatch. Do not rename this
as a ready workplace merely because its check passes.

Current bridge supplies Read/Glob/Grep for a read-only task. No Bash/Edit/Write
in that mode with workflow none. Source analysis must therefore use those native
tools. Isolated implementation is separately prepared/sealed and supplies a
scoped writable surface and build scratch. Root final oracles remain protected.

## Два ограниченных результата от новых Opus

A. По code+incidents предложить одну минимальную исполнимую доработку, которая
устранит ручное перечисление пропущенных связанных файлов в следующей задаче.
Нужны существующий owner, интерфейс/отказы, рабочий сценарий, реальные тесты и
путь расширения контекста. Можно рекомендовать no-new-module если это проще.

B. Независимо проверить workplace lifecycle/access/verification по текущему
bridge и прошлым сбоям. Выбрать маленький первый срез с negative+positive
consumer cases. Объяснить, что проверяем механически, а что остаётся знанием
задачи. Не читать чужой ответ A до собственного результата.

Оба: сначала реально открыть входной контракт, зависимости и существующий
поведенческий test suite. При missing/denied источник конкретного факта
запросить, не угадывать и не заявлять отсутствие теста без просмотра suite.
Rust-first, существующий модульный runtime, no new DB/framework/provider.
Root не просит «доказать полноту всех файлов во вселенной». Польза проверяется
на повторе реальных P02/P08 срезов и уменьшении Root context-repair шагов.
