# Scalens — development entry point

Scalens lets one expensive orchestrator (**Root**) hand bounded tasks to cheaper Workers and accept results without lowering quality. This repository is its staged development source; the runtime is one Rust release binary, `apps/session-command-center-preview/target/release/scalens`.

**Root** is Gemini 4 Neon at `high` in the Scalens v2 workflow, with `xhigh` for consequential math, recovery, or security. GPT-6.2 Sol and Astra at `high` handle implementation and QA. Root alone owns planning, integration, policy and acceptance. [IA-0006](docs/product/worker-orchestration-intent-amendment-0006-neon-root-and-ambition-engine.md) sets the v2 policy. Use the [canonical skill](plugins/scalens/skills/scalens/SKILL.md) for `scalens-v2` dispatch, onboarding, triage and learning.

## Who follows what

- **Root** follows this whole file.
- **A Worker** (a Scalens packet, Codex/OpenCode cell or isolated Claude worktree) follows its Brief. *Root only* steps are not a Worker's: do not run `./scripts/check.sh` or the full test suite unless assigned, and write only within Brief-granted paths.

## Start here (Root only)

1. Read `README.md` for the product promise and current/planned boundary; use `LLM-INDEX.md` to choose one task-specific route, not the whole corpus.
2. Read `continue.md` for current state and the next safe action.
3. For delegated work, read `plugins/scalens/skills/scalens/SKILL.md`, `docs/DEVELOPMENT.md` and only the relevant reference.
4. For planned Worker Orchestration (H1), follow `LLM-INDEX.md` and [change discipline](docs/architecture/change-discipline.md). Never infer current behavior from planned documents; H1 stays planning-only and bounded P00 grants no H1 authority.
5. Run `git status --short` before editing; run `./scripts/check.sh` first if the last green gate is not from current HEAD.

## Existing Rust CLI routing

The versioned `plugins/scalens/assets/capability-profiles.json` owns route configuration and model families. `scalens route select --request FILE` applies the Rust work-class policy to suggest an executor, model and effort; preparation and the selected adapter validate the exact manifest route. Details: [runtime skill](plugins/scalens/skills/scalens/SKILL.md), [route policy](plugins/scalens/skills/scalens/references/route-policy.md), [development guide](docs/DEVELOPMENT.md).

| Work | Worker |
| --- | --- |
| substantive implementation | latest Opus at `high` |
| financial, recovery, complex code | latest Opus at `xhigh` |
| simple, objectively checkable | latest Luna on the qualified route at `max` |
| independent review (read-only) | suggest latest Luna at `max` (`high` on request); dedicated review routes remain `declared_unproven`; Flash reviewers only on explicit request |
| mechanical | deterministic Rust or Root |

- Model/effort updates use [the adaptation reference](plugins/scalens/skills/scalens/references/model-adaptation.md). Sol/low is an explicit bounded response-only candidate; Sol/high can review another laboratory's author. Qualified Luna remains until comparable full-cost evidence supports replacement. `route select --manifest FILE` previews on-disk policy; cycles use its rebuilt embedded copy. A hypothesis never grants production writes.
- For Opus, `max` needs an explicit user request.
- At most six Workers run at once, at most three write (isolated worktrees with local builds), at most two are Opus (sharing Root's subscription window); read-only review/research may fill other slots; no nested fan-out.
- The existing Rust bridge's independent reviewer must be outside the author's model family and vendor. In the v2 workflow Sol ↔ Astra is same-lab advisory QA. Neon provides cross-lab oversight and checks the acceptance oracle.
- Use R0/R1/R2 rituals by risk; the [skill task loop](plugins/scalens/skills/scalens/SKILL.md#task-loop) defines them. Model and harness resolution, retired identities, Muse admission, ledger experiments and learning are in the skill and route policy.

## Non-negotiable invariants

- Root stays the only final authority. A delegated coordinator may narrow its frozen packet but never widen intent, quality contract, gates, routes, surfaces, budget or authority. A model claiming Root identity is still a Worker.
- Claude access is Claude.ai Pro or Max subscription only: latest Opus by default, Fable only on explicit request. No API billing, fallback provider or usage credits.
- Unknown billing, quota, credential or sandbox state fails closed. A model outside the requested family, a retired ID or an unresolvable latest fails closed.
- Model versions live only in the `modelFamilies` registry. Code, tests and current-state prose name a family; dated history and qualification evidence keep exact IDs.
- Muse only with explicitly public data; private or implicit classification fails closed because the provider may train on inputs.
- An Opus Worker never edits the primary checkout. Writes occur only in a bridge-owned isolated worktree; merge, push, PR creation and cleanup are never automatic. Root integrates.
- Public web, fan-out, slash workflows, effort and filesystem access stay within existing allowlists and quota thresholds.
- Worker output is an untrusted draft. Root runs the private gate outside the Worker's workspace; self-review is never acceptance.
- Learning may improve routing and prompts only after comparable evidence and never weakens a safety invariant.
- Do not commit runtime telemetry (`events.jsonl`, `profile.json`), credentials, OAuth material, worktrees or untracked build artifacts.

## Source and activation

- Physical repository: `/Users/mshkurat/repos/scalens`. Canonical skill: `plugins/scalens/skills/scalens/`; `/Users/mshkurat/.codex/skills/scalens` is a direct symlink. Edit only canonical source.
- Historical compatibility symlinks: `~/.codex/state/orch`, `~/.codex/state/delegate-to-opus` and `~/.local/share/orch` (to their new locations so old absolute paths stay readable). New code and documents never use these names.
- Subscription adapter: `apps/session-command-center-preview/src/opus/`; its Claude/DeepSeek instructions are internal skill references. No overnight automation is enabled. State defaults: learning `/Users/mshkurat/.codex/state/scalens`; bridge `/Users/mshkurat/.codex/state/scalens-bridge`.
- MCP server `scalens` runs `scalens opus mcp` from `/Users/mshkurat/.codex/config.toml` and Claude Code (`claude mcp list`). After binary or config changes, restart `/Applications/ChatGPT.app` and reconnect Claude Code (`/mcp`).
- Build and activate: `cargo build --release --bin scalens --manifest-path apps/session-command-center-preview/Cargo.toml`, then `scalens activate --check`. Use `scalens activate --apply` only when the link is absent; it refuses an occupied path.
- Runtime commands, cycle/P00 boundaries and storage admission: [skill](plugins/scalens/skills/scalens/SKILL.md), [development guide](docs/DEVELOPMENT.md) and [current-state router](LLM-INDEX.md).
- Every bridge execution holds a stable controller lease and a lease for each worktree it uses under `<state>/leases/`; never put either lock inside `target`. Restart every bridge process after a binary update before relying on scoped cache collection.
- Open jobs with unresolved worktrees and old processes that hold only the controller lease protect every cache. Source checkout caches need a separate Root decision.
- Retain warm eligible caches while below budget. Root checks use the primary build target with dev/test `debug=0`, `incremental=false`; keep required release/helper binaries.
- Never delete worktrees, prune Git registrations or treat an arbitrary target-like directory as disposable.

## Change rules

- Preserve backward compatibility unless a concrete enforcement gap requires an interface change; keep collaboration semantics separate from validation and Claude execution. Follow [change discipline](docs/architecture/change-discipline.md) for material Worker Orchestration behavior, product contracts and boundaries.
- When behavior changes, update `SKILL.md`, relevant references, MCP descriptions and evals together.
- Add a deterministic test for every enforceable invariant; model self-review never replaces tests, hashes, lint, type checks or source checks.
- For implementation, root-cause debugging and simplification, bind internal Ponytail (`src/deepseek-worker-skills/ponytail/SKILL.md`) before the Worker skill; unrelated prose/research does not need it.
- Correction briefs carry criterion IDs, expected/actual facts and readable contracts; a protected Root gate path in a stacktrace grants no read access. Attribute Worker, brief, source, validator and environment failures separately.
- Record live Opus feedback only after Root independently reviews the result.
- Keep `continue.md` current before handing the repository to another agent.

## Validation (Root only — VPS Vint Hill by default)

**Owner directive (2026-11-30):** Run all Scalens Rust builds, `clippy`, `fplint`, and Linux-supported tests on **VPS Vint Hill** — **do NOT run local Cargo builds or test suites on Mikhail's MacBook Air** (causes thermal load) without explicit owner approval for macOS-only checks.

```bash
# On VPS Vint Hill (default):
cargo test --manifest-path packages/fplint-kit/fplint/Cargo.toml --locked
cargo test --manifest-path v2/Cargo.toml --locked
cargo clippy --manifest-path apps/session-command-center-preview/Cargo.toml --all-targets -- -D warnings
cargo build --release --bin scalens --manifest-path apps/session-command-center-preview/Cargo.toml

# macOS-only gate (ONLY on explicit owner approval):
./scripts/bootstrap.sh   # first checkout or dependency change
./scripts/check.sh       # full darwin gate (sandbox-exec, Keychain, darwin vendor binaries, .app paths, --features gui)
apps/session-command-center-preview/target/release/scalens activate --check
```

Quote fresh test and eval counts separately for Linux-verified checks vs macOS-only checks left unrun until owner decision. Legacy dev/test profiles use `debug=0`, `incremental=false`.
