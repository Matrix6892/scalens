# Session Command Center Preview

This local macOS Preview puts project-scoped Codex and DeepSeek Harness sessions
on one screen. It shows provider, project, state, lineage, model/usage and attention;
search includes reviewed Closure memory, and **Reveal source file** opens the
exact provider transcript in Finder without changing it.

The product control plane is the Rust release binary `target/release/orch`.
It owns JSON contracts, receipts, route checks, learning state, isolation and
the local acceptance boundary. External `git`, Claude Code, Codex CLI,
OpenCode CLI and DSH Node CLI programs are bounded adapters started by Rust;
they are not alternative product runtimes.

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

Build the product command binary once and use it directly:

```sh
cargo build --release --bin orch
./target/release/orch --help
```

Defaults:

- Codex source: `~/.codex/sessions`
- DeepSeek Harness source: `~/.dsh`
- project-isolated registry/snapshots: `~/.local/share/session-command-center-preview/projects/<project-id>`

Override them with `SCC_CODEX_ROOT`, `SCC_DEEPSEEK_ROOT` and `SCC_DATA_DIR`.

DeepSeek Harness proves project membership either from the durable session
`cwd` or from a trusted-parent receipt written by the connector before model
dispatch. `orch worker deepseek --project-root /absolute/source/project`
passes that identity to the DSH adapter; sessions from the isolated Worker
cell then appear under the source project with the cell name as their
workstream. Missing, malformed, foreign or path-escaping receipts fail
closed; the Preview never guesses project membership from a cell name or copied
files.

## Bounded P00 command surface

The same Rust crate ships an `orch` binary for the local P00 trust boundary.
The examples below use the release binary:

```sh
./target/release/orch p00 plan --project /absolute/project/path --state-root /absolute/state/path
./target/release/orch p00 prepare --project /absolute/project/path --state-root /absolute/state/path
./target/release/orch p00 prepare --run-dir /absolute/run/path --route-manifest /absolute/route.json
./target/release/orch p00 status --run-dir /absolute/run/path
./target/release/orch p00 finalize --run-dir /absolute/run/path --request /absolute/finalize.json --artifact-manifest /absolute/artifacts.json --message-file /absolute/message.txt --branch-slug task-name
```

Every successful command returns JSON with the next safe action. `prepare`
first captures source epoch and an isolated dirty/staged/untracked snapshot,
then binds the accepted route to a checkpoint. `status` is read-only.
`finalize` requires terminal Sol acceptance and complete evidence before it
calls the trusted local Git adapter, creates one collision-safe `codex/...`
commit and persists a byte-stable Closure. Interrupted Git intent fails closed
for Sol reconciliation instead of guessing whether to retry.

P00 is fully rust_native. Product Alignment, model dispatch, Worker/Critic
execution, bounded repair and Sol adjudication still happen through current
Orch outside this command. Rust may call the external `git` CLI for one checked
local commit, but P00 state, snapshot, checkpoint and evidence validation stay
inside the Rust binary.

## Other Rust command surfaces

The same release binary exposes the current orchestration surfaces:

```text
orch learning ...
orch brief ...
orch worker luna ...
orch worker opencode ...
orch worker deepseek ...
orch opus mcp
```

`orch worker deepseek` is the Rust controller of the pinned DSH route. The
`opus mcp` command starts the bounded MCP (протокол вызова инструментов)
adapter for exact Claude.ai Max `claude-opus-5`; it does not add remote Git,
merge, deploy or H00 durable-job authority.

This is not complete S00, H00 or an orchestration MVP. Durable reconnectable
jobs, provider mutation, remote Git effects, network service, vector database
and transcript editing remain absent.
