# Scalens (`v3.2`) · Failure-to-Tool Compiler & Multi-Model Orchestrator

> The same mistake never works twice — a living memory of mistakes and strong moves tailored to your models and tasks, compiling recurring worker failures into deterministic tools, backed by product alignment, isolated worktrees, Ironclad verification, and independent cross-model QA. Part of the [**Quiet Latch**](https://github.com/Matrix6892/quiet-latch) suite.

---

## Why Scalens Exists

When one AI model manages another, hard-won lessons normally vanish when the chat ends — and next week a fresh run steps into the exact same trap. Meanwhile, naive parallel orchestrators let agents collide in the same checkout and grade their own homework.

Scalens moves discipline into a deterministic Rust runtime (`v2/` workspace powering `scalens-v2` / `scalens-v3` and `scalens-gate`) plus native editor/agent plugins (`plugins/scalens/`):

1. **Failure-to-Tool Compiler:** Recurring deterministic worker mistakes migrate out of verbose prompts into pinned deterministic tools (`broxy`, `fplint`, domain oracles), while residual prose rules stay version/pair-scoped (`<= 250` tokens) and auto-retire via Canary Holdout on model upgrades.
2. **Living memory tailored to your models (`memory record` / `memory compress`):** Proven failure classes and winning moves accumulate specifically for your model pairs and tasks so known mistakes stop repeating.
3. **Ambition Engine v2 (`$scalens Амбициозно` / `scalens_amb`):** Deterministic kickoff and lifecycle hooks (`PreInvocation` / `kickoff`), Ceiling Map analysis, independent oracles, and empirical verification waves.
4. **Product alignment & single-writer isolation:** Root aligns real product choices before code begins, compiles frozen scoped briefs (`brief compile` / `brief lint`), isolates workers in git worktrees, and requires independent cross-model QA with receipts.
5. **Ironclad verification gate (`scalens-gate`):** Multi-layer invariant, mutation, and provenance verification for the Scalens runtime itself.

## Repository Layout

- `v2/` — Rust workspace (`scalens-core`, `scalens-cli`, `scalens-gate`) providing `scalens-v2` / `scalens-v3` and `scalens-gate`.
- `plugins/scalens/` — Portable skills (`$scalens`, `scalens_amb`, `scalens_ambitious`) and native Antigravity/Codex/T3 lifecycle hooks.
- `packages/` — Supporting verification and tooling packages (`fplint-kit`, etc.).
- `docs/` — Product architecture, intent amendments, audits, and extended Russian documentation ([`docs/README-ru.md`](docs/README-ru.md)).

## Quick Start

```sh
# Build the Rust CLI & verification gate
cargo build --release --manifest-path v2/Cargo.toml

# Inspect environment, models, and briefs
scalens-v3 --help
scalens-v2 brief lint brief.md
scalens-v3 kickoff --project . --open-attempt
```

For Codex, Claude Code, Antigravity, or T3 Code, install or symlink the skill from [`plugins/scalens/skills/scalens/`](plugins/scalens/skills/scalens/SKILL.md).

## License

Source-available under the [**Quiet Latch Source-Available Non-Commercial License (No Code Reuse)**](LICENSE). Free to read, compile, and run locally for non-commercial use; no code reuse or redistribution; commercial use requires a paid commercial license.
