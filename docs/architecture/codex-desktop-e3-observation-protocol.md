# Codex Desktop E3 — bounded disconnect/reconnect observation protocol

**Root model update (2026-09-05):** [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. References to Sol below
follow this prospective amendment; historical evidence keeps its actual author.

**Статус:** протокол подготовлен; live observation не выполнен.
**Требует:** отдельного явного разрешения на изменение временной MCP fixture
configuration, закрытие/перезапуск ChatGPT.app и запуск credential-free
completion helper.
**Не разрешает:** H00, provider call, sandbox claim или production mutation.

## Какой один факт проверяется

После того как реальный Codex Desktop client один раз создал fixture job и
отключился, отдельный credential-free Worker завершает именно этот job, а
свежий Desktop/MCP client получает тот же результат по тому же `job_id` без
повторного `start` или resubmission.

Это наблюдение проверяет Desktop transport/reconnect seam. Оно не доказывает,
что настоящий Opus/provider call продолжится, что Worker изолирован внешним
sandbox, что H00 storage/liveness корректны или что система получила H1
authority.

## Что уже доказано deterministic fixture

Текущий fixture и его tests уже проверяют:

- durable `queued` record до fake spawn;
- не более одного spawn для одного request identity;
- порядок `queued → fake_spawn → client_disconnected → fake_complete`;
- completion только после server-observed disconnect и только другим
  non-empty Worker identity;
- fresh-process retrieval по исходному `job_id`;
- совпадение job, request и result digests;
- отказ при job/index tampering, path traversal и request-key conflict;
- `network_used=false`, `credentials_used=false`, `provider_cost_usd=0` в
  credential-free fixture contract.

Tests используют synthetic MCP clients. Они не доказывают, что
`/Applications/ChatGPT.app` реально разрывает и затем восстанавливает этот
transport.

## Роли и authority

| Роль | Может | Не может |
| --- | --- | --- |
| Product Owner | Разрешить одну live observation и внешние действия | Принимать технический PASS по одному сообщению |
| GPT-5.6 Sol | Заморозить identities, остановить run, проверить evidence и вынести verdict | Расширить разрешение до H00/Git/deploy |
| Starting Desktop client | Один раз вызвать fixture `start_opus_job` | Повторно запускать или принимать результат |
| Fixture Worker | После disconnect завершить один известный `job_id` | Получать provider credentials или Sol authority |
| Fresh Desktop client | Только вызвать `get_opus_job` для известного ID | Вызывать `start_opus_job` как recovery |

Текущая граница — single-user host/skill authority. Значение поля или имя
клиента не является криптографической аутентификацией Sol.

## Preflight для отдельной live-задачи

До любого app/config/process effect Sol фиксирует:

- [ ] явное разрешение Product Owner на одну observation;
- [ ] canonical app `/Applications/ChatGPT.app`, bundle ID `com.openai.codex`,
  точную app version и task/thread handle;
- [ ] commit и digest собранного MCP server, прошедшие `./scripts/check.sh` и
  `apps/session-command-center-preview/target/release/scalens activate --check`;
- [ ] backup обычной MCP configuration, SHA-256 её точных исходных байтов
  (`baseline_config_digest`) и план восстановления;
- [ ] новый изолированный `OPUS_BRIDGE_STATE_DIR`, не совпадающий с production
  Scalens subscription bridge state; directory mode `0700`, files `0600`;
- [ ] временный fixture launch с точным
  `OPUS_BRIDGE_E3_FIXTURE=1`; значение `true` или отсутствие переменной не
  включает tools;
- [ ] `OPUS_BRIDGE_E3_FIXTURE_STOP_AFTER_RECORD` выключен для основного случая;
- [ ] заранее выбранные несекретные `request_key` и `case_label`, сохранены их
  digests, а не credential или prompt;
- [ ] один exact completion helper, вызывающий
  `completeE3FixtureJob(stateDir, jobId, workerId)` из проверенного build;
- [ ] подтверждение, что fixture tools видимы только во временной
  configuration, а обычные production tools после rollback не изменятся.

Неизвестный build, state path, app version, config digest или helper останавливает
run до открытия Desktop.

## Frozen evidence record

До начала создаётся один Sol-owned record со следующими полями:

```text
observation_id
authorized_at
desktop_version
desktop_task_handle
mcp_build_digest
baseline_config_digest
fixture_config_digest
restored_config_digest
state_dir_handle
request_key_digest
case_label_digest
start_connection_id
retrieval_connection_id
job_id
request_digest
result_digest
spawn_count
events
start_call_count
get_call_count
network_used
credentials_used
provider_cost_usd
operator_notes
sol_verdict
```

Raw prompt, OAuth, API key и transcript content не записываются.

## Один будущий live run

Ни один из этих шагов не выполняется текущей подготовительной волной.

### 1. Запустить fixture-gated Desktop process

1. Применить только заранее проверенную временную MCP configuration.
2. Запустить canonical app командой `open /Applications/ChatGPT.app`.
3. В новой bounded Codex task проверить наличие `start_opus_job` и
   `get_claude_job`. Не вызывать Scalens subscription bridge/provider tools.

Если tools отсутствуют или видны в обычной non-fixture configuration, run
останавливается как `inconclusive`/configuration failure.

### 2. Создать ровно один job

Starting client один раз вызывает:

```text
start_opus_job(request_key, case_label)
```

Sol сохраняет из ответа `job_id`, `request_digest`, `start_connection_id`,
`status=running`, `spawn_count=1`, `result_bytes=null` и events
`[queued, fake_spawn]` в durable evidence до disconnect.

Повторный `start_opus_job` запрещён даже при неясном UI status. Потерянный
`job_id` делает observation `inconclusive`; это не разрешение запустить заново.

### 3. Создать реальный Desktop disconnect

После durable capture оператор полностью закрывает unified ChatGPT.app. Он не
убивает только child process и не имитирует disconnect редактированием fixture
state.

Host-side read-only inspection подтверждает, что starting MCP process завершён
и fixture записал `client_disconnected` с исходным `start_connection_id`.
Отсутствие server-observed event останавливает run до completion.

### 4. Завершить job вне starting client

Один заранее замороженный credential-free helper вызывает
`completeE3FixtureJob` для сохранённых `stateDir` и `jobId` с новым non-empty
`workerId`. Helper запускается один раз, не использует network/provider и не
получает Git, policy или acceptance authority.

Результат должен стать `completed`, а event sequence —
`queued → fake_spawn → client_disconnected → fake_complete`. Конкурентный или
повторный completion не используется как recovery.

### 5. Получить результат свежим Desktop client

1. Повторно открыть canonical ChatGPT.app.
2. В новой/fresh Desktop task вызвать только:

```text
get_opus_job(job_id)
```

3. Сохранить полный typed response как evidence.

Обязательные наблюдения:

- `retrieval_connection_id != start_connection_id`;
- `job_id`, `request_digest`, `result_job_id` и `result_request_digest`
  соответствуют исходному job;
- `result_digest` соответствует точным fixture result bytes;
- `spawn_count == 1`;
- event order точный и имеет четыре события;
- `start_call_count == 1`, `get_call_count == 1`;
- network, credentials и provider cost остаются нулевыми по fixture contract.

### 6. Rollback configuration

После evidence capture оператор закрывает fixture-gated app, восстанавливает
байт-в-байт исходную MCP configuration, вычисляет
`restored_config_digest` и требует его точного равенства
`baseline_config_digest`. Canonical app запускается заново только если это было
включено в разрешение. Production tool list сравнивается с preflight snapshot.

Fixture state и evidence не удаляются до Sol verdict. Автоматический cleanup,
provider mutation и изменение repository state запрещены.

## Verdict matrix

### PASS

Только если одновременно доказаны:

- реальное закрытие starting Desktop/MCP connection;
- server-observed `client_disconnected`;
- out-of-client completion одного job;
- fresh Desktop/MCP connection;
- retrieval того же result по тому же identity без resubmission;
- один spawn, правильный event order и неизменные digests;
- успешный rollback временной configuration: baseline/restored digests равны и
  production tool list совпадает с preflight snapshot.

### FAIL

Observation дошла до соответствующей границы, но обнаружила нарушение:

- второй spawn/start или другой job вместо reconnect;
- completion до disconnect;
- одинаковые starting и retrieval connection identities;
- job/request/result digest mismatch или invalid event order;
- retrieval требует replay/resubmission;
- fixture затронул network, credentials, provider billing или production state;
- `restored_config_digest != baseline_config_digest` либо production tool list
  после rollback отличается от preflight.

### INCONCLUSIVE

Нельзя доказать поведение из-за процедуры или evidence gap:

- app/client disconnect не наблюдался сервером;
- потерян `job_id` или исходный response;
- Desktop/build/config изменились во время run;
- completion helper или state path не были заморожены;
- task возобновилась в неизвестной старой connection;
- operator отклонился от последовательности.

`INCONCLUSIVE` не превращается в автоматический retry. Новый run требует нового
явного разрешения и нового observation identity.

## Sol adjudication и что остаётся закрытым

Sol сверяет durable record, fixture state, Desktop process evidence и rollback,
затем выдаёт `accept | reject | inconclusive`. Сам fixture или Worker не может
выдать PASS.

Даже accepted PASS доказывает только exact Desktop E3 observation для
зафиксированных app/MCP/fixture versions. Он не доказывает:

- внешний sandbox/authority containment;
- настоящий provider/Opus continuation;
- H00 durable storage, leases, cancellation, liveness или retention;
- полный S00 Session Manager lifecycle и safe delete;
- scheduler, integration queue, Git, PR или deploy effects.

R04 и H00 остаются закрыты до accepted live E3 evidence **и** отдельного явного
разрешения Product Owner на следующий scope.
