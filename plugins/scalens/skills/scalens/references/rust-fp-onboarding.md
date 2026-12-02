# Rust-first FP onboarding

On attachment, inspect the external project and offer the
[engineering-discipline package](https://github.com/Matrix6892/engineering-discipline)
and Git-pinned [fplint-kit](https://github.com/Matrix6892/fplint-kit). Use
`scalens-v2 onboard --project . --profile ironclad` for Rust projects.
The attach check is read-only until project changes are authorized.

## Why this helps a model write correct code

- Put pure domain values and transitions in `domain/`. Pass time, I/O and
  external state as explicit inputs at the shell. A model can check behavior
  against a property with only the function and its types in context.
- Model state with exhaustive `enum` matches, units with typed values, and
  failure with `Result` and `?`. Exhaustiveness and error propagation let the
  compiler check locally what the model otherwise reconstructs token by token.
- Prefer owned values across stages and one owner for each mutation.
  Aim for at most 350 lines per source file for new or reshaped modules.
  Keep cohesive units and preserve project-specific thresholds or exceptions.
- Start with `fplint --map` on the pinned tool. Trace the behavior owner,
  signature, callers and tests. Narrow the edit to that path and use the
  compiler, Clippy, fplint and a consumer-level test as applicable.

## Install or reconcile one project

1. Read the root and scoped instructions, current Git state, toolchain,
   existing fplint pins, CI and local overrides. Record what is present,
   missing or conflicting. Offer the smallest useful diff and a pilot target.
2. Resolve the approved upstream sources to full Git commits. Read
   engineering-discipline's pinned `INSTALL.md` and fplint-kit's pinned
   install instructions. If the kit source or pin is unknown, report it as
   missing and proceed with any independent authorized setup.
3. After authorization, use the host's documented onboard mode and inspect
   its proposed delta. If unavailable, apply the same scope by hand.
   Back up affected files or capture their exact preimage. Merge only one
   managed block between `engineering-discipline:start` and
   `engineering-discipline:end` in the project `AGENTS.md`. Add the
   referenced guides under `docs/engineering/` per upstream instructions.
   Leave project-owned text and scoped overrides in place. Surface managed
   block conflicts or edited guide collisions before replacing them.
   Ironclad also manages the `ironclad-standard` block and previews
   `docs/engineering/IRONCLAD_GATE.md` and a starter `mutants.json`. Use
   `--apply` after reviewing the delta. The `standard` profile is the CLI default.
4. Wire the Git-pinned kit into the project's own toolchain or gate. Retain
   an equivalent existing integration and its local overrides. Inspect
   `fplint --map` on one real path and run an applicable lint and smoke test.
   A lint result must identify the violated rule and location.
5. Rerun with the same inputs and confirm zero additional diff. Verify the
   relevant project gate and record versions, touched paths and overrides.
   Roll back by restoring the captured preimages and removing only approved
   install-created files.

A Rust-first policy guides owned new work. A migration of existing code or
a change to global settings requires its own project decision.

## Ironclad verification

Use the checklist for pinned fplint v0.3, checked `try_from` deserialization,
`compile_fail` doctests, `proptest` properties, breadth-first state search,
deterministic simulation tests, and mutation coverage. Where the project supplies
`scalens-gate`, run `scalens-gate --mode full` for the complete project suite.

Populate the starter manifest with at least one variant. Give each variant an
`id`, repository-relative `file`, unique matching `target`, and distinct
`replacement`. Multiple variants may use the same file. Launch the pinned
checker with project-relative arguments, for example:

```sh
scalens-v2 gate mutate-check --manifest mutants.json --pins pins.json \
  --tool checker --source-dir . --out mutation-receipt.json -- ARGS
```

Use a checker whose nonzero exit reflects the verification criterion. The CLI
copies the source without `.git` or `target` and starts each run from the same
snapshot. Use `--scratch-dir` to select an existing scratch location.
The checker still has its normal process permissions and environment.
Record the checker pin, clean exit, variant counts, and receipt digest. Exit 1
records a failed clean control or missed variant. Exit 2 indicates an input or
checker setup error. When the clean control fails, the receipt lists the planned
total and an empty results list because no variant runs.
