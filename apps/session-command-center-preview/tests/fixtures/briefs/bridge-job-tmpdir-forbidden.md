# Retire the expired beta Flash identity (R1)

Objective: remove every current selection path for the expired beta Flash
identity and keep its historical evidence readable.

Constraints:
- Write only inside your worktree.
- Do not write to `$TMPDIR`; keep build output out of temporary directories.
- Run `cargo test --locked --offline` and report failures by name.

Report: changed files, test totals and every open Root decision.
