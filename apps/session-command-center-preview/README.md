# Session Command Center Preview

This local macOS Preview puts project-scoped Codex and DeepSeek Harness sessions
on one screen. It shows provider, project, state, lineage, model/usage and attention;
search includes reviewed Closure memory and explicitly requested raw-history phrases,
and **Reveal source file** opens the
exact provider transcript in Finder without changing it.

The product control plane is the Rust release binary `target/release/scalens`;
`target/release/orch` is a compatibility alias for the same implementation.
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
warnings without deleting prior knowledge. Startup, refresh and history search run
in background threads; the window shows loading/error states and keeps the current
session and closure draft usable. Archive/view changes wait for refresh completion,
and results from an obsolete query cannot replace the current search.
On restart the GUI shows the saved registry immediately, then reconciles provider
sources in the background. The read-only `--probe` waits for discovery to finish.
Refresh clones share an in-memory cache of parsed metadata. File identity, size,
mtime and ctime invalidate changed sources; titles, aliases and attribution
receipts are evaluated again. A file that changes during discovery is rejected
before import with a provider warning, keeping the previous registry intact.
Read/parse failures are not cached. Raw-history search and acceptance evidence
always read their own sources and never use this display cache.

Typing a query searches local metadata/reviewed Closure and the user/assistant text
in original provider history. Raw matches are visibly marked **unreviewed**, show
the source path and never create accepted memory or store transcript bytes in
SQLite. Reads are limited to the first 8 MiB of decoded history per session and
64 MiB per query (a failed source consumes its reserved allowance); partial coverage and unreadable sources are shown as warnings.
Tool output and arbitrary provider JSON fields are not searched. A reviewed
Closure remains searchable after restart independently of source availability.

Codex titles come from an exact-ID entry in the newest 4 MiB of
`session_index.jsonl` or session metadata; DeepSeek uses its `session/title` event.
When neither Codex source supplies a title, the row labels an observed user message
as **First request** (skipping identifiable injected context), and otherwise keeps
the native ID. Existing symlink aliases
and their physical project path discover the same sessions without changing
provider locators or transcript paths.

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

Compare cold discovery and a repeated refresh without opening a window (temporary
registry, real sources read-only, output contains counts/times only):

```sh
cargo run --example preview_cache_probe -- /absolute/project/path
```

Build the product command binary once and use it directly:

```sh
cargo build --release --bin scalens
./target/release/scalens --help
```

Defaults:

- Codex source: `~/.codex/sessions`
- DeepSeek Harness source: `~/.dsh`
- project-isolated registry/snapshots: `~/.local/share/session-command-center-preview/projects/<project-id>`

Override them with `SCC_CODEX_ROOT`, `SCC_DEEPSEEK_ROOT` and `SCC_DATA_DIR`.

DeepSeek Harness proves project membership either from the durable session
`cwd` or from a trusted-parent receipt written by the connector before model
dispatch. `scalens worker deepseek --project-root /absolute/source/project`
passes that identity to the DSH adapter; sessions from the isolated Worker
cell then appear under the source project with the cell name as their
workstream. Missing, malformed, foreign or path-escaping receipts fail
closed; the Preview never guesses project membership from a cell name or copied
files.

## Bounded P00 command surface

The same Rust crate ships a `scalens` binary for the local P00 trust boundary.
The examples below use the release binary:

```sh
./target/release/scalens p00 plan --project /absolute/project/path --state-root /absolute/state/path
./target/release/scalens p00 prepare --project /absolute/project/path --state-root /absolute/state/path
./target/release/scalens p00 prepare --run-dir /absolute/run/path --route-manifest /absolute/route.json
./target/release/scalens p00 status --run-dir /absolute/run/path
./target/release/scalens p00 finalize --run-dir /absolute/run/path --request /absolute/finalize.json --artifact-manifest /absolute/artifacts.json --message-file /absolute/message.txt --branch-slug task-name
```

Every successful command returns JSON with the next safe action. `prepare`
first captures source epoch and an isolated dirty/staged/untracked snapshot,
then binds the accepted route to a checkpoint. `status` is read-only.
`finalize` requires terminal Root acceptance and complete evidence before it
calls the trusted local Git adapter, creates one collision-safe `codex/...`
commit and persists a byte-stable Closure. Interrupted Git intent fails closed
for Root reconciliation instead of guessing whether to retry.

P00 is fully rust_native. Product Alignment, model dispatch, Worker/Critic
execution, bounded repair and Root adjudication still happen through current
Scalens outside this command. Rust may call the external `git` CLI for one checked
local commit, but P00 state, snapshot, checkpoint and evidence validation stay
inside the Rust binary.

## Other Rust command surfaces

The same release binary exposes the current orchestration surfaces:

```text
scalens learning ...
scalens brief ...
scalens route select ...
scalens storage plan|enforce ...
scalens storage cells plan|enforce ...
scalens doctor --json
scalens worker luna ...
scalens worker opencode ...
scalens worker deepseek ...
scalens opus mcp
```

`scalens worker deepseek` is the Rust controller of the pinned DSH route. The
`opus mcp` command starts the bounded MCP (протокол вызова инструментов)
adapter for exact Claude.ai Max `claude-opus-5-5` by default (`claude-opus-5`
and `claude-fable-5-1` only when explicitly selected); it does not add remote Git,
merge, deploy or H00 durable-job authority. `scalens storage` and
`scalens storage cells` report and enforce the local cache admission budgets;
both exit `3` when an admission check blocks.

This is not complete S00, H00 or an orchestration MVP. The bridge does keep
local durable jobs: `start_claude_job` returns a persistent `job_id` and
`get_claude_job` retrieves the result across MCP reconnects, which is a bounded
local capability and not the H00 durable lifecycle. Provider mutation, remote
Git effects, a network service, a vector database and transcript editing remain
absent.
