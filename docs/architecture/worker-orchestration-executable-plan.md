# Worker Orchestration — исполняемый агентами build plan

> Уточнение текущего среза, 2026-09-09: текст ниже сохраняет принятый v4
> и его дорожную карту. Текущая реализация описана в [волне Scalens](../product/scalens-wave-20260909.md)
> и [операторском handoff](../../continue.md): runtime уже Rust, Opus/high
> основной Worker, xhigh — для сложных и значимых задач. Peer review выбирается
> под конкретную угрозу; доказательство окупаемости не является условием обычного
> делегирования. Старые формулировки о TypeScript, составе Workers и обязательной
> критике не задают действующий маршрут. Bounded durable jobs реализованы;
> это не объявляет завершёнными широкий H00, Session Manager или H1.

**Root model update (2026-09-05):** [IA-0004](../product/worker-orchestration-intent-amendment-0004-root-model-compatibility.md)
allows host-selected Sol or Astra as the single Root. Sol-exclusive role wording
below follows that prospective amendment; historical evidence keeps its author.

**Статус:** agent-grabbable accepted-v4 plan; bounded P00 proof components
отдельно разрешены и реализованы, H1 остаётся planning-only; bounded exact-Opus
planning/challenge работает, H00 durable transport не доказан
**Дата среза:** 2026-08-24
**Source of truth:** [accepted Product Alignment](../product/worker-orchestration-product-alignment.md),
принятые ADR и [technical specification](worker-orchestration-technical-spec.md). При
противоречии этот план останавливается и исправляется; он не переопределяет
архитектуру молча.

**Читатель:** Sol, coding Worker, Peer Critic и future maintainer.
**Обязательная предпосылка:**
[agent-native engineering foundation](agent-native-engineering-foundation.md)
определяет, что здесь означает context boundary, TDD и property contract.
**Действие после чтения:** Sol выбирает один ready slice, компилирует один
непротиворечивый Work Packet, назначает непересекающееся write ownership и
получает independently verifiable vertical result. Worker не должен заново
выбирать продукт, authority или экономическую цель.

> Planning-only phase заканчивается только по явному решению пользователя.
> Наличие этого документа само по себе не разрешает писать product runtime,
> устанавливать sandbox backends, создавать test accounts или выполнять remote
> effects.

## 1. Что строится

Полноценное single-user Rust local application сначала собирает один project
из Workstreams/Intents, Runs, Sessions, Jobs и Artifacts разных harnesses,
показывает attention/search/lineage и сохраняет closure knowledge без automatic
raw transcript preload. Тот же local-first Rust control plane превращает принятый Sol Plan Artifact в
изолированные Worker attempts, собирает tests и heterogeneous critique,
возвращает работу и critique Sol для adjudication, интегрирует только accepted
Change Artifacts и выполняет только target-bound compensable effects. Он
помнит evidence и улучшает planning/briefing/criticism через обратимые policies,
но Worker, Critic, GEPA, router и storage backend не получают authority.

MVP считается доказанным только на полном пути:

```text
project/session view → user intent → plain-language recognized Product Alignment → accepted plan
→ feasible route → one clear brief + author-independent acceptance oracle
→ contained Worker → tests → heterogeneous Critic → Sol adjudication
→ single-writer integration → Git/preview effects + compensation
→ namespaced evidence → bounded policy/economics decision
```

## 2. Непереговорные правила реализации

1. Product Alignment с complete Intent Demonstration, open disconfirmation и
   meaningful external Product Owner recognition receipt существует до
   technical planning. Первой acceptance surface является plain-language
   Decision Card; relevant Terminology Debt блокирует. Artifact не принимает
   собственный digest; jargon-only prose, generic assent, emoji, silence или
   закрытый псевдовопрос не дают accepted digest. Evidence идёт по cheapest-
   sufficient ladder, а не по фиксированному числу подтверждений.
2. Sol — единственный root planner, semantic adjudicator, integrator, policy
   promoter, final acceptance authority и authority для external-effect intent.
3. Rust проверяет identities, state transitions, capabilities, hashes,
   resources, receipts и deterministic gates; он не придумывает product
   meaning.
4. Каждый coordinator/Worker получает ровно один resolved Work Packet. Он
   dispatchable только
   когда result проверяется без автора Brief внутри bounded Attempt и пакет
   связывает acceptance oracle, Context Capsule, finite budget, maximum blast radius,
   rollback/compensation, exact Worker/model/harness identity, declared Attempt
   authority, evidence-provenance policy и typed unexpected-dependency stop.
   Любой conflict или known human/product dependency возвращается Sol.
5. Worker никогда не пишет в primary workspace, shared `.git`, remote, policy
   store или Evidence Archive напрямую.
6. Agent Shell и credential-free Execution Cell доказываются отдельно.
7. Material change всегда получает authoritative tests, cheap cross-provider
   Critic и Sol Adjudication Record.
8. Optional mechanism не продвигается без Mechanism Value Record. Safety,
   authority, durability и baseline quality не удаляются экономическим gate.
9. Every long call и effect создаёт durable identity до запуска. Unknown
   billing, quota, model, sandbox, credential или remote state fails closed.
10. Evidence local-first и project-scoped; никакой implicit cross-project query
    или cloud sync в MVP.
11. Каждый slice сохраняет last-known-good state и имеет stop/replan path.
12. Material slice получает один Domain Context/Manifest и minimum-sufficient
    immutable Context Capsule; missing knowledge возвращается typed Context
    Request, а не неограниченным repository read.
13. Material accepted requirement до implementation связан с cheapest-sufficient
    executable contract и по умолчанию проходит через walking skeleton с
    видимыми boundary fakes; маленькой обратимой правке достаточно executable
    acceptance и одного artifact. Product Owner принимает `real_required`
    promises, и Sol не закрывает их fake. Implementation Worker текущего Packet не author-ит и не
    меняет GateBundle; final validation идёт в Sol-owned workspace. Property
    test не считается gate без meaningful generator/oracle/replay, flake policy
    и independently frozen bad-behavior evidence.
14. Worker Brief задаёт admissible outcome, contracts, forbidden behavior,
    budget и gates. Ordered procedure добавляется только когда порядок сам
    является requirement или comparable evidence доказывает Worker-specific
    пользу.
15. Context, layer, trait, crate и test volume не являются целями. Boundary и
    abstraction должны давать Architecture Return и могут быть merged/removed.
16. Те же principles применяются к control plane и target project через
    scoped source-bound Agent-Native Project Baseline и incremental validity
    receipt. Audit не выдаёт readiness score, не переносит нашу архитектуру, не
    запускает второй broad scan поверх Planning evidence и не делает unrelated
    improvement prerequisite; evidence-backed Portfolio `NO_CHANGE` допустим.
17. Session Registry не принимает product meaning. ACP/native/parser operations
    capability-gated; archive является safe default, raw history не редактируется
    задним числом, а `forget_from_registry`, `move_to_system_trash` и
    `provider_delete` не смешиваются. Delete dispatchable только после
    stopped-job, recorded-knowledge и unknown-content complete
    descendant/worktree/effect cascade receipt.
18. Подчинённый coordinator создаёт child packets только внутри frozen parent
    scope/routes/authority/acceptance и finite cumulative descendant budget.
    Model/harness не задаёт роль. Новый уровень проходит тот же Marginal Value
    Gate; отдельного ContextRelay service/store/artifact нет.

### 2.1 Current Scalens H0 boundary

Текущий `orch-brief-v2` schema-v1 input — **CurrentOrchBriefInputV1**, а не
нормативный H1 `WorkPacket` ниже. Его provider-neutral
Rust-команда `scalens learning prepare` вызывает namespaced selector, добавляет только
выбранные Candidate Lessons, компилирует Brief и создаёт
`LessonSelectionReceipt` + `PreparedDelegation`. Текущий selector schema 3 учитывает все
применимые lessons в coverage. Больше трёх `instruction_required` или 4096
canonical JSON bytes их массива возвращают `PreparationBlocked`/exit 3 без
Brief и AttemptReceipt; `machine_covered` не расходуют этот бюджет,
silent `cap` exclusion запрещён. Digests связывают весь selection receipt, resolved input, actual
staged `SKILL.md` bytes, exact route/manifest и принятый UnderstandingReceipt
для execution. Optional
`boundary_contracts` передают только stable contract ID, relation, evidence
handle и frozen consumer oracle; internal task их не добавляет.

`settle` проверяет PreparedDelegation, AttemptReceipt и Sol event, сохраняет
включая rejected/zero-delivery attempt и допускает только идемпотентный replay
той же попытки. Он сам выводит exact applied lesson ID/version из проверенного
PreparedDelegation; direct event не может заявить attribution. Read-only
`evaluate-lessons` предлагает Sol `keep | narrow | retire | guard_candidate`,
но не меняет registry. Rework/fallback всегда использует fresh selector,
prepare и session. Wrapper не активирует lessons и не запускает fallback. Это
single-user host/skill authority: registry `active` означает bounded Candidate
Lesson trial, не H1 Active Policy/GEPA. H0 JSONL/registry позже импортируются в
E8/S08 как `bootstrap_external` с исходными digests/namespaces; cutover одной
миграцией выключает H0 activation и включает Rust Sol lease/`AccessContext`,
чтобы двух live policy authorities не существовало.

## 3. Контракт Work Packet

Перед dispatch Sol и Rust обязаны материализовать одну immutable структуру.
Названия полей являются normative; exact Rust serialization выбирается в
первом implementation slice и затем versioned.

```text
WorkPacket {
  schema_version
  project_id, workstream_id, run_id, session_id, slice_id, attempt_id
  root_packet_digest, parent_packet_digest?, parent_attempt_id?
  relative_actor_role = coordinator | executor | critic | repair
  actual_runtime_host_route_id
  session_closure_context_digest?
  product_alignment_digest, product_alignment_receipt_digest
  decision_card_digest, terminology_debt_digest
  comprehension_evidence_rung
  intent_amendment_digest?, intent_amendment_receipt_digest?
  plan_digest, route_digest, source_epoch_digest
  agent_native_project_baseline_digest
  agent_native_project_baseline_validity_receipt_digest
  leverage_candidate_digest?
  materiality = material | fixture_only
  objective, accepted_scope, anti_goals
  domain_context_id, context_manifest_digest
  ubiquitous_language_version
  public_contract_digests[], invariant_catalog_digest
  module_to_contract_and_invariant_map_digest, surface_coverage_digest
  excluded_surface_claims[]
  allowed_dependency_contexts[], forbidden_dependency_surfaces[]
  contract_test_portfolio_digest, architecture_fitness_policy_digest
  context_capsule_digest, context_budget
  context_request_policy_digest, context_request_budget
  subdelegation {
    allowed, allowed_roles[], allowed_route_ids[]
    remaining_depth, cumulative_descendant_budget
    child_write_and_output_surfaces[], child_acceptance_ids[]
  }
  input_artifact_digests[], required_output_artifacts[]
  dependency_slice_ids[]
  module_write_ownership[], forbidden_surfaces[]
  worker_identity { provider, exact_model, model_release, adapter }
  harness_manifest_digest, invocation_plan_digest
  skill_capsule_digests[], requested_worker_authority, safety_envelope_digest
  product_quality_baseline_digest, task_family_quality_floor_digest
  quality_contract_digest, gate_bundle_digest, gate_input_closure_digest
  gate_provenance, kernel_forbidden_surface_policy_digest
  acceptance_oracle_digest
  boundary_contracts[]? {
    contract_id, relation = consumes | provides | changes
    evidence_handle, acceptance_oracle_digest
  }
  attempt_time_resource_and_cost_budget
  maximum_blast_radius
  rollback_or_compensation_plan_digest
  human_dependency_policy_digest, unexpected_dependency_stop
  mechanism_hypothesis?
  quality_contract_acceptance_ids[]
  acceptance_commands_or_rubric[], sol_rubric_capacity_demand
  evidence_requirements[], evidence_provenance_requirements[]
  stop_conditions[], replan_owner = Sol
}
```

Dispatch gate rejects a packet when:

- any digest is absent, stale or names a mutable source;
- Product Alignment/Intent Amendment identity is absent, superseded or not
  bound with its external receipt to the Plan; objective/acceptance/policy
  fragments conflict;
- Decision Card or technical-detail separation is absent; relevant
  Terminology Debt remains open; receipt contains only generic assent or does
  not bind a recognized scenario/consequence and cheapest-sufficient evidence
  rung;
- Context Manifest, contract, invariant, test portfolio or language version is
  unresolved/incompatible with the source epoch;
- dependency or write ownership is unresolved;
- mapped writable-surface contract/invariant is neither present nor an explicit
  Sol-owned `gate_only | not_relevant` exclusion;
- selected harness/cell capability is not `proven`;
- exact Worker/model/harness identity is unresolved, requested authority is
  absent or wider than Slice, Profile or product invariants, or evidence cannot
  be attributed under the frozen provenance policy;
- child packet lacks exact root/parent lineage, widens parent intent, Quality
  Contract, GateBundle, routes, write/output surface, authority, depth or
  cumulative descendant budget, or hides its actual runtime host;
- Product Quality Baseline, Quality Contract, GateBundle/input closure or
  experiment boundary is not frozen;
- acceptance cannot be evaluated without the Brief author, Attempt budget or
  maximum blast radius is open-ended, rollback/compensation is absent, or a
  known human/product dependency can occur after dispatch; unexpected
  dependency must terminate as typed stop rather than wait or guess;
- Agent-Native Project Baseline has no frozen Audit Scope Manifest, or its
  change-surface receipt is absent/stale/uncovered for the exact project/source
  epoch; a leverage slice cites a candidate without observed problem evidence,
  upstream mechanism strategy, unchanged Quality Contract, counterfactual and
  removal path. Baseline projection reuses Planning evidence, and unrelated
  audit backlog or an unrequested broad scan alone cannot block an ordinary
  slice; `UNKNOWN` blocks only when mapped to the current Quality Contract,
  route, safety or authority, while unrelated unknowns stay explicit;
- a required Skill Capsule cannot be inspected and activated exactly;
- supplied `boundary_contracts` do not map one-to-one to stable
  consumer-facing oracles, or a `changes` relation lacks a discriminating
  consumer gate;
- required contract/invariant was truncated to meet a context budget, or the
  finite cumulative request/addendum/surface policy is absent or permits
  blanket/salami repository access;
- implementation Worker authored the same Packet's gate, a transitive gate
  input/always-forbidden architecture or policy surface is writable, or final
  validation is configured inside Worker Workspace;
- a packet eligible for integration/policy/effects is labeled `fixture_only`,
  or a `material` packet substitutes scripted for real heterogeneous critique.

## 4. Универсальный Slice Completion Record

Каждый Builder возвращает implementation evidence; Rust/Sol создают один
completion record только после independent checks:

```text
SliceCompletion {
  work_packet_digest
  requested_and_effective_invocation
  change_artifact_digest
  raw_and_structured_validation_artifacts[]
  gate_bundle_and_sol_validation_receipt_digest
  architecture_fitness_record_digest
  context_request_and_friction_record_digests[]
  agent_native_baseline_delta_digest?
  leverage_candidate_result_digest?
  critique_artifact_digest
  adjudication_record_digest
  cost_ledger_digest, outcome_record_digest
  integration_epoch_digest?
  effect_receipts[]
  accepted | rework | rejected | blocked
  next_safe_action
}
```

Worker self-report, commit hash или model score не заменяет ни одно поле.

## 5. Dependency map

```mermaid
flowchart LR
  P00["P00 Real task → local commit"] --> H00
  R02["R02 Product Owner Preview UAT"] --> PREVIEW["Observed-friction Preview backlog"]
  E3A["E3a deterministic fixture complete"] --> R04["R04 live Desktop reconnect"]
  R04 --> E3["Sol accepts E3"]
  E3 --> H00["H00 Durable Opus jobs"]
  H00SCOPE["Separate H00 scope authority"] --> H00
  PLANEXIT["Explicit end of planning-only for scope"] --> H00
  PLANEXIT --> S00
  E10["E10 Session adapters"] --> S00["S00 Local app + sessions"]
  H00 --> S00
  S00 --> S01["S01 Durable alignment + plan"]
  E0["E0 Routes"] --> S03["S03 Heterogeneous critique"]
  E7A["E7a Sol handoff"] --> S01
  E2["E2 Journal"] --> S01
  E8["E8 Archive"] --> S01
  E9["E9 Economics"] --> S01
  E1["E1 Shell + Cell"] --> S02["S02 One real Worker"]
  S01 --> S02
  S02 --> S03
  S03 --> E7B["E7b All-arm route evidence"]
  S03 --> S04["S04 Parallel integration"]
  S04 --> S05["S05 Git Autopilot"]
  E5["E5 Effects"] --> S05
  S05 --> S06["S06 Disposable preview"]
  E4["E4 RTK"] --> S07["S07 Support profile"]
  S03 --> S07
  S03 --> S08["S08 Reversible learning"]
  S04 --> S08
  E6["E6 Harness economics"] --> S08
  E7B --> S08
  S08 --> S09["S09 GEPA decision"]
  S04 --> S10["S10 Measured scaling"]
  S08 --> S10
  S06 --> MVP["H1 closed-loop MVP"]
  S07 --> MVP
  S09 --> MVP
  S10 --> MVP
  MVP --> T11["T11 Reliable local product"]
  T11 --> T14["T14 Team product"]
  T11 --> T12["T12 More routes/effects"]
  T11 --> T13["T13 Adaptive policy"]
  T12 --> T15["T15 Value-gated convergence"]
  T13 --> T15
```

## 6. Evidence gates: executable proofs before product dependency

Evidence gate может быть выполнен отдельным agent spike, но его deliverable —
reproducible conformance fixture и decision record, не обзорный документ.
Source inspection позволяет начать подготовку параллельно; `PROVEN` появляется
только после local execution на exact release.

| Gate | Ready inputs | Exact outputs | Observable demo | Stop/replan |
| --- | --- | --- | --- | --- |
| **E0 — exact subscription routes** | Luna native Codex candidate; Flash Hermes/Pi/native OpenCode candidates; clean run-owned configs | Identity receipts plus consumer-owned common-subset contract/conformance portfolio for provider/account/model/reasoning/harness/adapter, no API/fallback, quota, requested/effective invocation and degradation | One no-op/fact Capsule returns equivalent typed identity/unsupported behavior through each viable route | Any hidden billing/fallback/model ambiguity or conformance divergence rejects that exact route; MVP may proceed with one Worker only until a second route is proven, but S03 cannot |
| **E1 — Shell + Cell** | One E0 route; pinned P0/P1 candidates; hostile corpus | Separate Shell Containment and Execution Cell manifests/receipts, consumer-owned broker contracts, resource/startup trace | Harness sees provider but not repo; tool sees workspace but no bearer/remote; generated escape/authority cases fail for intended reason | Unbrokerable host tool or credential path rejects Invocation Plan; do not widen mount/network |
| **E2 — durable journal** | Requirement-linked state schemas, fake adapters and independently frozen illegal transitions | Sol-owned GateBundle, append/replay/migration fixtures, idempotency/lease/heartbeat, bounded evaluator-bound generators/event classes/flake policy and replayed shrink seeds | Kill/generate interleavings; restart reaches one correct terminal/typed unknown; double-authority/effect mutants fail and rerun cannot erase failure | Duplicate effect, lost artifact, optimistic retry, unvisited event class, non-replayable shrink or Worker-authored gate blocks design |
| **E3a/E3b — Scalens subscription job transport** | Current subscription bridge, completed deterministic credential-free fixture and Codex Desktop MCP capabilities | E3a keeps fixture durability/identity evidence; E3b adds one separately authorized live Desktop record with exact app/build/config/rollback digests and Sol verdict | Through real ChatGPT.app start one fixture job, disconnect, complete outside the client, reconnect and retrieve the same exact result/status without resubmission | Synthetic clients or longer synchronous timeout do not pass E3b; only Sol-accepted live evidence opens R04, and H00 still needs separate scope authority |
| **E4 — RTK quality/economics** | Pinned RTK release, raw corpus, candidate filter classes | Per-class raw/compact artifacts, property/round-trip recovery proof, Worker/Sol outcomes and ledger | Generated filter cases plus same tasks run raw/compact; every handle returns exact raw bytes and failing filter falls back raw | Any acceptance regression, unrecoverable evidence, tautological oracle or hidden hook rejects that class |
| **E5 — external effects** | Test Git remote; separate secret-free Vercel test account/team/project | Target-bound effect/compensation receipts, model/state freshness/idempotency/race fixtures with replayable counterexamples | Generated apply/retry/crash/compensate sequences plus push/PR/merge and unique preview reach exact verified operational states | Unscoped credential, duplicate effect, missing exact target or unproven compensation disables that adapter |
| **E6 — model × harness utility** | E0/E1 viable Flash routes, same exact model/Brief/Capsule/Envelope | Paired requested/effective runs, variance, outcome/cost ledgers and scoped decision | Hermes/Pi/native OpenCode common subset compared; native feature tested only on viable winner | No material difference keeps simplest route; do not build three full adapters first |
| **E7a — manual Sol handoff** | Journal; two scripted Sol Epochs; open-decision fixtures | Capsule/source verification, atomic lease transfer, takeover/vacancy/omitted-decision receipts | Only one Sol lease exists before/after handoff; expiry creates vacancy | Challenger never receives authority; unverified prose summary cannot transfer lease |
| **E7b — slice routing evidence** | After S03: E1 plus real viable routes and frozen all-arm slice corpus | Feasibility rejection, oracle headroom, conservative baseline and shadow-ranker records | Every candidate route actually runs through Worker × harness × Cell × validation | No full-plan causal claim; low headroom rejects learned router; not a dependency of S01 |
| **E8 — local Evidence Archive** | Evidence schemas, namespaces, two projects, Context Capsule/friction sensitive-payload class and lifecycle sequences | Local backend, retrieval/export/delete/migration/redaction, logical digest, no-self-promotion properties, Capsule/context telemetry retention/storage cost | Project A cannot query B; Capsule export obeys redaction; lifecycle never leaves policy on missing evidence; logical digest survives transform | Implicit global query, missing auth/redaction, changed identity, bearer/secret persistence or optimizer promotion blocks backend |
| **E9 — economic + leverage contract** | Versioned Product Quality Baseline, shared Contract digest, Cost/Outcome schemas, Agent-Native Project Baseline/Audit Scope/validity and Leverage Candidate/Portfolio fixtures, paired simple/Capsule-boundary/test cases | ProductBaseline/QualityContract relaxation `UNKNOWN`/new cohort, vector-only project baseline, sampling-selection and source-delta validity, separate `reuse/adapt/build_thin/not_applicable` strategy and `keep/narrow/merge/remove/defer/reject` lifecycle verdict, evidence-backed portfolio `no_change`, ledger comparison, observation/bias/expiry, rubric/ContextRequest/Sol capacity, compile/API/migration/storage maintenance and Architecture Return receipts | Hidden baseline weakening, easy-sample selection or readiness score cannot win; one complete paired architecture/leverage candidate reaches terminal decision; smaller Capsule or more tests/interfaces cannot win by proxy | Missing baseline arm/cost stays `UNKNOWN`; framework popularity, calls/findings/tokens/context/tests/interfaces, provisional or unblinded evidence cannot promote |
| **E10 — session-source lifecycle** | Pinned ACP v2/Codex app-server/OpenCode schemas; licensed parser fixtures; exact local provider stores | Common SessionSourceAdapter contract, native capability matrix, identity/lineage mappings, archive/delete semantics and adapter-drift fixtures | List/read/resume/fork/close real Codex/OpenCode sessions; generated descendants/live-job/worktree/effect/recorded-knowledge/unknown-content cases preview exact outcomes | Unsupported/unknown remains visible; recursive native delete, direct system-trash or transcript mutation cannot occur without Rust-owned deletion plan |

### Gate ownership

- Builder agent owns fixture implementation for one gate.
- A different provider/agent owns hostile or negative-case additions.
- Sol freezes success criteria and accepts the decision.
- Deterministic code owns pass/fail; a README claim or agent self-review cannot
  set `PROVEN`.
- The implementation Worker of a Work Packet never authors its GateBundle.
  Sol or an independent actor freezes negative fixtures before GREEN; final
  validation runs from the Sol-owned validation workspace.

## 7. MVP vertical slices

Each slice below is independently demoable. A slice may touch several logical
modules because horizontal «all schemas first / all adapters later» work is not
accepted. Module ownership is exclusive within an active wave.

### P00 — One real Proof Slice to a checked local commit

`risk: high` · `depends: [accepted v4, current qualified Scalens substrate]` ·
`does_not_satisfy: [H00, S00–S10]`

**Implementation status (2026-08-23):** accepted real repeat завершён через
bounded Rust `scalens p00`, который связывает `plan`,
двухфазный `prepare`, read-only `status` и `finalize` с Understanding/receipt,
review/adjudication, guarded learning и trusted local Git contracts. Node
snapshot/source epoch и Python checkpoint/Git stage остаются fixed digest-bound
`bootstrap_external` adapters; Product Alignment, model work, Critic/repair и
Sol adjudication остаются внешними этапами текущего Scalens. Run
`5c0e5854-9dd0-459e-9343-5ed1359e8c5e` создал проверенный локальный commit
`f1b0b8f183ca3f82b01bb61da303056495b60354` и Closure без primary/remote
effects. Текущий evidence route принадлежит `continue.md`. Это не H00/S00–S10.

**User-visible outcome:** one real repository task ends in a checked local
`codex/...` branch/commit and a plain Closure without Git questions. No push,
PR, merge or deploy occurs; primary checkout and remote state remain unchanged.

**Inputs:** accepted Product Alignment v4/IA-0003; one bounded real task and
Quality Contract; current proven route/profile/skill identities; host
deterministic gate; current local learning evidence; legacy isolated-worktree
snapshot semantics and dirty-tree tests as prior evidence only.

**Ordered proof path:**

1. Before model spend the trusted host captures source status and creates an
   immutable isolated baseline of HEAD plus admissible tracked, staged and
   nonignored untracked state. Concurrent source change, unsafe symlink,
   unknown Git identity or size/capability boundary fails typed.
2. Sol performs proportional Product Alignment and accepts one short plan.
3. Route selection chooses the smallest finite economically justified topology;
   sparse evidence is recorded as hypothesis, not promotion.
4. Every coordinator/executor/Critic receives one frozen packet, curated
   context/MD/source handles, relevant prior failures, exact tools and the
   currently required `ponytail` + `orch-worker` Skill Capsules.
5. Each executing actor returns a valid Understanding Receipt before execution.
6. One Worker produces a real Change Artifact only in the managed copy.
7. The trusted host runs the frozen deterministic gate and preserves raw
   evidence; a cheap independent Critic reviews the immutable artifact.
8. Sol labels each finding. At most one confirmed-defect repair is allowed;
   every affected gate reruns and the Critic/repair cost remains visible.
9. Sol accepts or emits typed terminal failure. Acceptance is impossible on
   Worker/Critic self-review or stale gate evidence.
10. After acceptance only, the trusted Git stage creates a collision-safe local
    `codex/...` ref and one commit above the snapshot baseline, then verifies
    commit tree, checks and unchanged primary/remote state.
11. Closure records outcome, branch/commit, checks, Critic/adjudication, repair,
    unresolved work, exact actor identities, complete cost and one learning
    Observation with raw evidence handles.

**Implementation boundary:** reuse or extract only the already-tested
snapshot behavior needed by Scalens. Do not copy Opus-specific model, subscription,
cleanup or no-integration authority and do not create a generic workspace
framework. P00 needs one thin provider-neutral seam and one runnable closed-loop
check.

**Acceptance evidence:** accepted task delta; branch/commit resolves to the
verified tree; all frozen checks green after the last change; independent
Critic and Sol verdicts linked; primary checkout/source status and configured
remote refs unchanged; no external effect; Closure and learning Observation
recoverable. A typed failure is useful diagnostic evidence but does not pass
P00.

**After P00:** H00 and S00–S10 remain required exactly as written. One run
cannot promote a route, skill ritual, delegation depth or lesson.

### Bootstrap control plane for H00–S02

H00–S02 cannot depend on Rust mechanisms that these slices have not built yet.
Before dispatch, Sol freezes the same semantic content as external, immutable
files and hashes: scope/authority, Quality Contract, acceptance rubric or
GateBundle, source epoch, blast radius, cost budget and result provenance.
Fields whose future enforcement mechanism does not yet exist are marked
`bootstrap_external` with their exact verifier, never `not_applicable` merely
to weaken the floor.

Deterministic repository tests remain the acceptance oracle. A different
provider supplies the bounded challenge/negative cases where heterogeneous
criticism is required, and Sol adjudicates each finding manually. The current
Scalens subscription bridge may provide that challenge only under its existing exact
model/subscription/sandbox guards. Manual planning, review, evidence storage
and Sol time enter the Cost Ledger. S01/S02 then migrate these external
artifacts into the kernel without retroactively claiming that the kernel
enforced earlier runs.

### H00 — Existing Scalens subscription job hardening

`risk: high` · `depends: [E3]` · `mode: current-runtime scope only after explicit permission`

**Outcome/demo:** exact Opus 5 job receives durable identity before Claude
spawn. A client disconnects during a long job; another call retrieves current
status/progress/log handle and the same terminal result without paying for a
second run. Crash, cancel, heartbeat inactivity and absolute-budget cases reach
one attributable terminal/unknown state. Existing subscription, model, quota,
sandbox, worktree and Sol validation behavior is unchanged.

**Inputs:** current bridge, E3 contract, pinned MCP/Claude capabilities, frozen
negative identity/billing/sandbox fixtures and existing Scalens subscription bridge tests.

**Required outputs:** versioned job schema/state machine, status/result/cancel
surface, append/replay/reconcile storage, liveness policy, migration from
synchronous records, content classification, byte quota/accounting, integrity,
redaction, visible usage and explicit cleanup, updated MCP/runtime descriptions
and deterministic disconnect/crash/orphan/storage-limit tests. Credentials,
OAuth and redundant raw prompts are never stored; an unretrieved terminal
result is never silently expired.

**Write ownership:** existing
the Scalens subscription bridge MCP server sources, synchronized runtime contract and
directly relevant references/evals only. It must not create Worker
Orchestration Rust runtime or change primary-workspace/effect authority.

**Stop/replan:** exact subscription/model/billing proof weakens, Codex Desktop
cannot retrieve task results and fallback job tools are infeasible, storage
would retain credentials/raw prompts, or bounded cleanup cannot preserve an
unretrieved terminal result. Long-term retention remains an explicit later
Product Owner decision rather than an adapter default.

**Economic hypothesis:** recovered results and avoided duplicate quota exceed
bridge storage/protocol/maintenance cost. The optional Rust rewrite is not part
of this slice.

### S00 — Rust local application and cross-harness Session Manager

`risk: high` · `depends: [H00,E10]` · `mode: AFK after Sol freezes session contracts`

**Outcome/demo:** a local Rust application opens a fixture project containing
at least 60 mixed Codex/OpenCode sessions plus deterministic Hermes/Pi/Claude/parser
fixtures. Imported legacy sessions begin `workstream = unassigned,
closure = missing`; reviewed proposals group them by Project/Workstream/Run. It
shows lineage and
running/waiting/blocked/completed attention, searches goals/decisions/messages,
and resumes/forks the exact native Codex/OpenCode session. Hermes/Pi/Claude fixtures
prove discovery/search plus visible `unsupported/unknown` mutation. Starting a
similar intent offers `continue | fork | start distinct` without auto-merging.

A completed and an interrupted session create closure receipts; an unreviewed
legacy session remains `knowledge_unknown`; a fresh
Project Memory query returns accepted decisions and unresolved work without
preloading all transcripts. Archive follows the accepted 2026-08-16 raw-byte
ownership policy (immutable local raw-transcript snapshot with digest, visible
size, export and cleanup) and unarchive does not start a process. A live job remains in
attention until a proven stop. Delete fixtures cover Codex descendants,
OpenCode recursive children, live job, dirty worktree, effect, sole recorded
decision owner and missing Closure Receipt. Unsafe deletes are blocked; safe
actions distinguish `forget_from_registry`, `move_to_system_trash` and
`provider_delete` and produce verified residual/deletion receipts.

**Preview evidence (2026-08-16):** the local Codex + DeepSeek surface now lets
the user author/edit a session-bound Closure Receipt, requires an explicit
review gesture and nonblank goal/outcome/next action, persists it through the
registry and finds decisions/unresolved work after restart. Corrupt stored
closure data blocks overwrite, and provider transcript bytes remain untouched.
This satisfies the bounded Closure authoring proof only; it does not prove
automatic extraction, Sol semantic review, provider lifecycle conformance or
complete S00.

**Inputs:** E10 conformance results; accepted raw-history ownership and
Hermes/Pi/Claude lifecycle scope (2026-08-16 Preview decision: immutable local
raw-transcript snapshot; no OpenCode/Hermes/Pi/Claude adapter in this Preview);
accepted Project/Workstream/Session
schemas; CatheadOwl/session-manager and Goose licensed-code reuse spike;
Agent Deck/Nimbalyst behavior fixtures; one Rust-native presentation candidate;
synthetic and read-only local sessions.

**Required outputs:** Rust application/read-model boundary; embedded
SessionRegistry and full-text index; Project/Workstream/Session records; typed
execution/preservation state; SessionSourceAdapter and real Codex/OpenCode
adapters; deterministic ACP/parser fake; lineage, liveness and attention;
Closure Receipt, ProjectMemoryQuery, Deletion Plan/Receipt; schema migrations,
adapter drift and 60-session performance/attention tests.

**Primary context/write ownership:** Identity/State Kernel
(`session_registry`, journal/storage migrations), Planning
(`project_memory`) and presentation adapter (`application`). Native provider
stores are read-only except a frozen proven lifecycle action; user repositories
and active worktrees are never implementation fixtures.

**Acceptance evidence:** property/model sequences for create/resume/fork/
close/archive/delete and crash/reconcile; title/cwd collisions cannot merge
identity; raw transcript bytes remain immutable; no automatic whole-project
transcript context; every destructive operation rejects incomplete cascade,
live work, unknown adapter/content state and path escape; `AuthorityVacant`
permits read/search/open/export but rejects launch/resume/fork/semantic
acceptance/delete/effects; non-Rust application code is absent unless Product
Owner separately approved it.

**Stop/replan:** native schemas cannot be pinned, parser license/attribution is
unclear, adapter drift changes delete semantics, or closure extraction would
grant a weak model semantic authority: narrow the affected adapter to
read/search while retaining typed unsupported operations; do not emulate
destructive capabilities. If Rust-native presentation cannot satisfy the
accepted product path within a bounded spike, return an Open Product Decision
to the Product Owner (alternative Rust surface, explicitly approved non-Rust
UI, or scope/timeline change); never silently cut an H1 product promise.

**Economic hypothesis:** time-to-find/resume and lost/duplicated work improve
enough to justify registry/index/parser maintenance. Vector search and a large
UI framework are excluded until incremental value is measured.

### S01 — Durable accepted alignment, plan and fresh-Sol handoff

`risk: high` · `depends: [S00,E2,E7a,E8,E9]` · `mode: AFK after Sol freezes intent`

**Outcome/demo:** a one-slice user request first becomes an accepted Product
Alignment, then an accepted Plan Artifact and durable run. Intent fixtures
prove that generic «да», emoji, silence and a closed «правильно ли я понял?» do
not advance state. Jargon-heavy prose without a Decision Card and open
decision-bearing Terminology Debt also remain blocked. A meaningful
correction, recognizable scenario/consequence choice, deliberate accepted
unknown or response after an observed reversible artifact advances state after
Sol's useful outcome, actions/non-actions, recommendation, consequence if
wrong, cheapest next evidence, plausibility, scenarios/done and open
disconfirmation. A small reversible fixture closes cheaply; a difficult-effect
fixture requires stronger evidence without a literal seven-step ritual.
The client is killed; a fresh process retrieves the same state.
Authority transfers manually from one Sol Epoch to another after source
verification, never exists twice, and an expired lease yields
`AuthorityVacant`. Journal crash/replay uses a scripted control-process fake,
not a Worker dispatch; the first dispatchable Work Packet appears in S02.

**Inputs:** one user intent plus Product Owner correction/scenario choice,
post-observation response and deliberate accepted-unknown fixtures; jargon-only
and terminology-translation negative fixtures;
repository/source snapshot; active ADR
set and agent-native foundation; provisional logical Domain Context Map v0; one
scripted no-op route; E2/E7a/E8/E9 contracts. A live subscription route is
deliberately not a prerequisite for this durable control-plane slice.

**Required outputs:** current accepted Product Alignment Artifact, Decision Card,
Terminology Debt set, selected evidence rung and separately digest-bound
external recognition receipt; Plan Artifact v1; Execution Slice v1;
Delivery Route
Candidate and feasibility receipt; non-dispatchable Work Packet Draft with a
typed `missing_execution_context` blocker; provisional Domain Context Map v0, Planning
Context Manifest only for Planning plus published Identity/State Kernel
contracts actually consumed by S01, module→context map, Ubiquitous Language,
Invariant Catalog and Contract/Test Portfolio; Product Quality Baseline,
Quality Contract and immutable GateBundle; **no Execution Context Manifest or
Worker Context Capsule yet**;
initial Cost Ledger/Outcome Record; Run Journal replay; Evidence Namespace;
Handoff Capsule; Open Product Decision and `AuthorityVacant` negative fixtures;
Architecture Fitness Record, Context Friction schema and initial build/test/
public-API baseline for later Architecture Return; bounded `control_plane`
Agent-Native Project Baseline plus Audit Scope/validity receipt covering only
S01-consumed surfaces, with no global readiness score or future-product scan.

**Primary context/write ownership:** Planning (`planning`) plus explicitly
listed mechanical Identity/State Kernel contracts in `journal`/minimal
`evidence`; `economics` records are published to Improvement rather than direct
semantic writes. Host/workspace/effects use fakes.

**Acceptance evidence:** incomplete Intent Demonstration/Decision Card,
self-issued receipt, jargon-only surface, generic assent or relevant
Understanding/Terminology Debt blocks planning. Technical detail remains
retrievable but cannot substitute for plain-language recognition. Accepted
Alignment digest binds the external receipt, recognized consequence, evidence
rung and Plan; a material change requires Intent Amendment. Plan conflict blocks
dispatch; DAG/source/GateBundle
digests are stable; Quality Contract criteria have discriminating evidence;
module→context mapping makes dependency fitness non-vacuous; evaluator-bound
state generators record event hits and replayed counterexamples; independently
frozen duplicate-effect/split-authority mutants fail; final validation runs in
Sol workspace; missing decision blocks handoff; one authority lease and local
namespace survive restart. No unconsumed future Context artifact is required.

**Economic hypothesis:** durable planning overhead costs less than lost runs,
forgotten constraints and Worker rework. This slice establishes baseline only;
durability and Planning Gate are mandatory, not removable.

**Stop/replan:** product intent cannot be responsibly demonstrated in the
user's language, a decision-bearing term remains untranslated, or Product
Owner has not corrected, chosen, responded after observation or deliberately
accepted the unknown; journal cannot distinguish
unknown external state; handoff relies on prose instead of source IDs; schema
requires global evidence scope.

### S02 — One real Worker proves a contained fixture path

`risk: high` · `depends: [S01,E1]` · `mode: AFK`

**Outcome/demo:** one exact E0-proven Worker route receives one narrow coding slice
and minimum-sufficient Context Capsule in a disposable fixture repository,
works outside the primary checkout, passes one authoritative RED→GREEN gate and
returns a Sol-reviewed Change Artifact.
Because the Critic is scripted until S03, the Attempt is explicitly
`fixture_only/critique_substituted`: it cannot enter Integration Queue,
publication or learning/economic promotion evidence.

**Inputs:** S01 accepted artifacts and provisional Context Map; disposable
fixture repository/source epoch; proven route/Manifest; Shell+Cell manifest;
minimal approved Skill Capsule; consumer-owned Host/Cell contract portfolio;
independently frozen GateBundle with correct Sol-run RED. Before Worker
dispatch, Sol/Rust project a fixture-scoped Agent-Native Project Baseline,
Audit Scope and validity receipt from the same source facts used to freeze the
Work Packet. The Packet also freezes an author-independent acceptance oracle,
Attempt budget, maximum blast radius, rollback/compensation, exact
Worker/model/harness identity, declared Attempt authority,
evidence-provenance policy and proof that no known human/product dependency
remains inside the Attempt.

**Required outputs:** Worker Attempt; requested/effective Invocation receipt;
private Workspace/Cell lease; first Execution Context Manifest, coverage/
exclusion map, immutable Context Capsule activation and finite ContextRequest
Policy; insufficient-Capsule plus deterministic addendum/exhaustion fixtures;
acceptance-oracle, budget-exhaustion, blast-radius, rollback and unexpected-
human-dependency typed-stop fixtures;
fixture-only Agent-Native Project Baseline/Audit Scope/validity receipt bound to
the dispatched Work Packet;
fixture-only Change Artifact; raw example/contract/property/fitness tests;
GateBundle/final validation receipt; scripted Critique; Adjudication; completion
record; descriptive cost/outcome ledger from plan through review; disposable
`target_project` audit fixtures where one over-engineered Leverage Candidate is
rejected/narrowed and one `NO_CHANGE` result is valid.

**Primary write ownership:** `hosts`, `safety`, `workspace`, `briefing`, narrow
`validation`; S01 artifact schemas change only through migration.

**Acceptance evidence:** Worker cannot read primary checkout, unrelated files,
credentials or remote; no direct Archive write; expected RED and final GREEN;
source tree fingerprint is unchanged; Sol can reject a technically green but
out-of-scope change; the kernel rejects every attempt to integrate, publish or
promote evidence from this fixture-only artifact; every viable adapter obeys
consumer-owned common-subset semantics; missing context cannot silently widen
repository access or reconstruct it via cumulative addenda; a Capsule omitting
a mapped invariant is rejected by coverage/fitness before Worker trust; Worker
cannot change any transitive gate input or always-forbidden surface and final
validation does not run in its Workspace.
Known human/product dependency blocks dispatch; an unexpected dependency ends
the Attempt with typed evidence instead of waiting or allowing Worker choice.

**Economic hypothesis:** this slice measures the setup and execution cost of a
highly specified cheap Worker without claiming product equivalence. The first
eligible economic comparison begins only after S03 supplies the real
heterogeneous quality floor. S02 records a descriptive paired fixture baseline:
Capsule path versus whole-module source path at one fixture Quality Contract,
including build/test/API/storage/Sol-request cost; it cannot promote either arm.

**Stop/replan:** exact subscription identity changes; built-in tools bypass
broker; required tool unavailable; Worker needs a product/architecture choice;
the Work Packet repair cap is exhausted or a failure signature repeats without
improvement.

### S03 — Real heterogeneous Peer Critic and role rotation

`risk: high` · `depends: [S02,E0,E1]` · `mode: AFK`

**Outcome/demo:** second provider route reviews immutable work from the first.
Frozen cases include seeded true defects, clean changes and misleading
suspicions. Exact E0-selected Worker A/B routes rotate Builder/Critic roles;
Sol labels valid, false
and missed findings by severity. After fixture calibration, one narrow real
project Change Artifact passes the complete material loop and becomes the first
artifact eligible for Integration Queue. The first external target is
**Battleship** and the Packet is CPU-only, contract-preserving and narrow;
GPU/large solver/profile gates remain excluded until resource evidence.

**Inputs:** two proven provider identities; read-only inspected clean Battleship
source epoch and one Product-Owner-approved bounded task; Planning evidence;
Change Artifact; Quality Contract; Critic Policy; frozen
review corpus. Before the first material Work Packet dispatch, Sol/Rust project
the target-scoped Agent-Native Project Baseline, Audit Scope and validity
receipt from that Planning evidence.

**Required outputs:** Critique Artifact; per-finding Adjudication; Builder and
Critic candidate lessons kept separate; role/topology receipts; critic
precision/recall-like diagnostics plus Sol-review cost; route substitution/
conformance records against one public contract portfolio; repeated paired
Capsule-vs-whole-module fixture from S02 under the real heterogeneous quality
loop, complete Cost/Outcome/Architecture Return evidence and explicit decision;
first real `target_project` Agent-Native Project Baseline, Audit Scope/validity
receipt and bounded Leverage Portfolio assembled from already required
Planning/dispatch evidence, with the baseline/receipt frozen before material
dispatch; candidates do not block the requested change without frozen
necessity and no second broad scan is permitted.

**Primary write ownership:** `review`, `portfolio`; Host Adapter changes remain
with E0/E1 owner unless an adapter defect is proven.

**Acceptance evidence:** Critic sees target digest and evidence, not writable
workspace; cannot accept or train Builder; Sol records missed known defects;
cross-provider identity is exact; same-provider fallback is rejected; Critic
receives Context/contract views rather than Builder-private implementation;
route substitution cannot change typed common-subset behavior.
Negative property/contract fixtures are frozen before GREEN by Sol, the other
provider or a preconfigured mutator—not the current implementation Worker—and
the paired context arms share one Product/Quality Contract digest.

**Economic hypothesis:** mandatory cheap second view reduces escaped defects or
Sol search effort enough to justify its call. If current Critic adds noise, it
remains a minimal second view while Critic Policy becomes an improvement target;
the baseline quality promise is not silently removed.

**Stop/replan:** no second exact route; critique target mutates; Sol cannot
attribute findings; Critic requires broader authority than review evidence.
Battleship is also replanned if the source is no longer clean, the only useful
acceptance requires GPU/expensive full-profile gates, or the requested change
cannot remain one independently verifiable Packet. Entropy/Netstead do not
silently replace it before their dirty-state/effect entry conditions pass.

### S04 — Parallel private work and single-writer integration

`risk: high` · `depends: [S03]` · `mode: AFK`

**Outcome/demo:** at least two independent slices run concurrently in private
workspaces. Accepted Change Artifacts advance one ordered green Integration
Epoch. Seeded merge conflict or regression leaves previous green state intact
and produces a Conflict Artifact.

**Inputs:** multi-slice Plan DAG; Run Baseline; two Workers; independent write
ownership; validation order.

**Required outputs:** workspace/resource leases; Change Artifacts; Integration
Queue; green Epochs; Conflict Artifact; mechanical repair or Sol escalation;
generated interleaving seeds/minimal counterexamples; resource/integration
ledgers and Architecture Fitness Records.

**Primary write ownership:** `workspace`, `integration`, scheduler/resource
ledger. No effect adapter yet.

**Acceptance evidence:** no shared writable source/`.git`/ports/caches/services;
completion order cannot reorder semantic dependency; `merge-tree` or fallback
matches final tree; regression never advances Epoch; crash replay is idempotent;
generated ownership/lease/order interleavings kill representative overlap,
reorder and non-green-advance mutants.

**Economic hypothesis:** parallelism shortens time-to-green more than it adds
Cell startup, resource pressure, conflicts and Sol review. Real concurrency
starts at two; `10 + 10` remains S10 stress evidence.

**Stop/replan:** ownership overlaps without order; machine backpressure cannot
be enforced; conflict changes product meaning; queue loses provenance.

### S05 — Default Git Autopilot through checked merge

`risk: high` · `depends: [S04,E5]` · `mode: AFK with test remote only`

**Outcome/demo:** an accepted Integration Candidate becomes coherent commits,
compare-and-swap push, PR create/update and check-governed merge without a Git
question to the user. Plain-language undo creates a checked compensating
revert/effect chain and reports residual history.

**Inputs:** green Integration Epoch; visible Autopilot Authority Profile; test
remote; required checks; E5 effect contract.

**Required outputs:** inspect/plan/preflight/apply/verify receipts for each Git
effect; Effect Chain; compensation plan/receipt; activity view; race/stale-ref
fixtures; generated idempotency/crash/compensation sequences with replay seeds.

**Primary write ownership:** `effects/git`, remote-test fixture, user-facing
effect summary. Workers remain unchanged and credential-free.

**Acceptance evidence:** Worker cannot address remote; stale ref fails before
apply; duplicate idempotency key has one effect; checks gate merge; undo uses
new history rather than hidden reset; primary dirty checkout is untouched;
sequence properties distinguish duplicate-effect, stale-apply and fictional-
history-erasure implementations.

**Economic hypothesis:** Autopilot removes more user technical intervention and
delivery latency than controller/Sol/remote maintenance costs. Authority and
compensation are mandatory for the default UX, not optimized away.

**Stop/replan:** credential scope unknown; branch protection cannot be read
freshly; target is not run-owned/configured; compensation is undefined.

### S06 — Disposable Vercel Preview and exact compensation

`risk: high` · `depends: [S05,E5]` · `mode: AFK in isolated test account`

**Outcome/demo:** one accepted web artifact deploys to a unique preview in a
separate secret-free test account/team/project, passes marker/health checks,
then exact deployment deletion is verified. It never touches production alias,
data or environment variables.

**Inputs:** accepted artifact digest; test account profile; proven project/team
scope; `create_disposable_target` adapter capability.

**Required outputs:** deploy inspect/plan/preflight/apply/verify receipts;
unique target identity; health/marker evidence; delete and unavailability
receipts; residual report; bounded apply/retry/fail/compensate state-model
counterexamples.

**Primary write ownership:** `effects/vercel-preview`; Git adapter is consumed,
not modified.

**Acceptance evidence:** wrong project/team/alias is refused; health proves
expected artifact; compensation addresses exact ID; URL no longer serves;
credential never enters Workspace/Cell/evidence; every generated valid sequence
ends in the declared exact-target operational state or typed uncertainty.

**Economic hypothesis:** an automatic disposable environment closes the user
delivery loop with less total effort than manual preview setup. Production
rollback is not inferred from this result.

**Stop/replan:** project-scoped boundary is unproven; secrets/data present;
delete cannot be verified; non-web project has no compatible capability.

### S07 — Portable Default Support Profile and RTK shadow

`risk: medium` · `depends: [S03,E4]` · `mode: AFK`

**Outcome/demo:** Sol selects a small role-specific profile. Ponytail is
materialized and proven active for a compatible Worker; Scalens subscription bridge is
correctly rejected as host-bound; Graphify contributes only a bounded
provenance-preserving planning digest on a relational case; RTK is shadowed per
filter class with exact raw recovery and becomes default-on only after one
shared-Quality-Contract material comparison, real heterogeneous Critic and Sol
decision.

**Inputs:** approved skill sources/revisions; quarantine policy; Host capability
manifests; relational/trivial fixtures; E4 corpus.

**Required outputs:** immutable Skill Capsules and activation receipts;
compatibility/rejection artifacts; Graph Evidence Digest; RTK Mechanism Value
Records; raw recovery handles; Skill/Context Capsule immutability and per-filter
round-trip property records; separate RTK, Ponytail and Graphify Leverage
Candidates with exact source/reuse boundaries, upstream strategies, lifecycle
verdicts and no bundled adoption score. If none clears its gate, the Portfolio
records evidence-backed `NO_CHANGE` rather than fabricating adoption.

**Primary write ownership:** `skills`, `support`, `evidence/compression`.

**Acceptance evidence:** complete referenced files are inspected; Capsule is
read-only/content-bound; missing required Capsule blocks dispatch; trivial task
does not trigger Graphify; RTK cannot touch identity/security/test/effect
receipts; generated mutation attempts cannot change an in-flight Capsule;
every compact handle returns exact raw bytes and failure returns raw view;
fixture-only/S02 evidence cannot promote Ponytail, Graphify or RTK behavior.

**Economic hypothesis:** Ponytail reduces unused design, Graphify helps only
relational planning, and promoted RTK classes reduce context/latency without
changing accepted outcomes. Each mechanism has a separate gate; «support
bundle enabled» is not evidence.

**Stop/replan:** skill license/provenance unknown; activation is only claimed by
model; Capsule mutates; Graphify loses source status; RTK raw bytes unavailable.

### S08 — Namespaced reversible learning memory

`risk: medium` · `depends: [S03,S04,E6,E7b,E8,E9]` · `mode: AFK`

**Outcome/demo:** repeated comparable outcomes create observations and one
Candidate Lesson, but a single run never changes live behavior. Local Archive
exports one project, denies another project's query, refuses deletion while a
policy depends on evidence, then deletes a closed fixture with receipt.

**Inputs:** Planning Evaluation and Adjudication Records; exact release/policy
identities; Task Family proposals; local EvidenceStore backend; economic
records.

**Required outputs:** Working Set/Digest/Archive tiers; Comparable Cohort query;
three-level Worker/Planning/Harness policies; Candidate/Established/retired
lesson lifecycle; maintenance debt/yield/backstop; namespace export/delete;
AccessContext checks, cleartext logical digest/storage transform, delete after
dependency retirement or provenance tombstone; Sol Promotion/Rollback records.
Generated namespace/provenance/retire/delete/expiry sequences and persisted
counterexamples are part of the portfolio. Context Capsule payload, exclusions,
requests and friction have an explicit sensitive-structure redaction/retention/
export class plus storage/maintenance ledger.
One project-scoped audit view joins Planning/Context/Safety/Harness/Critic/
Integration/Effect and human-interruption evidence by canonical identities
without copying events or enabling cross-project learning.

**Primary write ownership:** `policy`, `evidence/store`, `economics/review`.

**Acceptance evidence:** lexical similarity/repository alone cannot define
cohort; counterexample required; one observation cannot promote; optimizer or
Critic cannot write active policy; source is retrievable; namespace isolation
and release expiry pass; seeded self-promotion, cross-project read and active-
policy-on-deleted-evidence implementations fail.

**Economic hypothesis:** reusable lessons reduce future clarification, rework
or review more than archive/curation/prompt maintenance costs. Maintenance can
remove stale guidance; policy size is not rewarded.

**Stop/replan:** no comparable outcomes; lesson is a one-off workaround;
evidence dependency/provenance lost; retention/delete semantics ambiguous;
policy conflict unresolved.

### S09 — First bounded GEPA planning-policy decision

`risk: medium` · `depends: [S08]` · `mode: AFK except final Sol decision`

**Outcome/demo:** pinned credential-free Python GEPA receives one frozen
`DecisionCardPolicy` dataset and holdout, proposes a translation/contrast delta
without changing frozen intent, and reaches a terminal `PROMOTED` or `REJECTED`
decision within immutable evidence/time/resource limits. Shadow cannot extend
itself.

**Inputs:** Decision Card/Terminology Debt component; paired plain-recognition,
jargon-only, accidental-assent and unnecessary-ceremony cases; train/holdout
manifest; evaluator digest; baseline variance; Rust-mediated optional proposal
route and laboratory budget.

**Required outputs:** environment/source manifest; dataset export; GEPA
experiment manifest; candidate delta; regression/shadow results; Mechanism
Value Record; Sol decision and rollback version; holdout-immutability,
credential/live-state isolation and no-self-extension property records.

**Primary write ownership:** `laboratory` and experiment fixtures. Live
`planning/policy` changes only through Sol Promotion Gate.

**Acceptance evidence:** sidecar has no credentials/live state; cannot mutate
safety/manifests/allowlists; holdout is untouched during search; boundary
forces terminal decision; promotion can roll back exactly; seeded candidate
that changes product meaning, rewards generic assent, tests vocabulary, writes
live policy or extends its own experiment is rejected. Approval rate, reading
grade and term count cannot promote a candidate without downstream recognition,
late-correction/rework and friction evidence.

**Economic hypothesis:** planning-policy improvement saves more downstream
Worker/Critic/rework cost than dataset, proposal, evaluation and maintenance.
`REJECTED` is a successful experiment outcome when value is absent.

**Stop/replan:** evaluator can be gamed by proxy; data leakage; proposal calls
bypass Host Adapter; experiment asks to mutate product intent or safety.

### S10 — Measured portfolio scaling and first Economics Review

`risk: medium` · `depends: [S04,S08,E9]` · `mode: AFK`

**Outcome/demo:** scheduler grows from one to several real Workers, then runs a
scripted `10 Luna + 10 Flash` stress topology. It finds the proven concurrency
envelope. A complete Economics Review keeps/narrows/removes optional mechanisms
and demonstrates that the system can delete ceremony.

**Inputs:** resource ledger; failure-injection corpus; route/topology records;
all Mechanism Value Records; S01 build/test/public-API baseline and S02/S03
paired Capsule-vs-whole-module evidence; compile/API/migration/redaction/storage/
test-maintenance cost; release identities.

**Required outputs:** stepped concurrency curves; quota/cooldown/machine/queue/
Sol-review distributions; typed Sol adjudication capacity/backlog, batch setup
and Epoch-handoff pressure; failure attribution; stop point; Economics Review;
stale/keep/narrow/remove decisions; grouped Context Friction Records, Boundary
Evolution Candidate or justified no-headroom result, Context Capsule/contract
diagnostics and Architecture Return decision `KEEP | NARROW | MERGE | REMOVE |
finite experiment` for boundary candidates. At least one complete paired
candidate must terminate `KEEP | NARROW | MERGE | REMOVE`; a new finite
experiment may be useful but does not satisfy this H1 output alone.
At least one dual-scope Leverage Candidate also reaches a terminal decision on
paired downstream evidence; internal dogfood alone cannot prove target-project
generality. Portfolio `NO_CHANGE` remains valid only with frozen inspected
scope, explicit unknowns/headroom evidence and a reopen condition.
For Battleship, paired evidence means two predeclared arms inside one
Product-Owner-approved narrow task, unchanged Quality Contract/source epoch and
the same blast radius; it does not authorize a second feature. If only one arm
is approved or a safe pair is infeasible, target-project generality ends H1 as
terminal `defer` with no promotion claim, while the separate internal paired
Architecture Return candidate still must complete.

**Primary write ownership:** `scheduler`, `portfolio/economics`, load fixtures;
no new authority.

**Acceptance evidence:** backpressure/leases survive crash; last-known-good
integration remains; stress does not imply real default; tails are reported;
every material artifact/finding keeps an individual Sol verdict even if one
immutable batch reduces setup; at least one optional mechanism receives a
falsifiable decision; no proxy-only promotion; smaller context, more traits or
more generated cases cannot win without unchanged Product/Quality Contract and
downstream accepted value; review can delete architecture ceremony.

**Economic hypothesis:** parallelism and support compound until marginal
accepted value no longer exceeds quota, latency, machine, integration and Sol
review. The selected default stops before that point.

**Stop/replan:** outcome attribution collapses under concurrency; quota state
unknown; reviewer becomes bottleneck; safety/quality floor regresses; review
cannot allocate maintenance cost.

## 8. Safe execution waves and write ownership

Sol may schedule only slices whose dependencies and exclusive module ownership
are both satisfied.

| Wave | Parallel work allowed | Integration checkpoint |
| --- | --- | --- |
| **WP — Proof Slice** | P00 only; no H1 module build or remote effect | One accepted real task reaches a checked local commit and Closure without primary-checkout mutation; no route/depth/lesson promotion |
| **W0 — source/probe preparation** | E0 route configs, E1 hostile corpus, E2/E7a state fixtures, E3 transport fixtures, E4 raw corpus, E5 targets, E8/E9 schemas, E10 ACP/native/parser source and license review | No product dependency promoted; Sol reviews exact source/licenses and gate definitions |
| **W1 — executable evidence** | E0–E5, E7a, E8–E10 where local resources do not collide | Gate receipts frozen; unknown/unsupported remains typed |
| **W2 — reliable planner then session shell** | H00 first, then S00; E6 paired-harness preparation may continue on disjoint fixtures | Durable Opus jobs; Rust local app/registry/adapters/search/archive/delete safety |
| **W3 — durable planning spine** | S01 only | Alignment/Plan/Journal/Archive/Economics plus only consumed Planning/Kernel contracts |
| **W4 — one Worker fixture** | S02 only; support/RTK preparation may continue without promotion | One real contained fixture path; no material integration or promotion yet |
| **W5 — diversity + eligible support** | S03, then S07 and E7b on disjoint ownership; mechanism-specific E6 comparisons | Real Critique/Adjudication, eligible support decisions, route headroom and exact model × harness evidence |
| **W6 — integration/effects** | S04, then S05 and S06 sequentially by effect dependency | Green integrated candidate, compensated remote/preview effects |
| **W7 — learning** | S08, then S09; S10 load harness can prepare separately | One terminal GEPA decision, one Economics Review, measured envelope |

Two agents may never concurrently own the same logical module or migration.
Agents can parallelize tests/fixtures only when output paths, ports, caches,
remote refs and store namespaces are disjoint. Sol alone resolves schema or
semantic conflicts before the next wave.

Нет отдельной wave «построить Clean Architecture». S00–S10 добавляют только
тот Context/contract/property surface, который нужен их vertical outcome;
physical crate/service split остаётся evidence decision.

## 9. Per-slice agent protocol

For every slice Sol performs:

1. **Prepare:** verify accepted Product Alignment/Intent Amendment identity and
   its external Product Owner receipt;
   load accepted Plan/ADR/foundation/evidence; resolve open decisions; freeze
   Work Packet, author-independent acceptance oracle, Attempt budget, maximum
   blast radius, rollback/compensation, exact Worker/model/harness identity,
   declared Attempt authority, evidence-provenance policy,
   no-human-dependency proof, Domain
   Context/Manifest, language/invariants,
   Product/Task-Family quality floors, Quality Contract, Safety Envelope,
   observation/bias control and hypothesis. All arms receive one baseline and
   Quality Contract digest.
2. **Specify:** map each frozen Quality Contract criterion to discriminating
   evidence; independently author/verify a complete GateBundle, run RED from
   Sol-owned validation workspace and freeze provenance/input closure.
   Property/model gates bind generator/seed/max/runtime/event classes,
   nondeterminism/flake policy, oracle direction, replay/shrink and independent
   pre-GREEN defect evidence.
3. **Assign:** assemble immutable Context Capsule with mapped-surface coverage,
   explicit exclusions and finite cumulative ContextRequestPolicy; select
   exact Worker × harness from proven routes; choose a different provider
   Critic; grant exclusive logical write ownership. If the selected finite
   topology has child coordinators, freeze root/parent lineage, actual runtime
   hosts, allowed roles/routes/surfaces, remaining depth and one cumulative
   descendant budget. Every actor receives `orch-worker` and the current
   required Ponytail Capsule.
4. **Execute:** Rust creates run/attempt/workspace/cell identities before model
   spend; all requested/effective behavior/addenda are journaled; preauthorized
   public contracts may be supplied only within union budget, while other or
   exhausted requests consume planned Sol capacity and rebrief/replan. Each
   executing actor returns its own Understanding Receipt before execution;
   parent context relay uses Packet/Capsule/Request and evidence handles, never
   a second store or irreversible summary.
5. **Validate:** in the Sol-owned workspace run GateBundle plus deterministic,
   contract/property and fitness gates; capture raw evidence and replayable
   counterexamples. A rerun diagnoses but never erases a failing gate.
6. **Critique:** second provider reviews immutable artifact and published
   contracts under Critic Policy, without private writable implementation.
7. **Adjudicate:** Sol labels implementation and findings; accepts, bounds
   repair or replans.
8. **Integrate:** single writer advances only a green Epoch.
9. **Account:** complete Cost Ledger, provisional/closed Outcome, Context
   Request/rubric/Sol capacity, Friction/Architecture Fitness and Mechanism
   Value records, including unknown dimensions, adjudication capacity and
   predeclared stale behavior. Topology/depth records include coordination,
   relay, waiting, descendant integration and release-expiry cost against the
   simplest admissible shallower baseline.
10. **Close:** emit completion/next-safe-action; update candidate lessons and
    boundary candidates only, never live policy or Domain Context Map
    implicitly. Transient child context may end, but raw evidence and exact
    provenance handles remain durable and searchable under policy.

Repair cap is set per Work Packet from baseline variance and task boundary. A
repeated or non-improving failure that crosses the packet's frozen triage
condition requires cause analysis before another model turn. A cap ending is
evidence and may trigger replan; it never
licenses weaker acceptance.

## 10. H1 MVP release gate

MVP release requires H00, S00 and all S01–S09 complete and S10 to prove a real concurrency
default above the single-Worker baseline or honestly prove that one Worker is
currently dominant. In both cases the product promise must hold end to end.
E3 is required before H00/S00 and E10 before S00. Early Scalens subscription bridge hardening
is an accepted sequencing rule, not an optional H1 branch.

P00 must run before new H1 implementation investment, but it satisfies none of
these release requirements. Its local commit is proof of the current Scalens
closed-loop hypothesis, not a substitute for H00, S00–S10, PR/merge, preview,
learning promotion or measured scaling.

Bounded exact-Opus planning/challenge is currently available, but H00 durable
disconnect/reconnect transport remains unproven: complete S00 and MVP cannot be
claimed before H00, while the existing read-only E10/S00 Preview and P00 on the
current Scalens substrate are not blocked.

### 2026-08-16 — accepted Session Command Center Preview decisions

- Current Preview sources are Codex and DeepSeek Harness only.
- No OpenCode/Hermes/Pi/Claude adapter in this Preview; future models and
  harnesses remain replaceable adapters.
- Archive creates an immutable local raw-transcript snapshot with digest,
  visible size, export and cleanup; the provider transcript is never edited.
- The 2026-08-16 Preview deferred H00 while Claude was unavailable. Bounded
  exact-Opus calls now work, but durable transport remains unproven; H00 still
  blocks complete S00/MVP, not the read-only Preview or P00.
- Preview supports discover/read/search/lineage/state/open-source. Resume,
  fork, provider archive/delete and all provider mutations stay disabled unless
  independently proven later.
- An isolated DeepSeek Worker cell may join the opened source project only
  through a versioned trusted-parent receipt written before dispatch. Its cell
  name is displayed as the workstream; invalid or foreign receipts are excluded
  without fallback inference.
- A visible read-only `Refresh sources` action reuses the two adapters and
  registry upsert. Successful sources import independently; a failed source
  produces a warning and cannot erase prior, archived or snapshotted records.
- Only registry archive/unarchive is executable in Preview; archive never
  starts/stops/resumes a process.
- Overnight DeepSeek automation is paused; manual bounded Harness work may be
  accepted separately.

Release evidence includes:

- complete accepted Product Alignment/Intent Demonstration and meaningful
  external Product Owner recognition receipt; plain-language Decision Card,
  closed relevant Terminology Debt and proportional evidence rung are bound;
  jargon-only/generic assent/emoji/silence fixtures remain blocked;
- exact subscription/model/harness and requested/effective invocation;
- no credential exposure, hidden fallback/API payment or shared Worker Git;
- full tests + heterogeneous Critic + Sol adjudication for material work;
- Domain Context/module map, immutable Context Capsule with coverage/exclusions,
  finite cumulative ContextRequestPolicy and Architecture Fitness evidence;
- requirement-to-contract traceability and bounded replayable properties that
  bind evaluator/flake/event classes and distinguish independently frozen bad
  behavior rather than reward test volume;
- implementation Worker never authors its GateBundle; transitive inputs are
  immutable and final validation runs in a Sol-owned workspace;
- reconnect/restart and Sol handoff without lost or concurrent authority;
- local project/workstream/session view over at least 60 fixture sessions,
  `unassigned/closure_missing` import, cross-harness discovery/search, exact
  Codex/OpenCode native resume/fork, typed attention and no automatic
  whole-transcript context;
- Sol-reviewed Session Closure Receipts, accepted raw-history ownership policy
  and deletion gates that block live jobs, unknown content or incomplete
  descendant/worktree/effect/recorded-knowledge cascades;
- push/PR/checked merge and exact disposable preview compensation in test
  targets;
- portable Ponytail, conditional Graphify and per-class RTK decisions;
- local namespace isolation, Capsule/context-telemetry redaction, export and
  dependency-aware delete receipt;
- first finite GEPA promote/reject result;
- complete Quality/Cost/Outcome records and an Economics Review capable of
  narrowing/removing an optional mechanism plus at least one complete paired
  Architecture Return ending keep/narrow/merge/remove, not only experiment;
- bounded `control_plane` and first real `target_project` Agent-Native Project
  Baselines plus Audit Scope/validity receipts and one terminal Leverage
  Candidate whose upstream strategy, lifecycle verdict, counterfactual and
  complete cost are explicit; no scalar readiness score or dogfood-only
  generalization;
- one Product Baseline/Quality Contract digest across every comparison arm,
  with baseline/contract relaxation producing `UNKNOWN`/new cohort; promotion
  uses closed/deterministic or independently
  controlled outcome evidence rather than provisional unblinded judgment;
- typed Sol rubric/Context Request/adjudication capacity/backpressure with an
  individual verdict for every material artifact/finding;
- bounded Verification Debt: every completed Change Artifact is validated,
  adjudicated, rejected or explicitly blocked before release;
- plain-language product summary and undo path.
- one narrow CPU-only Battleship external pilot under the unchanged Quality
  Contract; Entropy and Netstead remain gated by their source/effect conditions.

Any zero-tolerance failure blocks release regardless of average quality or
cost. Full numerical targets are frozen only after baseline distribution, but
no experiment may begin without a finite decision boundary.

## 11. Transition from MVP to full product

These are conditional vertical slices, not an automatic feature backlog. Sol
re-freezes each Work Packet from H1 evidence before implementation.

### T11 — Reliable local product

**Start when:** H1 closed loop works across repeated real tasks and schemas no
longer change on every run.

**Build:** installer/upgrade/rollback, embedded-store migrations, crash/support
diagnostics, multiple isolated local project namespaces, user-facing
export/delete, richer session/activity/economics/search UI, parser/adapter drift
revalidation, manual/review-first opt-out and release revalidation.

**Product unlock:** a non-engineer can use the local product repeatedly and
recover it without repository or database intervention.

**Value gate:** support/recovery and upgrade cost per accepted task falls;
multi-project mode still has no shared learning.

### T12 — Additional Workers, harnesses and effect adapters

**Start when:** exact new release or user outcome has measurable headroom not
served by active routes/adapters.

**Build:** one adapter at a time behind existing Host/Cell/Effect conformance;
production deployment receives a separate target class, credential boundary,
health gate and prior-version compensation proof.

**Product unlock:** wider language/platform/task coverage without permanent
Luna/Flash roles or one universal harness.

**Value gate:** new route/adapter beats or complements baseline on a scoped
cohort after full maintenance/effect cost; feature count is irrelevant.

### T13 — Adaptive planning, routing and context policy

**Start when:** comparable H1/H2 outcomes show plan-error recurrence, planner
diversity headroom, route oracle headroom or context-handoff value.

**Build:** scoped second-planner triggers, GEPA surfaces after planning,
Context Assembly Policy, evidence-governed Boundary Evolution Candidates,
slice-level offline/shadow ranker, adaptive Sol rotation and maintenance
triggers. Programs longer than one proven feedback window become versioned
conditional policies with branch/continue/stop observations and Sol
checkpoints, not larger open-loop queues. Every candidate stays Sol-promoted and release-expiring; GEPA never
mutates Domain Context Map/contracts/tests.

**Product unlock:** strong models are called where they alter outcomes, cheap
routes become better targeted, and Sol stays fresh without a fixed token rule.

**Value gate:** paired/held-out outcome improves beyond planner/optimizer/
handoff cost; no complete-plan causal claim without executable counterfactuals.

### T14 — Team and multi-user deployment

**Start when:** user segment and operating model justify shared evidence, and a
threat model plus administrator decisions exist.

**Build:** authenticated deployment adapter, tenant/project/policy
authorization, encrypted storage/key provider, audit roles, export/deletion/
retention controls, multi-host scheduling and explicit opt-in cross-project
cohorts.

**Product unlock:** a team can share approved learning and delivery capacity
without exposing another tenant/project or transferring Sol authority.

**Value gate:** collaboration and reuse exceed hosting, security, support and
governance cost; local mode remains supported, not migrated away by force.

### T15 — Value-Gated Rust Convergence

**Start when:** one pinned upstream mechanism creates measured lifecycle,
security, latency, control or maintenance loss that wrapping cannot solve.

**Build:** Convergence Candidate with exact licensed sources, parity corpus,
product improvement tests, upstream-diff monitor, abort and rollback. Leading
authority-adjacent candidates are tool broker, workspace/COW, journal and
evidence index. GEPA port, router algorithms and framework combinations are
later candidates; RTK is already Rust and stays upstream while wrapping wins.

**Product unlock:** own only the seams where Rust improves the product, while
continuing to absorb upstream ideas.

**Value gate:** parity plus lifecycle advantage after implementation and future
upstream maintenance; code volume and Worker dogfooding are not value.

### T16 — Optional Scalens subscription bridge Rust convergence

Durable job hardening is already H00 before S00. This later slice exists only
for a Rust rewrite or shared Rust session/journal substrate.

**Start when:** H00 telemetry shows TypeScript lifecycle, security, latency or
maintenance cost that a thin adapter cannot solve, and a Convergence Candidate
has exact parity fixtures.

**Build:** port only the proven bridge/session seams while preserving exact
Claude.ai Max, exact Opus, billing, quota, sandbox, worktree, reconnect and
Sol-authority gates. Maintain an upstream-diff plan, abort path and rollback to
the hardened bridge.

**Product unlock:** one deterministic substrate may reduce duplicated durable
session plumbing without coupling Worker Orchestration deployment to Opus.

**Value gate:** rewrite proceeds only when parity plus complete lifecycle
advantage beats continued TypeScript ownership; dogfooding or Rust code volume
is not value.

## 12. What agents may decide and what must return to Sol/user

| Situation | Agent may decide | Must stop and escalate |
| --- | --- | --- |
| Mechanical implementation within Work Packet | Local code structure, naming, deterministic refactor preserving contracts | New product behavior, authority, data retention, external consequence or relaxed acceptance |
| Dependency choice inside accepted seam | Compare licensed candidates under frozen compatibility/economic gate | New language/runtime, hidden billing, unbounded service or irreversible migration |
| Test failure | Diagnose and attempt bounded repair | Gate appears wrong, same failure repeats, repair changes product meaning |
| Safety friction | Record exact denial and smallest candidate capability | Add credentials/network/mount/remote, disable sandbox or broaden policy globally |
| Integration conflict | Mechanical merge/repair with unchanged semantics | Competing user outcomes or incompatible accepted decisions |
| Economic result | Compute canonical deltas and dominance | Choose hidden weights, remove mandatory floor or promote its own mechanism |

## 13. Open-source traceability

| Source/mechanism | Planned use | Slice/gate | Explicit non-use |
| --- | --- | --- | --- |
| **ACP v2 Rust SDK/schema** | Preferred common session lifecycle protocol after capability conformance | E10, S00, T12 | No canonical project memory, inferred hard delete or adapter authority |
| **CatheadOwl/session-manager / Goose** | Spike licensed Rust parsers/fork fixtures/trash validation and SQLite migration/search/cost seams | E10, S00, T15 | No React frontend import, provider-file source of product truth or Goose domain model |
| **Codex app-server / OpenCode native sessions** | First real native list/read/resume/fork/close/archive adapters | E10, S00 | No direct recursive/cascade delete passthrough |
| **Agent Deck / Nimbalyst** | Attention/fleet/workstream/archive/search application behavior fixtures | S00, T11 | No Go conductor authority, tmux credential policy or Electron/cloud runtime as core |
| **Memory Forge / termem** | Browse/index reference and negative transcript-mutation fixture | E10, S00 | No in-place canonical transcript edit; no reuse of unlicensed termem code |
| **GEPA** | Pinned Python offline planning-policy laboratory, then gated briefing/critic/harness surfaces | S09, later T13/T15 | No live authority, self-promotion or mandatory MVP Rust rewrite |
| **ACE / DSPy** | ACE memory semantics and optional later offline comparator; DSPy evaluated as a broader framework reference | S08/S09, later T13 | No second live optimizer/runtime or online self-curation authority |
| **RTK** | Pinned Rust Evidence Compression Adapter, promoted per filter class with raw recovery | E4, S07 | No global implicit hooks, lossy source of truth or sandbox claim |
| **Ponytail** | Default economy/anti-overengineering Skill Capsule and portability fixture | S07 | Cannot remove safety, tests, data protection or accepted scope |
| **Graphify** | Conditional planning/support graph with provenance and bounded digest | S07 | No always-on graph engine or ordinary-Worker fan-out |
| **AOrchestra / LLMRouter / OpenFugu / MTRouter / TinyRouter** | Decomposition, route representation, benchmark and oracle-headroom fixtures | E7b, S10, T13 | No API-oriented live planning authority |
| **ParetoBandit** | Optional offline/shadow slice-route ranker after all-arm corpus | E7b, T13 | No live subscription exploration or intent/acceptance authority |
| **Hermes / Pi / native OpenCode / native Codex** | Competing exact execution harnesses and capability fixtures | E0, E1, E6 | No universal harness winner or silent fallback |
| **nono / Apple container / Lima / Tart** | Tiered Shell/Cell backends selected by proven properties | E1, S02, T12 | No label-as-proof or bearer credential in Cell |
| **Agent Skills / SkillSpec family** | Portable authoring/validation inputs behind immutable Skill Capsule | S07 | No mutable global skill install in Worker run |
| **Phase-based research/plan/check workflows / Spec Kit / OpenSpec / Aider architect-editor** | Planning/checking/slicing behavior references | S01, S08, T13 | No universal ceremony or second policy authority |
| **proptest / QuickCheck / Bolero / cargo-mutants ecosystem** | Candidate Rust generators, shrinking, fuzz/model and selective mutation fixtures; exact combination chosen by compatibility and defect-yield evidence | E2, S00–S10 | No required framework stack, generated-case quota or mutation score as outcome |

## 14. Definition of a grabbable next task

Sol may hand a slice to an implementation Worker only when all are true:

- its dependencies and evidence gates have terminal accepted receipts;
- the user has ended planning-only mode for that scope;
- accepted Product Alignment/Intent Amendment digest and external receipt are
  current, their Plan link is exact and no relevant Understanding Debt remains
  open; Decision Card and recognized scenario/consequence are bound, no
  relevant Terminology Debt remains open, and selected evidence is sufficient
  for the consequence without a fixed confirmation ritual;
- no affected Open Product Decision exists;
- exact inputs, output artifact schemas, module ownership and forbidden
  surfaces are named;
- Domain Context/Manifest, public contracts/invariants, allowed dependencies,
  module coverage/exclusions, Context Capsule and finite cumulative request
  policy are frozen without losing mandatory constraints;
- a scoped Agent-Native Project Baseline and current-source validity receipt are
  referenced; projection uses already required Planning evidence, an ordinary
  slice is not blocked by unrelated Leverage Candidates or a separate broad
  scan, while a leverage slice names observed evidence, upstream mechanism
  strategy, counterfactual and rollback/removal;
- Product Quality Baseline, Quality Contract, complete GateBundle/input closure,
  gate provenance and correct Sol-run RED/characterization baseline are frozen;
- author-independent acceptance oracle, finite Attempt budget, maximum blast
  radius, rollback/compensation, exact Worker/model/harness identity, declared
  Attempt authority, evidence-provenance policy and no-known-human-dependency
  proof are frozen;
- every frozen acceptance criterion has a discriminating evidence class;
  property gates bind generator/seed/runtime/event/flake policy, independently
  frozen negative behavior and replay—not only a case count;
- comparison arms share that digest; observation/bias-control and stale
  behavior are declared before spend;
- exact Worker/harness/Cell/skills are proven and budgeted;
- economic hypothesis and terminal value decision are falsifiable;
- another provider Critic and typed Sol rubric/ContextRequest/adjudication
  capacity/backpressure are available;
- implementation Worker has no write path to GateBundle/ADR/foundation/Context
  Map/active policy, and final validation is Sol-owned;
- failure leaves a known last-good state and next safe action.

If one condition is false, the correct output is a typed blocker or a narrower
slice—not an agent improvisation.

## 15. Linked decisions

- [ADR-0024: complete resource-aware delivery routes](../adr/0024-select-complete-resource-aware-execution-plans.md)
- [ADR-0025: verified Sol Epochs](../adr/0025-rotate-sol-context-through-verified-epochs.md)
- [ADR-0026: split-plane Execution Cells](../adr/0026-use-tiered-split-plane-execution-cells.md)
- [ADR-0027: local-first namespaced Evidence Archive](../adr/0027-keep-evidence-local-first-with-namespaced-growth.md)
- [ADR-0028: quality floors and marginal-value economics](../adr/0028-govern-economics-with-quality-floors-and-marginal-value.md)
- [ADR-0029: bounded agent context](../adr/0029-design-for-bounded-agent-context.md)
- [ADR-0030: executable requirement contracts](../adr/0030-translate-requirements-into-executable-contracts.md)
- [ADR-0031: evidence-governed boundary evolution](../adr/0031-evolve-boundaries-from-context-friction.md)
- [ADR-0032: dual-scope agent-native leverage](../adr/0032-apply-agent-native-leverage-to-target-projects.md)
- [ADR-0033: deliberate Product Alignment](../adr/0033-require-deliberate-product-alignment.md)
- [ADR-0034: contract-first walking skeleton](../adr/0034-build-through-a-contract-first-walking-skeleton.md)
- [ADR-0035: version material goal changes](../adr/0035-version-material-goal-changes.md)
- [ADR-0036: session-aware local application](../adr/0036-make-the-mvp-a-session-aware-local-application.md)
- [ADR-0037: staged Rust-project pilots](../adr/0037-prove-portability-through-staged-rust-project-pilots.md)
- [ADR-0038: early Delegate Opus hardening](../adr/0038-harden-delegate-opus-before-worker-runtime.md)
- [ADR-0040: economic delegation depth and context relay](../adr/0040-govern-delegation-depth-by-economic-value.md)
- [Agent-native engineering foundation](agent-native-engineering-foundation.md)
- [Accepted Product Alignment](../product/worker-orchestration-product-alignment.md)
- [Intent Amendment 0001: plain-language decisions](../product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md)
- [Intent Amendment 0002: session-aware local product](../product/worker-orchestration-intent-amendment-0002-session-aware-local-product.md)
- [Intent Amendment 0003: Proof Slice and economically adaptive delegation](../product/worker-orchestration-intent-amendment-0003-proof-slice-and-economic-delegation.md)
- [Product Alignment and autonomous execution source synthesis](../research/product-alignment-and-autonomous-execution-synthesis-2026-08-08.md)
- [Product Alignment Opus challenge and Sol adjudication](../research/product-alignment-opus-challenge-2026-08-08.md)
- [Agent-native leverage audit](../research/agent-native-leverage-audit-2026-08-08.md)
- [Opus challenge and Sol adjudication of the agent-native foundation](../research/agent-native-foundation-opus-challenge-2026-08-08.md)
- [Product specification](../product/worker-orchestration-product-spec.md)
- [Session management and pilot selection](../research/session-management-and-pilot-selection-2026-08-09.md)
