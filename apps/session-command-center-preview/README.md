# Session Command Center Preview

This local macOS Preview puts project-scoped Codex and DeepSeek Harness sessions
on one screen. It shows provider, project, state, lineage, model/usage and attention;
search includes reviewed Closure memory, and **Reveal source file** opens the
exact provider transcript in Finder without changing it.

For a selected session, **Write reviewed closure** records the goal, outcome,
decisions to keep, unfinished work, useful artifacts, dependencies and next
safe action. Goal, outcome and next action are required, and an explicit review
checkbox is required on every save. A draft stays bound to its original
session; while it exists, selection and archive changes are disabled. If a
stored closure is unreadable, editing is blocked instead of overwriting it.
After restart, full-text search finds its accepted decisions and unfinished
work. Closure editing never changes provider transcript bytes.

Use **Refresh sources** to import newly created Codex and DeepSeek Harness
sessions without restarting the app. Refresh reads provider stores, upserts the
local registry, preserves archived/snapshotted records and shows partial-source
warnings without deleting prior knowledge.

Registry archive is the only enabled lifecycle change. Before archiving, the
app copies the exact transcript bytes into a SHA-256 content-addressed local
snapshot and keeps a durable size/digest binding. The UI can export it; cleanup
is offered only after unarchive while the provider source still exists.
Unarchive changes registry visibility only; it never resumes a session.
Provider resume, fork, archive, trash and delete are disabled.

Run against the current project:

```sh
cargo run -- /absolute/project/path
```

Read-only discovery probe without opening a window:

```sh
cargo run -- --probe /absolute/project/path
```

Defaults:

- Codex source: `~/.codex/sessions`
- DeepSeek Harness source: `~/.dsh`
- project-isolated registry/snapshots: `~/.local/share/session-command-center-preview/projects/<project-id>`

Override them with `SCC_CODEX_ROOT`, `SCC_DEEPSEEK_ROOT` and `SCC_DATA_DIR`.

DeepSeek Harness proves project membership either from the durable session
`cwd` or from a trusted-parent receipt written by the connector before model
dispatch. Pass `--project-root /absolute/source/project` to
`scripts/run-deepseek-harness-worker.sh`; sessions from that isolated Worker
cell then appear under the source project with the cell name as their
workstream. Missing, malformed, foreign or path-escaping receipts fail closed;
the Preview never guesses project membership from a cell name or copied files.

## Bounded P00 structural review

The same Rust crate now validates typed projections of externally verified
`bootstrap_external` checkpoint/Git receipts, structural actor/finding/
adjudication fields, complete-cost handles and deterministic Closure-candidate
composition. It does not authenticate actors or provider independence, invoke
a model Critic, perform repair, call the fixed Node/Python adapters, persist
Closure or write Git.

This is not complete S00, H00 or an orchestration MVP. The bounded Rust P00
review/Closure surface exists, while model dispatch, durable reconnectable jobs,
provider mutation, remote Git effects, network service, vector database and
transcript editing remain absent.
