# Claude.ai Pro admission — verified, 2026-10-02

Claude.ai Pro and Max pass the same first-party subscription admission. The
live Pro status succeeds; no tariff is relabelled. API/Console/external-provider
routing, unknown auth/billing/quota, enabled usage credits, reserve limits,
exact model/effort, sandbox and no fallback remain guarded.

## Delivery and validation

Base HEAD: `169e8e97e2bf1f87ec57456745f73901c52dbd8f`, branch
`codex/backlog-sweep-20261002`. The reviewed changes remain uncommitted.
The admission condition is in
`apps/session-command-center-preview/src/opus/claude.rs`; current instructions,
errors, MCP descriptions and XML evals were updated together. Historical
qualification and intent evidence was not rewritten.

The documentation gate now recognizes a positive line suffix on absolute
Codex editor links. It still requires existing files, preserves literal colon
filenames and relative paths, and rejects invalid line suffixes. One regression
check covers these boundaries. Both pre-existing research drafts are unchanged;
their hashes are retained in private evidence.

Fresh commands:

```bash
cargo test --manifest-path apps/session-command-center-preview/Cargo.toml --test docs_drift -- --test-threads=1
CARGO_BUILD_JOBS=4 RUST_TEST_THREADS=1 ./scripts/check.sh
apps/session-command-center-preview/target/release/scalens activate --check --repository-root /Users/mshkurat/repos/scalens
python3 /Users/mshkurat/.codex/state/scalens/claude-pro-20261002/fresh-mcp-status.py
```

Full gate: **979 passed, 0 failed, 1 ignored; 153 unique XML evals**. Clippy,
Mac arm64 release, profiles, skill/repository validation and activation passed.
XML validation checks structure and unique IDs, not live model quality. The
pre-existing ignored real Codex sandbox test is unchanged. The separate earlier
adapter/MCP run passed 28 + 10 tests; the documentation run passed four.

## Runtime and current quota

Binary: `apps/session-command-center-preview/target/release/scalens`,
Mach-O arm64. SHA-256:
`107f722143e7e6625815442c6eb2b018cdef538e9d24d68b4c29a765669dd5a1`.
`activate --check` verified the existing canonical skill symlink; no occupied
path was replaced and apply was unnecessary. MCP configuration is unchanged.

The fresh production stdio MCP PID was **26390**. Its observed loaded file
(device **16777229**, inode **148215252**) matched the new file on disk; its
Pro/Max tool description also matched. SHA-256 was unchanged before/after the
probe. This proves this fresh process, not older persistent Desktop clients.
The probe closed only its own session after retaining the evidence.

At **2026-10-02 22:57:01 Moscow** (`19:57:01 UTC`), guarded `opus_status` returned
`ok=true`, `logged_in=true`, `auth_method=claude.ai`, `api_provider=firstParty`,
`subscription_type=pro`, `billingMode=claude.ai_subscription`, and
`extra_usage.enabled=false`. The local `/usage` proof and first-party usage
endpoint both passed. Only initialize, tools/list and opus_status were sent;
no task/model request, invocation receipt or model answer is claimed.

| Window | Used | Observed reset UTC | Moscow reset |
| --- | --- | --- | --- |
| Five-hour | 13% | 2026-10-03 00:39:59.681480 | 2026-10-03 03:39:59.681480 |
| All-model weekly | 10% | 2026-10-03 22:59:59.681504 | 2026-10-04 01:59:59.681504 |

No separate Opus weekly window was reported (`null`); other weekly model
windows were empty. Neither becomes an invented zero. Maximum relevant use
was 13%; ordinary `<90%` and heavy/fan-out `<75%` reserve guards both allowed
work. No reserve/rate-limit refusal or Retry-After was observed. These are
account-wide observations at that instant, not guaranteed future availability
or task-attributable usage. Model availability/identity and task execution must
still pass the actual requested call's guards; no model was invoked to test them.

## Startup evidence

Installed native Claude Code help was observed at its real release path and
SHA-256 `6eab8333fe2121553100d8f40bfada384a3e989b94f947e18ba6677a6fcb41ea`.
Its `--safe-mode` description explicitly disables CLAUDE.md, skills, installed
plugins, hooks, MCP servers and other customizations. The global CLAUDE.md
exists; its contents were not read here. Admin-managed policy, auth, model
selection, built-in tools/plugins and permissions still apply. Automatic memory
is not separately specified by that help, so complete suppression is unverified.
A tools list alone never proves absence of startup context. The bridge retains
the default system prompt plus its explicit control prompt/settings; optional
machine-context exclusion moves sections to a message rather than removing them.
No global files/settings or startup policy were changed. `--bare` stays refused.

## Provenance and retained evidence

Max-only already existed in initial commit `798608a` (2026-08-01) as
`ALLOWED_SUBSCRIPTIONS = new Set(["max"])` and in AGENTS.md. Commit `4a489bf`
(2026-08-30) transferred it to Rust. No separate Pro-specific safety rationale
or human tariff decision was found in that history. Excluding Pro is not proof
of API-billing protection; the unchanged billing guards establish that boundary.

Private, uncommitted evidence directory:
`~/.codex/state/scalens/claude-pro-20261002/`. It contains
`check-resumed-full.log`, `gate-summary.json`, `fresh-mcp-status.json`,
`readiness-summary.json`, `startup-evidence.json`, the observed help,
`preserved-drafts.sha256`, and the final `reviewed-working.diff` plus
`delivery-evidence.json`. Runtime telemetry/credentials are not committed.
Earlier baseline timing failures, the unrelated link failure and the paused
release build (exit 130) remain in their original logs. No check was suppressed.

## Source-chat handoff

Source: `01a0fd81-b0da-7ed0-aa96-9936b10a50db` on `local`,
«Найти сессию про Opus 5.5». Human callback permission and «Дожимай» were
verified with read_thread. Root may now continue its one authorized independent
Opus xhigh packet through a fresh production MCP and recheck quota at dispatch.
It owns the packet, requested exact model and failed-job retry key. This chat
has neither read that packet nor called its model. The source chat owns
`pro-opus`; no duplicate automation or new chat was created. Older Desktop MCP
sessions must be refreshed before using their tool handles; no other client was
interrupted. Broad H1, route promotion, cache deletion and automatic Git delivery
remain outside this task.
