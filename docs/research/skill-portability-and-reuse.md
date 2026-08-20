# Portable skill delivery for fresh Workers

**Status:** supporting research; product contract accepted in [ADR-0012](../adr/0012-give-each-run-an-immutable-skill-capsule.md)
**Evidence snapshot:** 2026-08-03

## 1. Decision this research enables

The reader is the product owner or engineer deciding how Worker Orchestration
should give a fresh Worker an existing skill such as Ponytail without asking
Sol to paraphrase the skill and without installing a mutable global catalog
into every agent system.

The product decision is now accepted: Worker Orchestration promises an
**immutable per-run Skill Capsule**. This research supplies the evidence and
bounded Rust MVP shape without first inventing another skill format, package
manager, linter, or agent runtime.

This research extends the thin-kernel boundary accepted in ADR-0011. It does
not change Delegate Opus or implement Worker execution.

## 2. Product problem

Worker Orchestration deliberately starts Luna and Flash with fresh context.
That improves focus, but a new Worker may still need a reusable operating
method such as Ponytail, a repository review skill, or a typography skill. Sol
should be able to request that method by identity. Sol should not spend tokens
rewriting it into every Worker Brief, and the Worker should not search an
unbounded or drifting global skill library.

The hard part is not copying `SKILL.md`. A skill may contain scripts,
references, host-specific frontmatter, tool dependencies, hidden effects, or
instructions that conflict with the Worker Brief. Different hosts discover
skills in different directories and do not enforce the same extensions.
Treating all `SKILL.md` folders as interchangeable would create false
portability and an agent supply-chain boundary with no owner.

### Jobs to be done

| Actor | Job | Successful outcome |
| --- | --- | --- |
| Sol as Orchestrator | “When I dispatch one bounded task, attach the exact approved skills it needs by name.” | Sol supplies identities and constraints, not a prose retelling; missing or contradictory guidance blocks dispatch. |
| Fresh Worker | “Give me one coherent assignment and only the methods needed for it.” | The Worker receives the Worker Brief plus exact activated skill content, with support files available and no irrelevant catalog noise. |
| Product maintainer | “Change Worker model or harness without rewriting skills or learning state.” | A versioned Host Adapter handles layout and activation; the skill source and run evidence remain stable. |
| Security reviewer | “Prove what instruction package and authority reached the Worker.” | A receipt binds source, revision, digest, scan, compatibility, approval, adapter, and materialized bytes. |
| Skill owner | “Publish one portable skill without surrendering ownership to every harness.” | The active run consumes an immutable snapshot; improvements return through a reviewed source change rather than in-run mutation. |

### Accepted product promise

> A Worker receives one conflict-free Worker Brief and an exact, immutable set
> of approved skills for that run. It never has to guess which version or
> instruction wins, and a running skill never changes underneath it.

ADR-0012 accepts this promise and its fail-closed dispatch boundary.

## 3. Product options

| Option | User-visible consequence | Product consequence |
| --- | --- | --- |
| Copy all skills globally to every host | A skill is usually present, but Workers see noisy catalogs and can select irrelevant or stale versions. | Fast prototype; version drift, name collisions, context pressure, and cleanup become permanent product behavior. |
| Use one shared mutable skills directory | All hosts appear to share one library and avoid duplicate files. | Host compatibility stays implicit; one foreground agent can alter policy for concurrent or future runs. A symlink is not an ownership or security boundary. |
| **Materialize an immutable per-run Skill Capsule** | A fresh Worker gets only the requested, approved skills and their exact support files. Missing or incompatible required skills stop the launch instead of degrading silently. | Requires a resolver, compatibility report, read-only materializer, Host Adapters, and receipts. It gives deterministic runs, bounded context, safe replacement, and traceable learning. **Accepted in ADR-0012.** |

## 4. What already exists

The ecosystem already solves most edge mechanics. The product should own the
live invariants and compose existing components behind adapters.

### Adoption matrix

| Project | Strong reusable work | Boundary or concern | MVP disposition |
| --- | --- | --- | --- |
| [Agent Skills](https://github.com/agentskills/agentskills) | Open `SKILL.md` format, compatibility metadata, supporting resources, validation rules, and progressive disclosure. | It is a format, not a resolver, trust system, sandbox, or activation receipt. | **Adopt as the canonical portable authoring format.** Do not create another prose skill format. |
| [skillfile 1.9.1](https://github.com/eljulians/skillfile/releases/tag/v1.9.1) | Apache-2.0 Rust crates for parsing, sources, exact locks, conflict handling, and deployment to Claude Code, Codex, and OpenCode. | Its own documentation explicitly says it does not sandbox or verify installed content. | **Evaluate `skillfile-core`, `skillfile-sources`, and `skillfile-deploy` as pinned dependencies** behind our contracts. Do not adopt its global-install workflow as the run model. |
| [agnix 0.45.0](https://github.com/agent-sh/agnix/releases/tag/v0.45.0) | MIT/Apache-2.0 Rust validation engine; 444 rules overall, with Agent Skills and host-specific `SKILL.md` rules. | Format and quality validation do not establish that a skill is safe to execute. | **Evaluate `agnix-core` as the format-validation dependency** and retain our own compatibility verdict. |
| [SkillSpec 0.2.2](https://github.com/modiqo/skillspec/releases/tag/v0.2.2) | Structured routes, dependencies, checks, proof, Doctor analysis, and effect-surface/least-privilege proposals. Rust crates and a standalone CLI exist. | Published crates describe themselves as internal; the project is young, and its own documentation says it is not a security sandbox. | **Use behind an experimental adapter**, initially as a scanner or offline conformance tool. Do not make its schema or runtime the live authority in MVP. |
| [Hermes Agent](https://github.com/NousResearch/hermes-agent) | External skill directories, quarantine, selective bundle copying, content hashes, scanner attestations, provenance lock, audit log, explicit skill preload, snapshots, and rollback-oriented curation. | Foreground `skill_manage` can update an external directory when the process can write it. Autonomous curation treats that directory as read-only, but the filesystem does not. Its background skill reviewer is intentionally biased toward changing a skill in most sessions, which conflicts with our recurring-evidence policy. | **Use Hermes as a replaceable Worker harness and implementation reference.** Reuse its concepts and conformance cases; enforce capsule read-only access outside Hermes. Disable or isolate autonomous skill mutation for Worker runs. |
| [Runx](https://github.com/runxhq/runx) | A strong split between `SKILL.md` judgment and typed `X.yaml` execution/authority/evidence, digest-bound manuals, narrowing authority, and verifiable receipts. | Its runtime overlaps the Live Orchestration Kernel; most Rust crates are still around 0.1 and the workspace currently requires a newer Rust toolchain than the likelier MVP dependencies. | **Use as an architecture and conformance reference**, not as the MVP runtime. Borrow the authority and receipt questions, not its whole graph engine. |
| [Grimoire 0.12.1](https://github.com/grimoire-rs/grimoire/releases/tag/v0.12.1) | Apache-2.0 Rust implementation of OCI distribution, digest pins, locks, and compatibility across coding agents. | It is a young binary-oriented package manager, while the MVP first needs local/Git exact snapshots and per-run delivery. | **Keep as the OCI and registry reference.** Re-evaluate when remote publication becomes a measured need. |
| [Vercel skills 1.5.21](https://github.com/vercel-labs/skills/releases/tag/v1.5.21) | `skills use` selects one skill, materializes it in a temporary directory, preserves supporting files, and creates a fresh-agent prompt containing the exact `SKILL.md`. | TypeScript production dependency, limited launch adapters, and not a full trust or compatibility layer. | **Use `src/use.ts` as a behavioral conformance case** for exact, non-paraphrased skill injection. Do not add it to the Rust runtime. |
| [Skills Manager](https://github.com/xingkongliang/skills-manager) | Mature UI ideas for discovery, multi-host mapping, presets, activity logs, Git backup, conflict handling, and restorable snapshots; Rust/Tauri core. | Its central mutable library plus global/project synchronization optimizes human workstation management, not immutable fresh Worker runs. | **Reuse UX and snapshot ideas only.** Do not make its central repository or SQLite state canonical for dispatch. |
| [agent-skills-guard](https://github.com/bruc3van/agent-skills-guard) | Substantial Rust scanning ideas: traversal, magic signatures, Unicode, taint-like chains, effect categories, hard blocks, and cross-skill signals. | The README claims MIT, but the repository has no root `LICENSE` and GitHub detects no license at the evidence date. | **Do not copy or depend on code until licensing is clarified.** Public behavior can still inform test cases without copying implementation. |
| DSPy / GEPA | Evidence-backed prompt and policy optimization. GEPA is already accepted as an offline Policy Laboratory. | It does not resolve, validate, secure, or deliver skills across hosts. Putting it in the live skill path would couple two separate jobs. | **Keep outside Skill Capsule delivery.** Capsule receipts may later supply frozen evidence to the GEPA laboratory. |

### The useful Hermes mechanisms and the important trap

Hermes is the closest existing reference for the operational shape:

- URL and GitHub installs copy the selected `SKILL.md` and referenced support
  files into quarantine rather than cloning an arbitrary repository into the
  live catalog.
- Its lock records source URL, exact content hash, scanner version, findings,
  timestamp, and whether the attestation was fresh or cached.
- `skills.external_dirs` makes an external catalog discoverable, and
  `--skills <name>` explicitly preloads selected skills.
- Hub state already separates quarantine, lock, and audit material.

The trap is equally concrete: Hermes documentation states that foreground
skill-management actions update an external skill in place when filesystem
permissions allow it. Only autonomous curator paths treat external skills as
read-only policy. Therefore, a shared directory registered through
`skills.external_dirs` is useful discovery plumbing, but it is not a capsule
boundary. The Host Adapter must expose the run snapshot read-only and keep all
Worker-writable paths elsewhere.

The Hermes background reviewer is also too eager for our learning contract: it
tells the model that most sessions should produce a skill update. Worker
Orchestration instead records every run but promotes only recurring comparable
evidence under Sol. Hermes can execute a Worker; it cannot own policy
promotion.

## 5. Proposed Skill Capsule contract

### Inputs

The Orchestrator supplies:

1. run identity, Worker identity, target host, and repository boundary;
2. the already reconciled Worker Brief;
3. zero or more required skill requirements, each containing a logical name,
   source constraint, revision constraint, and optional arguments;
4. the active trust, authority, and Adaptive Worker Policy versions.

Sol supplies identities and decisions, not copied skill prose.

For a normal known skill, Sol should need only its logical name. A committed
`Skillfile`/lock or another approved source registry maps that name to its
source constraint. An explicit source in the request may override the mapping
only through the same trust policy. If neither an approved mapping nor an
explicit reviewed source exists, the resolver stops; a Worker never performs
fuzzy community search and chooses its own operating policy.

### Output

The capsule builder returns either:

- a run-owned read-only directory containing only approved skills, a manifest,
  host-specific views, and an activation envelope; or
- a typed refusal explaining that a required skill is missing, unlicensed,
  unapproved, contradictory, invalid, unsafe, or incompatible with the target
  host or Worker authority.

There is no “continue without the skill” fallback for a required skill.

### Lifecycle

```mermaid
flowchart LR
    A["Skill requirement"] --> B["Resolve exact source and revision"]
    B --> C["Quarantine immutable bytes"]
    C --> D["Validate Agent Skills format"]
    D --> E["Scan content and effect surface"]
    E --> F["Build host compatibility report"]
    F --> G["Sol resolves brief or skill conflicts"]
    G --> H["Apply trust and approval policy"]
    H --> I["Materialize read-only run capsule"]
    I --> J["Host Adapter activates required skills"]
    J --> K["Dispatch fresh Worker"]
    K --> L["Seal activation and run receipt"]
```

“Install” in this flow means resolve into a local content-addressed cache and
materialize into the current run. It does not mean mutate a host's global
skills directory.

The lookup order is deliberately small: already locked project requirement,
approved organization or user requirement, then an explicit new source sent
for approval. Community marketplace discovery belongs outside the active
Worker launch and is not an implicit fallback. A cache miss downloads the
locked bytes; it does not broaden the search.

### Mandatory behavior

1. Resolve an exact source and revision. Floating branches can be input
   constraints, but the run records the resolved commit and bytes.
2. Validate the Agent Skills format before the skill becomes visible to a
   Worker.
3. Copy into quarantine without executing package content.
4. Reject traversal, escaping symlinks, unsupported file shapes, and mutable
   references before scanning.
5. Produce a machine-readable effect and host-compatibility report.
6. Ask for approval for an unknown community digest; reuse approval only for
   the exact digest and trust policy version.
7. Reconcile skill guidance with the Worker Brief before launch. An unresolved
   conflict is a Briefing Conflict and goes to Sol.
8. Materialize only requested skills and their referenced support files into a
   run-owned read-only tree.
9. Activate every required skill before the task begins. Presence in a catalog
   alone is insufficient.
10. Record both upstream and materialized digests; never silently change a
    skill during an active run.
11. Never let a skill broaden the Worker's filesystem, network, credential,
    tool, or model authority. Effective authority is the intersection of the
    capsule request and the already approved Worker grant.
12. Return learning through Adjudication Records and reviewed source changes.
    A Worker cannot patch the capsule or promote a lesson itself.

## 6. Portability and activation

### Compatibility classes

| Class | Meaning | Dispatch behavior |
| --- | --- | --- |
| Portable instruction | Agent Skills fields and prose only; no host-specific dependency. | May run on every validated Agent Skills host. |
| Portable with resources | References, templates, or scripts with declared runtime and effects. | May run only where the adapter can expose files and the Worker grant covers every effect. |
| Host-extended | Uses optional host fields or lifecycle behavior beyond the common standard. | Adapter reports supported, ignored, translated, or blocking extensions explicitly. |
| Host-bound | Depends on a particular MCP server, subscription, model, billing rule, authority role, or host-only lifecycle. | Runs only on the declared host and role. It is not degraded into a portable skill by dropping fields. |

### Host Adapter mapping

| Host | Run-local view | Strongest available activation | Required adapter guard |
| --- | --- | --- | --- |
| Codex | `.agents/skills/<name>/` under the run workspace; Codex officially scans repository and user Agent Skills locations. | Explicit `$name` invocation or an adapter-generated exact skill envelope. | Respect Codex's initial skill-list budget; expose only requested skills and verify the full content was attached. |
| OpenCode / OpenCode Go | `.agents/skills/<name>/`; OpenCode natively discovers this Claude/agent-compatible path and loads through its `skill` tool. | Permit only requested names, then invoke through the native skill tool; if the host cannot prove preload, inject the exact rendered `SKILL.md` as the launch envelope. | Configure per-agent skill permission; never expose the global user catalogs to the Worker run. |
| Hermes | A read-only capsule root registered in the Worker's run-scoped `skills.external_dirs`. | `--skills <name>` preloads exact selected skills for the session. | Use isolated run configuration, prevent foreground writes at the filesystem boundary, and disable or isolate curator/background skill mutation. |
| Claude Code | `.claude/skills/<name>/` in the run workspace or an added read-only directory containing that layout. | Explicit `/name`; exact envelope is the fallback when launch telemetry cannot prove activation. | Do not rely on user-global skills in remote sessions; account for Claude-specific frontmatter and one-turn tool grants separately. |

An **activation envelope** is host plumbing, not a second Worker Brief. It
contains the exact approved `SKILL.md`, capsule support-file location,
arguments, and digest. It never paraphrases or supplements the instructions.
The Vercel `skills use` implementation is the simplest existing conformance
example for this fallback.

Each host chooses exactly one activation mechanism for a skill. The adapter
must not both natively preload and inject the full envelope, because duplicate
instructions waste context and can create different lifecycle semantics.

Before an activation envelope is built, Sol checks the skill against the
Worker Brief. This preserves the accepted promise that a Worker receives one
clear assignment and never has to infer precedence between task, policy, and
skill.

## 7. Capsule manifest and receipt

The exact serialization is an implementation choice. The live kernel must own
these semantic fields:

| Group | Required evidence |
| --- | --- |
| Run | schema version, capsule ID, run ID, Worker identity, host, Host Adapter version, creation time |
| Source | logical skill name, source type and locator, requested constraint, resolved revision, source digest |
| Ownership | declared license, publisher or local owner, trust tier, exact-digest approval reference |
| Validation | Agent Skills validator and version, findings, pass/fail, normalized compatibility metadata |
| Security | scanner identities and versions, attestation freshness, findings, requested effect surface, blocked effects |
| Compatibility | target host and version, portability class, supported/ignored/blocking fields, required tools and files |
| Materialization | selected file list, materialized digest, read-only proof or mount mode, collision resolution |
| Activation | requested arguments, activation mechanism, activation proof, content digest observed by the host |
| Policy | Worker Brief digest, Adaptive Worker Policy version, authority grant digest, Sol conflict/adjudication reference |

The receipt should answer five questions without replaying the conversation:

1. Which exact skill bytes were selected?
2. Why were they trusted and considered compatible?
3. What authority did they request and actually receive?
4. Did the host load the intended content before work began?
5. Can the run be reproduced without consulting a mutable global directory?

## 8. Security model

Skill quarantine is only the supply-chain layer. The proposed OS containment,
capability intersection, consequence authorization, and receipt boundary are
specified separately in
[Worker execution guardrails](worker-execution-guardrails.md).

| Risk | Required control |
| --- | --- |
| Malicious prose or prompt injection | Treat skill content as approved policy input, not repository truth. Scan it, show provenance, and reconcile it with higher-authority invariants before activation. |
| Malicious scripts or disguised files | Quarantine without execution; inspect type, references, effect surface, and declared runtime. A scanner verdict never replaces the Worker sandbox. |
| Source drift or time-of-check/time-of-use | Bind validation and approval to canonical content digests; materialize from the validated cache object, not from the moving source checkout. |
| Shared-policy mutation | Run-owned read-only capsule; Worker writes go only to its isolated code workspace and output area. No shared mutable skills root. |
| Host-extension mismatch | Compatibility report fails closed for a required field or dependency. Unknown frontmatter is not assumed harmless. |
| Authority escalation through `allowed-tools` or scripts | Effective grant can only narrow. Host-specific convenience grants cannot exceed the Sol-approved Worker grant. |
| Name collision or shadowing | Capsule-local logical names are unique; a collision is resolved before materialization or blocks dispatch. Do not depend on host precedence. |
| Unlicensed community code | Record license and source. Unknown or conflicting licensing blocks automated reuse. |
| Credential leakage | Skills declare credential identities, never secret values. Host Adapter delivers only approved handles through the Worker sandbox; manifests and receipts contain no credentials. |
| Cargo-cult self-modification | Workers and cheap critics create evidence, not live skill edits. Repeated comparable evidence and Sol approval remain mandatory for policy or source changes. |

“Read-only” cannot mean only `chmod` on a directory owned by the same process:
a Worker with ordinary filesystem authority could reverse that bit. The Host
Adapter must use a read-only mount, an OS/sandbox denial, or an equivalent
boundary that the Worker grant cannot undo. The content-addressed cache is not
mounted into the Worker at all; only the selected immutable run view is.

## 9. Rust MVP shape

Ponytail's constraint is useful here: start as one Rust package with cohesive
modules, not a fleet of services or one crate per noun. Split crates only when
a public boundary or replacement need is demonstrated.

| Module | Owned responsibility | Candidate reuse |
| --- | --- | --- |
| `skills::resolve` | Source constraints, exact revision, cache identity, lock evidence | `skillfile-core`, `skillfile-sources` 1.9.1 |
| `skills::validate` | Common format plus host-specific compatibility report | `agnix-core` 0.45.0; Agent Skills fixtures |
| `skills::inspect` | Quarantine rules, file/ref graph, effect report, scanner adapter, trust/approval input | SkillSpec CLI or crates behind an adapter; Hermes and Runx conformance cases |
| `skills::capsule` | Deterministic selected-file materialization, read-only tree, canonical digest, manifest | Rust filesystem primitives and content hashing; behavior compared with Vercel `skills use` |
| `hosts` | Codex, OpenCode, Hermes, and Claude Code layout, activation, version/feature checks, telemetry | `skillfile-deploy` mappings plus official host contracts |
| `receipts` | Capsule and activation evidence linked to the Worker run | Rust-owned schema; Runx receipt questions as a reference |

The likely common dependency floor is Rust 1.91 because current agnix requires
it; skillfile requires 1.82. Runx currently requires Rust 1.97, which is another
reason not to embed its runtime in the MVP. Toolchain and dependency versions
must be pinned by the eventual implementation plan, not copied blindly from
this evidence snapshot.

### What the Rust kernel should not implement in MVP

- another public skill authoring format;
- a marketplace UI or central mutable skill library;
- OCI publication before a real distribution need exists;
- its own LLM optimizer or GEPA replacement;
- a general agent runtime, graph engine, or sandbox;
- automatic skill rewriting from one failed run;
- a universal translation of every host-specific frontmatter field.

## 10. Conformance cases

### Ponytail: portable success case

Ponytail contains one `SKILL.md`, declares MIT, uses no scripts or tool
dependencies, and expresses a host-independent development policy. It should:

1. validate as a portable instruction skill;
2. resolve to one source and materialized digest;
3. materialize alone when requested;
4. activate on Luna or Flash without Sol copying its prose;
5. remain read-only to the Worker;
6. produce the same semantic skill content through every supported Host
   Adapter.

### Delegate Opus: correct rejection case

Delegate Opus is intentionally host- and role-bound. It depends on the
`opus_subscription` MCP bridge, Claude.ai Max-only billing proof, exact
`claude-opus-5`, filesystem and quota guards, and Sol's exclusive authority.
It should:

1. validate structurally but classify as host-bound;
2. report its tool, subscription, model, billing, and authority requirements;
3. be rejected as a required skill for an ordinary Luna or Flash Builder or
   Peer Critic;
4. remain available to the compatible Sol-owned orchestration surface;
5. never become “portable” by silently deleting the requirements that make it
   safe.

These two fixtures prevent both false rejection of a simple skill and false
acceptance of a structurally valid but semantically incompatible one.

## 11. Phased delivery

### Phase 0 — dependency and conformance spike

- Freeze Ponytail and Delegate Opus as opposite fixtures.
- Evaluate the public APIs and failure semantics of the pinned skillfile and
  agnix crates.
- Run SkillSpec boundary/Doctor as a replaceable scanner candidate.
- Produce capsule manifests and Host Adapter launch plans without executing a
  Worker.
- Compare materialized bytes and activation envelopes with Vercel `skills use`
  and Hermes lock/attestation behavior.

Exit: the team can select dependencies on evidence rather than README claims,
and every rejected dependency has a recorded reason.

### Phase 1 — Skill Capsule MVP

- Local folder and Git sources with exact resolved revisions.
- Content-addressed cache, quarantine, format validation, effect report,
  exact-digest approval, and read-only materialization.
- Codex, OpenCode, Hermes, and Claude Code Host Adapters for the small common
  contract.
- Required-skill activation and typed refusal before Worker dispatch.
- Capsule/activation receipt linked to the existing Worker run evidence.
- No marketplace, automatic updates, or in-run skill mutation.

Exit: Sol can send a fresh Luna or Flash Worker a brief plus Ponytail by
identity; the Worker receives exact approved content, while Delegate Opus is
blocked on an incompatible Worker route.

### Phase 2 — measured hardening

- Community discovery and approval UX only after MVP usage shows demand.
- More scanners and effect analyzers behind the same adapter, compared against
  frozen malicious/benign fixtures.
- Host-version compatibility matrix and regression corpus.
- Cached capsule reuse and setup-latency optimization without weakening digest
  identity.
- SkillSpec contract/proof experiments and optional Grimoire/OCI distribution.

### Post-MVP — Value-Gated Rust Convergence

The thin kernel is the fastest way to establish product contracts, not a
promise to leave every useful mechanism in a separate framework forever. A
later development track should test whether Workers can safely absorb and
maintain valuable upstream behavior in Rust, including a coherent synthesis of
mechanisms that currently live in several projects.

A convergence candidate enters implementation only when it records:

1. the exact upstream revisions, licenses, files or behaviors in scope, and
   the reason independent adapters are no longer the best product shape;
2. the measured current cost or limitation and the expected improvement in
   correctness, security, reliability, latency, tokens, observability,
   integration simplicity, or strategic control;
3. the full expected cost of implementation, model use, Sol review,
   differential testing, upstream monitoring, and continuing maintenance;
4. a frozen parity suite written before replacement, plus improvement criteria
   that make “better than upstream” observable rather than rhetorical;
5. an abort boundary, rollback route, and conditions under which the product
   should retain or return to the external component.

The decision compares expected verified product gain and avoided dependency
cost or risk against implementation tokens, Sol review, shadow operation,
upstream monitoring, maintenance, and opportunity cost. No universal weights
are invented before real port data exists, but omitted lifecycle work counts
against the candidate rather than disappearing from the estimate.

“Better than upstream” is always scoped to the product contract and declared
dimensions. A combined Rust component may be better for Worker Orchestration
because it has one authority model, stronger receipts, lower latency, or fewer
failure boundaries; it need not replace every feature or claim universal
superiority over the source projects. Selected upstream behavior must first
reach parity, and safety invariants cannot be traded for efficiency.

The lifecycle is:

`inventory → value gate → behavioral specification → differential/parity run → Rust port or multi-source synthesis → shadow/dual run → Sol acceptance → upstream watch → retain, update, or retire review`.

Upstream watch compares pinned sources with new releases and creates a bounded
update candidate containing relevant behavior changes, security fixes, and
parity impact. It never auto-merges upstream code, regenerates the Rust port,
or changes active policy. Irrelevant churn should cost only a cheap
deterministic preflight; expensive analysis begins only after a relevance
signal.

Useful maturity evidence is repeated, economical delivery: the Worker system
can preserve parity, add verified product value, respond to relevant upstream
changes, and keep lifecycle cost below the benefit. Rust code volume, a
completed translation, or a self-authored benchmark is not success. GEPA,
Hermes, `nono`, SkillGuardrail, h5i, context-mode, or later projects may become
candidates, but none is scheduled for porting merely because Workers are able
to write the code.

## 12. MVP acceptance checks

1. A run requesting only Ponytail exposes no other user or global skill.
2. A cache miss resolves and quarantines the exact source; a cache hit returns
   the same digest without a network requirement.
3. Source mutation after capsule creation cannot change the active run.
4. A missing, invalid, unapproved, contradictory, or incompatible required
   skill prevents Worker launch with a typed reason.
5. Delegate Opus is rejected for ordinary Luna and Flash Worker roles.
6. A foreground Hermes attempt to patch the mounted capsule fails at the
   filesystem boundary.
7. Every adapter either proves native activation or uses the exact-content
   activation envelope; catalog presence alone never counts as success.
8. The same approved source digest yields equivalent semantic content across
   all supported adapters, while adapter-specific files remain explicit.
9. No capsule or receipt contains credentials or mutable branch-only identity.
10. Destroying run material does not remove the content-addressed cache or
    alter another run; retaining a run keeps enough evidence to reproduce it.

Efficiency should be measured from the first run: capsule setup latency, cache
hit rate, tokens added by activated skills, global-catalog tokens avoided,
blocked incompatible dispatches, manual approvals per new digest, and defects
attributable to skill drift. Numeric promotion thresholds should follow real
baseline variance rather than be invented in planning.

## 13. Decision outcome

ADR-0012 accepts the immutable per-run Skill Capsule. Worker Orchestration
therefore blocks dispatch when a required skill cannot be resolved, approved,
reconciled, materialized, and activated safely. The motivation remains fresh
Worker context, cross-host reuse without Sol paraphrase, and prevention of
shared policy drift; the expected result is cheaper dispatch, reproducible
behavior, and safe replacement of Workers and harnesses.

## Sources

- [Agent Skills specification](https://agentskills.io/specification)
- [OpenAI: Build skills](https://learn.chatgpt.com/docs/build-skills)
- [Claude Code: Extend Claude with skills](https://code.claude.com/docs/en/skills)
- [OpenCode: Agent Skills](https://opencode.ai/docs/skills/)
- [Hermes Agent skill guide](https://github.com/NousResearch/hermes-agent/blob/main/website/docs/user-guide/features/skills.md)
- [skillfile](https://github.com/eljulians/skillfile)
- [agnix](https://github.com/agent-sh/agnix)
- [SkillSpec](https://github.com/modiqo/skillspec)
- [Runx](https://github.com/runxhq/runx)
- [Grimoire](https://github.com/grimoire-rs/grimoire)
- [Vercel skills](https://github.com/vercel-labs/skills)
- [Skills Manager](https://github.com/xingkongliang/skills-manager)
- [Agent Skills Guard](https://github.com/bruc3van/agent-skills-guard)
