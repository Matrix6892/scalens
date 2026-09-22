# B — bounded Opus tools and readable scratch, contract v1

Status: Root contract for the next packet, not implemented or qualified. Depends on A1 accepted walking skeleton; hold dispatch until its acceptance and available global slot. Goal: valid scoped edit without an arbitrary executable tool, and exact current-call scratch readable through native Read/Grep. Rust owns policy; prompt bans are not containment.

## Binding and runtime behavior

Optional execution_binding.execution_policy with sole new value "edit_only_v1". Absent field preserves historical behavior; unknown/null/non-string values refuse before provider. Required old source_epoch/skills/writable_paths remain exact. Preserve compiled packet/envelope identity through prepare/seal/resume/correction;changing policy requires new preparation. This is not unbound top-level tools_mode.

Propagate policy through PhaseRequest to ClaudeRequest as optional typed value with backward-compatible serde default. Bind it into existing prepared envelope and persisted evidence;never reconstruct it from current prompt on resume. New tests compare requested/stored/actual policy and reject stale policy changes before provider.

Understanding and empty writable_paths always response-only. edit_only_v1 with nonempty scoped paths offers exactly Read/Glob/Grep/Edit/Write under existing permissions. No Bash,Agent,Workflow,Web tools or MCP execution escape. edit_only_v1 requires workflow none,fanout none,web disabled;incompatible request refuses rather than silently dropping a user-selected capability. At runtime ensure both tools list and settings grant no Bash;auto-allow sandbox flag is not authorization to offer a tool. Keep mandatory sandbox/credential/network protections. Existing post-output fingerprint/protected skills stay.

Root owns Cargo build/test when arbitrary execution tool is absent. Worker returns source edits and named Context Request for diagnostics;never claim Worker ran tests. Root response-only draft bootstrap is still valid until actual edit-only harness qualification.

## Current scratch read

Add exact per-call scratch to native Read allow rules and sandbox allowRead. Native Grep uses the same native read permission. Preserve primary/credential denied paths,protected skills,sibling-call boundaries and source-read-only Bash for historical recipe. No parent /tmp grant,no --add-dir widening,no broad allow. Current scratch need not permit native arbitrary Edit;existing sandbox Bash writes its own scratch only. Refuse unrepresentable permission paths as today.

This does not make an unrestricted-shell packet comply with an interpreter prohibition. Only actual reduced tool availability establishes that property for edit_only_v1. Cargo build scripts themselves are arbitrary code;there is no claim of a controlled Worker build executor in this slice.

## Independent acceptance and qualification

W1 prepare/seal/resume binds exact new policy;old saved packets still parse;unknown/incompatible rejects with no provider effect.
W2 captured provider argv/settings have native edit/read tools but no execution/fanout/web tool. A Rust fake provider tests argument plumbing deterministically;it does not qualify Claude Code itself.
W3 actual pinned Claude Code2.1.266/Opus5/xhigh in a bridge worktree makes one allowed Rust fixture edit,reads it,and cannot access shell because absent from offered tools. Root independently builds/checks result and audit confirms no prohibited tool call. Qualification records exact runtime/policy digest,model,harness,source and permitted surface.
W4 controlled current scratch report is readable via actual native Read and Grep;primary,credentials,sibling scratch remain denied. Use synthetic nonsecret fixtures. A denied read is recorded once;do not retry through a second tool to work around denial.
W5 old prepared build recipe uses source-read-only Bash and own scratch;Root verifies output instead of widening permissions when prerequisites unavailable.
W6 run full gate,update canonical skill/playbook/recurrence-review/MCP descriptions/evals together. Separate runtime implementation/unit evidence/native qualification and current desktop activation;old persistent MCP process is not assumed refreshed by file replacement.

## Ownership and limits

Opus authors response-only patch draft for claude.rs,prepared.rs,mcp.rs,profile.rs and relevant public tests;Root mechanically updates request constructors plus docs and runs private gate. One understanding+at most one rebrief;one execution+at most one correction. Exact source/toolchain/budget frozen at prepare. Root applies integration serially;no primary Worker writes,cleanup,merge/push or automatic policy promotion. Live synthetic qualification is bounded independently and preserved even if unsuccessful.

