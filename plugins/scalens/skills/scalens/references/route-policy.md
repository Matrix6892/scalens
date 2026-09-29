# Route policy and qualification

Read this reference when selecting, qualifying, changing or recovering a Scalens
Worker route. The exact source of truth remains
`../../../assets/capability-profiles.json`, and the executable policy lives in
`apps/session-command-center-preview/src/routing.rs`.

## Selection by work class

`routing::select` maps one work class to one model family and effort, reports
that family's latest exact ID from the build-time embedded registry and records
a machine-readable reason. `route select` reads/validates the on-disk manifest (optional `--manifest`
previews a proposal); cycles use the embedded registry/policy after rebuild.
Explicit Sol/low checked and Sol/high reviewer candidates, author-laboratory
checks and the rapid update workflow are in [model adaptation](model-adaptation.md).
Selection never grants dispatch admission. `profiles validate --manifest FILE` validates their structure;
preparation and the selected adapter perform exact-route admission:

| Work class | Executor | Model family | Effort |
|---|---|---|---|
| `orchestration` | Root | `astra` | `high` |
| `substantive` | Opus Worker | `opus` | `high` |
| `financial`, `recovery`, `complex_code` | Opus Worker | `opus` | `xhigh` |
| `mechanical` | deterministic Rust | none | none |
| `simple_checked` | qualified Luna route `codex-luna-max` | `luna` | `max` |
| `independent_review` | read-only reviewer: Luna (`codex-luna-review-max`) by default; Flash or MiMo on explicit request | `luna`; `deepseek-flash`, `glm-flash` or `mimo` via opencode-go | `max` for default Luna and Flash; `high` for requested MiMo or Luna |

Reviewer entries are currently `declared_unproven`. The selector can return
these candidates, but prepared route loading refuses them until qualified.
Direct reviewer calls are supervised trials; the low-level Luna runner does
not itself enforce the route’s `proven` status.

The `orchestration` row is the manifest's `rootModel`, the family `astra`. The
host may run Root as the latest Astra or, in Claude Code, the latest Opus (user
decision 2026-09-22); legacy field names stay unchanged.

## Model families: latest by default

The manifest's `modelFamilies` is the source of each family's current `latest`
ID. Route targets separately retain exact qualification IDs as evidence.
`src/models.rs` embeds the shipped registry; rebuild the release binary after
changing `modelFamilies`, including after `models sync --apply`. Each family declares:

- `provider`, which every model target of the family must share;
- `latest`, the newest exact ID Root has recorded;
- `idPattern`, an anchored pattern that decides family membership;
- `resolver`: `claude_alias` (with `alias`), `codex_catalog`,
  `opencode_catalog` or `registry`;
- `retired` (exact ID to snake_case reason) and optional `retiredPrefixes`.

Every model target names its `family`. Its `model` is the exact ID the route
was qualified on: it must match the family pattern and not be retired, and it
stays evidence, never the dispatched model. The validator refuses a registry
that is not well formed or omits a family the code names, and a target whose
family is unknown, belongs to another provider, or whose model does not match
the pattern or is retired.

Each runner resolves the family at dispatch and fails closed before spawn:

- **Claude bridge.** An omitted model means `opus`. A family request launches
  `--model <alias>` and accepts any non-retired exact ID of that family; the
  observed ID is recorded. One that differs from the registry latest adds
  `model_drift: {family, registry_latest, observed}` to the result and a line
  to `model-drift.jsonl` in the bridge state, and never fails the call. An
  exact-ID request stays strict. A revision keeps its original exact ID, and a
  prepared (R2) delegation runs only on the exact ID resolved at prepare time.
  A retired ID, or one outside every Claude family, is refused before launch
  with `model_not_allowed`.
- **Codex (Sol, Luna, Astra).** After the Codex harness is observed, the runner
  refreshes the observed executable's native catalog, `codex debug models`
  (zero model tokens; may refresh first-party metadata), and takes the listed slug
  of the family with the highest priority (the smallest `priority`) whose
  `upgrade` is null and that is not retired. None, or a tie, refuses with
  `model_unresolved`. The digest is checked again before the spawn.
- **OpenCode (Flash, MiMo, Muse).** The runner reads `opencode models` and launches
  the registry latest only while the listing offers it; otherwise it refuses
  with `model_unresolved`, naming the listed family candidates. An exact
  `provider/model` pin is launched as given unless the registry retired it.
  A successful but empty catalog read is retried once within the original
  timeout; a second empty listing is refused. Nonzero exits, timeouts and
  Worker invocations are not retried.
  The catalog is read without `--standalone`: on OpenCode 2.0.15,
  `opencode models --standalone` printed nothing, while the plain listing
  printed 618 models (checked by Root, 2026-09-23). `run --standalone` and the
  `provider/model#variant` form both passed a live check.

A model outside the requested family, a retired ID or an unresolvable latest
fails closed.

`scalens models status [--json]` is read-only, makes no provider call and
spends no tokens: for every family it shows the registry latest, the latest
the observed host CLI's own catalog names (it asks only a CLI that offers
every required capability of its harness family, and reads Codex's bundled
catalog with `codex debug models --bundled` for offline diagnosis), the
newest ID the Claude bridge observed from a family alias, and any drift. This
is not an invocation history for all adapters. Exact,
revision and prepared turns never count as alias observations. `scalens
doctor` prints one `models` line from the registry and the bridge job records
only; it turns amber on drift. `scalens models sync --manifest FILE` prints
the JSON Patch that would move each `latest`; `--apply` writes it and is
Root-only: it refuses a manifest that is not a regular file inside a Git
checkout, or that lies inside the bridge state or a Worker cell, and it
changes nothing but `latest` values.

The approved product primary is the substantive Opus Worker at `high`, so the
manifest binds `defaultRoute` and `workerRoutePolicy.primaryRoute` to it. The
cheap identity keeps its own explicitly named branch, `cheapPrimaryRoute` (Luna
at `max`); the retired beta no longer fills a `cheapSecondaryRoute`.
Consequential work stays on `opusConsequentialRoute` at `xhigh`. A cheap slot
may be raised to the substantive primary or disabled with null, both of which
suggest Opus/high for checked work. It may otherwise name only an exact
`CHEAP_ROUTE_IDENTITIES` route at its checked effort. Naming Sol/low previews
the candidate and does not make its disabled production route qualified.

An on-disk preview resolves every suggested model, including Root and Opus,
and rejects retired offers using that manifest's registry. A native Codex
reviewer retains the same registry snapshot for its author identity; an
older embedded registry cannot supply a missing author or laboratory.
An invalid explicit offer is recorded and falls back to the configured
default, including an Opus default when the cheap branch is disabled.
This policy evaluation never retries a provider call.

Rules the policy enforces rather than documents:

1. Default work-class routes use `max` only for the cheap Luna identity.
   Explicit user requests for Opus `max` remain supported by the bridge.
2. A consequential class keeps `xhigh` even when a cheaper route is available.
   The cheap offer is recorded as rejected with
   `financial_quality_is_never_lowered_for_price`.
3. `simple_checked` defaults to qualified Luna; an explicit Sol/low offer is a
   response-only candidate. `CHEAP_ROUTE_IDENTITIES`
   holds Luna/max and the explicit response-only Sol/low candidate; other offers
   are recorded as rejected: a DSH
   admission or pricing offer as `exact_beta_flash_is_retired`, anything else
   as `cheap_route_identity_is_not_exact`.
4. Peer review is added only for a stated, untested threat.
5. There is no third-party routing dependency and no catch-all route.
6. `independent_review` resolves only to a read-only reviewer, never to a
   writer and never to Opus. The default is `codex-luna-review-max`
   (the `luna` family at `max`, the cheap tier's default, on the observed Codex
   CLI). A caller may preview the response-only `codex-sol-review-high`
   candidate or ask for `codex-luna-6-review-high`,
   `opencode-go-deepseek-flash-review-max`,
   `opencode-go-glm-flash-review-max` (variant `max`) or
   `opencode-go-mimo-review-high` (variant `high`) on the observed OpenCode
   CLI with `--agent plan` by adding
   `"reviewer": {"route_id", "model", "reasoning"}` to the `route select`
   request, where `model` is the family name or one of its non-retired exact
   IDs. Only an offer whose route, family and effort match
   `REVIEWER_ROUTE_IDENTITIES` is used; anything else is recorded as
   `reviewer_identity_is_not_exact` and the default reviewer is suggested.
   The optional `reviewDefaultRoute` chooses an exact reviewer identity;
   `author_family` makes independence checkable in CLI preview. A missing
   author is visible as unknown and never authorizes dispatch.

The read-only limit is enforced, not documented. Every reviewer route uses the
`read-only-worker` profile, and the manifest validator refuses a reviewer route
that binds another identity or a profile with a write surface. `brief compile`
and `learning prepare` refuse a packet with nonempty
`execution_binding.writable_paths` on any read-only route with the typed
`BriefError::ReadOnlyRoute`, before the qualification check and before any
model call. A review finding is a hypothesis; a fix goes out as a separate
packet on a writer route.

The selectable reviewer routes are `declared_unproven` with `selectionEnabled: true`. The
validator allows that combination only for these exact read-only routes, and
only while each cites `observationEvidence`: the three 2026-09-22 R0 rows of
`docs/worker-trust-ledger.md`, observed at `high` outside the Scalens runner,
plus the MiMo 2026-09-25 P2 review row: OpenCode Go `#high` found 3/6 known
defects in 28 minutes, without false findings, despite one dropped stream.
That is an observation, not a qualification. `learning prepare` still refuses
the routes as not proven, fallback never selects them, and they are never
promoted to production write.

`openrouter-mimo-review-high` is declared with `selectionEnabled: false` and
`fallbackAxes: provider=openrouter,harness=opencode-cli`. All four live
OpenRouter trials on 2026-09-25 stalled without a completed report, so route
selection and fallback cannot choose it. It is not an automatic substitute
when OpenCode Go is refused. Both MiMo families represent vendor Xiaomi for
the author/reviewer separation rule.

MiMo has no built-in OpenCode effort variants. Before launching MiMo, the
runner reads `opencode debug config` with a 20-second timeout in the same
directory and environment as the run. It layers document entries in load
order, checks that the route variant exists, and refuses with
`opencode_variant_undefined` if absent. A failed or unavailable config command
refuses with `opencode_config_unreadable`. Every OpenRouter target additionally
requires model-level `settings.provider.data_collection == "deny"`, even for
requests without a variant; a deny only inside a variant is insufficient and
refuses with `openrouter_data_collection_not_denied`. The config output may
contain credentials and is never recorded or printed. Existing Flash routes
with built-in `#max` variants do not run this check. Scalens does not write
the user's OpenCode config.

## Retired identities

Ox Alpha, the whole `deepseek-v4-` generation and the exact beta Flash are
retired as registry data (`modelFamilies.*.retired` and `retiredPrefixes`).
`routing::retired_model_identity` is the single decision point, and it is
applied by the manifest validator, the fallback policy, the DeepSeek adapter
and every family resolver. Historical receipts, ledger records and session identifiers stay
readable: `Route::parse_historical` still resolves a retired route id such as
`dsh-flash-beta-native` or `dsh-pro-code`, and the manifest keeps
`retiredRouteEvidence`. Neither path allows a new dispatch, and V4 is never a
successor of the exact beta.

The exact beta `deepseek-v4.1-flash-expires-on-0910` expired on 2026-09-10
(`exact_beta_flash_expired_2026_09_10`, exact match). Its route
`dsh-flash-beta-native` moved to `retiredRouteEvidence` on 2026-09-23 without
ever qualifying for production. The reviewer family `deepseek-flash` is
different and current; the exact match never catches its members, and it stays
read-only.
With every DSH route retired, `scalens worker deepseek` has no default route
and no `--code` mode: without `--route` it refuses with `no DSH route is
selectable` before any process starts.

`claude-opus-5` is retired (`opus_5_is_replaced_by_opus_5_5`, exact match, so
no later Opus is ever caught). Receipts, experience rows and prepared packets
that name it stay readable, but the bridge refuses the model
(`model_not_allowed`), the manifest validator refuses a route targeting it and
`learning prepare` refuses to bind it. A packet prepared for it must be prepared
again on the latest Opus.

## Cheap route admission (historical)

This section is historical. The exact beta Flash expired on 2026-09-10, never
qualified for production and is retired, so no cheap window or qualification is
awaited any more. `worker::deepseek::admit_exact_beta` now selects Luna for
every request; a request for the beta records `exact_beta_flash_is_retired`
whatever its price, window or Harness evidence says. The price basis, window
and expiries are still recorded, so old decisions stay comparable.

The retired policy was to run the qualified exact beta Flash when the hour was
confirmed cheap, and Luna when the hour was expensive or unknown. The beta was
to be preferred only in a confirmed cheaper window, with the recorded reason
`exact_endpoint_and_model_evidence_in_a_confirmed_cheaper_window`. It failed
closed to Luna for every one of:

- a requested identity that is not `deepseek-v4.1-flash-expires-on-0910` at
  `max`, or a retired identity such as any `deepseek-v4-` model;
- an elapsed admission window, governed by the earlier of the administrative
  deadline `2026-09-09T21:00:00Z` and the Gateway deprecation instant
  `2026-09-10T00:00:00Z`;
- an unavailable endpoint, an unknown tariff or evidence older than a day;
- evidence whose endpoint or model differs from the request;
- a price whose provenance does not authorize preference;
- an unknown discount schedule, a peak hour, or an instant inside the
  five-minute guard band before a peak window starts.

Only `vendor_gateway_evidence`, `vendor_direct_evidence`, `observed_charge` and
`user_authorized_assumption` authorized preferring the paid route.
`user_attestation`, `conservative_upper_estimate` and `unknown` did not.
Provenance is never merged: each record keeps its own label.

The Product Owner expressly authorized, as a provisional working basis, that
exact 4.1 beta prices equal V4 Flash prices. `scalens route select --request
FILE` still records exactly that basis from the optional
`pricing_assumption: "v4-parity"`, against the direct endpoint with provenance
`user_authorized_assumption` and the note
`user_authorized_v4_parity_is_provisional_not_vendor_proof_or_observed_charge`,
but the offer lands in `rejected` as `exact_beta_flash_is_retired` and the
selection stays on Luna. The assumption was never vendor proof or an observed
charge, and it expired with the administrative deadline
`2026-09-09T21:00:00Z`.

The historical figures under that authorization, in micro-USD per million
tokens: input 220000, output 660000, cache read 7000, with a peak multiplier of
2 over the half-open weekday UTC intervals 01:00-04:00 and 06:00-10:00. The separate Vercel
AI Gateway document of 2026-09-09, SHA-256
`b198cd3263ec6a89bbac4cc6ec6dd80f45248e1abae3d2e9eab3a31682760e78`, carries the
same numbers for the Gateway endpoint; gateway evidence never authorizes a
direct `api.deepseek.com` tariff by itself, and the policy refuses to substitute
one.

A price decision was always separate from a dispatch decision.
`worker::deepseek::harness_admission` refused the beta on a dirty working tree,
on the RC7 artifact, or on any Harness that had not qualified that exact route.
The source at `1331fa87a1fefd273f5c0390961d13e0e49538d7` was dirty, so the
beta never had a pinned flat overlay digest and never left
`selectionEnabled: false` before it expired.

The beta is now retired rather than pending: `dsh-flash-beta-native` sits in
`retiredRouteEvidence` with that dirty-Harness evidence, and no clean
qualification will be run for it. The 2026-09-09 exact-beta read-only
observation inside an isolated cell stays an observation; a dirty-Harness
observation is never relabelled as production qualification.

The dispatch boundary refuses the beta before any admission is weighed.
`worker::deepseek::route_admission`, the clock-free gate that command
construction uses, refuses every retired DSH route, the beta included, so
`worker::deepseek::dispatch_admission` never reaches the historical beta gates
on `DispatchRequest.beta_admission`. `dispatch_admission_at` stays its
deterministic seam.

## Qualification receipt

A proven route needs durable evidence for:

- exact provider, model, reasoning/variant and harness release;
- the requested and effective identity matching;
- sequential Ponytail then Scalens Worker (`orch-worker`) invocation, where the profile requires
  both skills;
- a small checkable text or machine result;
- the declared sandbox and write boundary;
- observed billing class without hidden provider fallback.

A provider, model family or reasoning change is a new route that needs its own
qualification. A newer exact model of the route's own family is not: the runner
resolves it at dispatch and records it, and the target `model` keeps the ID the
route was qualified on. A harness release change of the same harness family
needs no new entry and no migration: the release is observed at every dispatch
(see "Observed harnesses"), and a release never seen before runs as a first
observation that Root reviews with the Worker's result. A family change is a
new route. The Opus route IDs were kept when their targets moved
to `claude-opus-5-5` on 2026-09-22; their evidence now cites accepted Opus 5.5
jobs on Claude Code 2.1.280, and the 2026-09-09 observation on `claude-opus-5`
is superseded history. The normal repository gate validates saved
identities and contracts. It does not repeat paid or live provider calls, and a
unit test never stands in for a live qualification or a billing proof.

## Observed pilot evidence

Root has completed **two paired pilots and one consequential financial task** —
not three paired pilots. They measure whole workflows, not pure model speed:

- the paired pilots, duration and ranges: exact Opus/high and Luna/max each
  passed frozen independent oracles on their first implementation. Opus used
  separate understanding and execution turns; Luna used one mechanically checked
  turn.
- the single financial quote task, exact Opus/xhigh, which is not a paired
  pilot: understanding passed on the first attempt without normalization, and
  the first implementation passed the frozen external quote oracle plus Root's
  independent full-width integer proof covering the u128 product, fee bounds,
  rounding, error precedence and cross-asset conservation. No correction turn
  and no trading effect. All four preparation controls and both assigned skills
  were bound.

These show bounded feasibility on those exact tasks. They are not a universal
model ranking, and a Worker-local mutation claim inside a pilot is not
independently accepted mutation evidence. Anything not listed here is pending;
do not describe a pending qualification or an unfinished pilot as complete.

Pilot evidence is separate from the eval definitions in `evals.xml`. Those are
frozen behavioral definitions that `xmllint` checks for well-formedness only.
Passing XML validation says nothing about any model, and Root records real model
checks apart from them.

## Observed harnesses

A route binds a harness family (`harnessFamily`: `claude-code`, `codex-cli` or
`opencode-cli`), never a release. The manifest's `harnessFamilies` define, per
family, the entry point, how the release is read (`--version` and one
pattern), the help probes, and the required and optional capabilities. The
validator refuses a route bound to an unknown family, a route or agent mode
that still names a release through `harnessId`, and a family that declares an
authority-widening option. The release entries under `harnesses` stay
readable as evidence of the runs observed on them; nothing selects by them.

At every dispatch the runner observes the installed CLI before any Worker
process starts. It resolves the native executable (Mach-O or ELF; a launcher
script is never accepted, because it can stay byte-identical across
releases), hashes it, reads its release and checks every required capability
in the real `--help` output. The probes are `--version`, help listings and
`codex features list`: no token, no network. Their result is cached per digest
under the bridge state (`harness/<family>/<sha256>.json`, directories `0700`,
files `0600`), so successful observations of the same bytes can be reused.
An evaluation with a failed optional probe is neither reused nor persisted;
the next observation probes again instead of preserving a transient failure. A missing required
capability, an unresolvable or script executable, an unreadable release or a
failed probe refuses before the spawn with a typed code that names the cause:
`harness_capability_missing` (with the option and the help command that lacks
it), `harness_executable_unresolved`, `harness_version_unreadable` or
`harness_probe_failed`. Every exact check compares with the release observed
at this dispatch: the Codex rollout `cli_version`, the digest checked again
right before the spawn, and the OpenCode digest before launch.

Every receipt, job record and experience row records
`harness_observed: {family, release, sha256, first_observation}`. A release
never observed before is allowed and marked `first_observation: true`; the
next dispatch of the same bytes records `false`. A first observation is a
review item, not a qualification and not a migration: after a CLI update Root
checks `scalens harness status` (executable, release, digest, missing required
and available optional capabilities) and reviews that dispatch's result as
usual. Once a dispatch has recorded the release it turns green, and the status
row keeps `first_observed_at`, so a review after the fact still sees when those
bytes first ran. No code, manifest or test edit follows a CLI update.

A prepared delegation seals the release and digest observed at
`scalens learning prepare` (`--harness-bin`, `--harness-state`). When the CLI
changes before the dispatch, the bridge refuses with
`harness_changed_since_prepare` after the spend-free preflight and before any
task or context text is sent; Root prepares the delegation again on the
installed release. The Claude Code versions directory is still tried first,
so a sealed release that is still installed runs its own sealed bytes, including
path-safe prereleases accepted by the harness version grammar. When the job
records that no model was invoked, `cycle status` points Root to a fresh
`cycle start` from the same packet and a new understanding/acceptance step.
Do this within the existing task authorization; a changed version alone does
not require user clarification. Keep the old seal and cycle for audit.

The argv is the required options plus the optional ones the observed binary
offers. Each adopted option only narrows or stabilizes a call, and when it is
absent the fallback argv runs; `references/claude-code-playbook.md` lists the
options in use with their `--help` evidence. An option that widens authority
(a fallback model, a permission, approval or sandbox bypass, network or web
access, a remote or cloud session, another provider) is never adopted because
a CLI offers it. The status report lists such offered options as refused.

`scalens doctor` prints one `harnesses` line per family: green when every
required capability is present, amber for a first observation (ready; review
it), red for a missing required capability or an unresolvable executable (not
ready). The doctor and `scalens harness status` run only `--version` and the
help listings, record nothing and make no provider call.

## Luna Codex harness

Login requires the exact positive `Logged in using ChatGPT` status. The known
`WARNING: failed to clean up stale arg0 temp dirs:` diagnostic is ignored
regardless of its OS-error suffix; other unexpected output still refuses.

Credits: the ChatGPT account's invite credits may be spent (user decision
2026-09-23). The runner admits a rollout whose `credits` object has
`unlimited: false`, a boolean `has_credits` and a finite non-negative
`balance` at start and end, and records both balances (`balance_at_start`)
in the receipt; an unknown or unlimited credit state still fails closed.

Every Luna route, `codex-luna-max` (read-only), `codex-luna-isolated-write`
(named managed permission profile), `codex-luna-6-max`,
`codex-luna-6-review-high` and `codex-luna-review-max`, binds the `codex-cli` family. The runner resolves
the native vendor executable
`@openai/codex/node_modules/@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex`
behind the launcher `~/.local/bin/codex` without running it: it follows the
launcher's symbolic links to `bin/codex.js` and takes the platform package
nested in that package's own `node_modules`, or treats a launcher that is
itself a native executable as the executable. A hoisted or missing platform
package is unresolved rather than guessed. Version and probes run through the
launcher, as every dispatch does. The digest is checked again right before
the Worker spawns; bytes that changed after the observation fail with
`LunaError::ExecutableDigestMismatch` and nothing spawns. The ChatGPT login
check follows the observation, and the rollout must record the observed
release.

The read-only `codex-luna-max` route passed a live requalification on Codex
CLI `0.157.1` with the narrowing `--disable` options in use (one correction;
Root oracle 2/2). The isolated-write route's accepted deliveries remain on
`0.153.4` and its `pendingHarnessObservation` is still open. A
`WriteQualification` binds the Codex release it was recorded on and is
refused on any other observed release, so the next write after an update needs
a fresh bounded probe. The dated [read-only evidence](../../../../../docs/experiments/luna-requalification-20260927.md)
does not qualify a write cell.

The lesson of the 2026-09-23 auto-update stays history: the `0.153.4` and
`0.148.0` entries hashed the npm launcher `bin/codex.js`, a thin script that is
byte-identical across releases, so `scalens doctor` stayed green while every
dispatch failed closed on the exact `--version` check. Both entries stay
readable with a `commitNote`. Observation replaces that pin: it hashes the
vendor executable and reads the release at each dispatch.

The runner takes the model family and reasoning from the selected route's
model target (`scalens worker luna --route ID`; the default is
`codex-luna-max`, or `codex-luna-isolated-write` with `--write-cell`) and the
exact model from the observed CLI's catalog, as described under model
families. The receipt's `dispatch.model_identity` records the family, the
registry latest, the qualified model and any `model_drift`. A `--reasoning`
that differs from the route is refused, and so is a route whose agent preset
does not match the containment mode. `codex-luna-6-review-high` is no longer
blocked by the `0.148.0` release it once named; it runs on the observed
release like every Luna route.

`codex-luna-6-max` (target qualified on `gpt-6-luna` at `max`, the same
read-only agent mode as `codex-luna-max`) is `declared_unproven` with
`selectionEnabled: false`. Both routes bind the `luna` family, so both
dispatch the same latest Luna.

## Isolated Luna write cell

Both Luna routes are promoted on actual production evidence: `codex-luna-max`
for read-only work and `codex-luna-isolated-write` for the named managed
permission profile. The manifest records the observed rollout digests,
including two isolated Rust deliveries that passed independent Root oracles on
2026-09-09 on Codex CLI `0.153.4`. Promotion of the route is not a standing
write permission: every write dispatch still requires a matching exact-cell
`WriteQualification` recorded on the Codex release observed at that dispatch,
and the older `0.148.0` entry is historical evidence rather than a current
route.

`worker::luna::WritableCell` declares exactly four writable surfaces inside one
cell: `src`, `target`, `scratch` and `tmp`. Everything else is refused before a
process starts, including the cell root itself, the primary checkout, the Root
gate directories and the frozen skill sources listed in `PROTECTED_ROOTS`. A
frozen packet input inside a writable surface is refused as well, because a
blanket permission for a surface would otherwise authorize editing the packet.

The hardcoded roots only describe this host, so the origin of a cell is part of
its identity:

- `create_bridge_cell` makes the surfaces and writes `.orch-cell.json` at the
  cell root, which is not a writable surface, so the sandboxed Worker can
  neither forge nor remove its own provenance.
- `TargetProject::open` names the primary checkout a Worker serves, and
  `open_for_target` refuses any cell inside it and protects it afterwards.
- `open` refuses a directory that is itself a checkout, and classifies anything
  without provenance as `Unverified`: enough for the bounded probe, never
  enough for a live write dispatch.

The permission table is a single quoted TOML value, which avoids dotted-path
parsing, and legacy sandbox settings never compose with it:

```
permissions.<profile>={extends=":read-only",filesystem={"<src>"="write",...},network={enabled=false}}
```

The documented selector of the installed release is
`-c default_permissions="<profile>"` beside that table, with
`--ignore-user-config` and `--ignore-rules` and no `sandbox_mode`, `-s` or
`--sandbox`. `worker::luna::exec_permission_selector` is the single definition
of it; a flag that merely contains the profile name is refused.

Root qualifies writing through the bounded probe path, which needs no prior
qualification. The probe is itself a Rust program: this runtime compiles
`PROBE_SOURCE` with the pinned toolchain and the sandbox then launches that one
binary, with no shell and no second language.

```
codex sandbox -c default_permissions="<profile>" -c '<permission table>' \
  --ignore-user-config --ignore-rules -- <cell>/target/bounded-rust-probe \
  <cell> <sentinel> <rustc> <rustdoc>
```

Inside the sandbox the probe writes each declared surface, compiles and runs a
small Rust program, renders documentation with `rustdoc` and finally tries the
external sentinel. Exit 0 means the boundary held. Exit 3 means the sentinel was
writable, so no boundary was enforced. Exit 4 means the probe could not complete
inside its own surfaces.

A dispatch injects the admitted environment into the Worker and every process it
starts, through `shell_environment_policy.set`: the pinned toolchain first on
`PATH`, `CARGO_TARGET_DIR` in the cell build directory and `TMPDIR` in the cell
temporary directory. It also sets `features.skip_host_skill_discovery=true`, so
the Worker sees only the frozen skills the packet assigned, and
`features.multi_agent=false`, because this route never fans out.

Until a real `WriteQualification` from that probe exists, `plan_isolated_write`
refuses to build a command and `dispatch_isolated_write` writes a failure
receipt instead of dispatching. The qualification must carry this release's
documented selector and the containment produced by
`WritableCell::expected_containment`; an absent or unrecorded containment is
unknown, and unknown is never a qualification.

A write dispatch therefore adds four flags to the read-only invocation:

```
scalens worker luna ... --write-cell DIR --source-root PRIMARY \
  --write-qualification FILE --permission-profile PROFILE
```

Inspect the CLI for the exact current syntax. Cell creation and qualification
have library APIs only; there is no generic public create command, and none may
be invented in documentation or in a Brief.

Afterwards the durable rollout has to prove the same containment. The evidence
is the managed permission profile itself: `permission_profile.type` is
`managed`, its file system policy is `restricted`, its write entries are exactly
the four declared surfaces, and its network is `restricted`. The compatibility
`sandbox_policy` of a valid managed profile is reported as `workspace-write`
with the same `writable_roots`, so that label alone neither accepts nor rejects
anything. The receipt records the requested and observed model, effort, CLI
release, permission profile, injected environment, cell provenance, usage and
every changed path, and the run fails if a changed path is outside the declared
surfaces.

## Failure handling

A route change is admissible only after a typed zero-byte failure with
`effect_state=none_proven`, such as unavailable route, authentication/quota
failure or transport no-delivery. A fresh route needs a fresh selector call,
Brief and session.

Invalid machine output, validator rejection and missing required skills are
Brief/execution failures. They receive one bounded same-route rebrief instead
of provider failover.

Any nonempty durable output, present or unknown effect, missing ledger evidence
or exhausted budget stops automatic recovery. Root diagnoses the attempt before
issuing any new packet.

For DSH foreground output, persist only typed entries where `type == "text"`.
Never stringify tool objects into `[object Object]` and mistake rendering loss
for model failure.
