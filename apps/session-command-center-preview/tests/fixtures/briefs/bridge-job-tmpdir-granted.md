# Retire the expired beta Flash identity (R1)

Objective: remove every current selection path for the expired beta Flash
identity and keep its historical evidence readable.

Constraints:
- Write only inside your worktree and the per-call `$TMPDIR` the bridge gives you.
- Use `CARGO_TARGET_DIR=$TMPDIR/target` for every cargo command.
- Never copy the repository, not even into `$TMPDIR` for a mutation check; name the mutants you want and Root runs them.
- Lesson for reviewers: a brief must not forbid `$TMPDIR`, because it is the bridge scratch.
- Run `cargo test --locked --offline` and report failures by name.

Report: changed files, test totals and every open Root decision.
