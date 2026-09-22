# Declared source navigation: bounded implementation contract (2026-09-21)

Status: Root-frozen candidate, NOT implemented or accepted. Source-backed Opus
research previously used filesystem_access:none explicitly; this opt-in guard
catches that contradiction when the caller declares source_paths. It does not
infer undeclared dependencies or guarantee task understanding/completeness.

Existing owner: apps/session-command-center-preview/src/opus/mcp.rs. Add optional
source_paths to the shared delegate/start_claude_job.delegation schema. No defaults,
permission policy, subscription/model guard, route qualification or DB changes.

Input: array of at most32 strings, each1..512 Unicode scalar characters (matching
optional_string_array). These are chosen trial bounds, not provider limits.
Absent and [] preserve old behavior. Null, non-array, non-string, empty string,
length/count overflow use existing invalid_params. Each nonempty entry must be
relative POSIX normal components; reject slash prefix, empty/dot/parent component,
backslash, control characters and exact duplicate strings: source_path_invalid.
Do not trim, normalize, expand glob/tilde, or interpret paths as instructions.

Nonempty source_paths requires effective filesystem_access=read-only, otherwise
source_paths_require_read_only. Prepared isolated phases already have their own
binding and are not a second source_paths consumer. Preserve existing phase and
resume mismatch checks and their earlier errors. Old read-only sessions may
supply a new navigation list; it is validated afresh each turn and grants no
new access. Missing list on resume means no navigation list this turn, not an
inherited byte-stability promise. Durable job request already retains arguments.

After canonical cwd resolution, before subscription preflight and model calls,
inspect every component with symlink_metadata. Missing -> source_path_missing;
metadata I/O failure, symlink component or non-file/non-directory ->
source_path_unreadable (diagnostic means cannot use as declared navigation).
Directories allowed. Do NOT open/read file bodies or FIFOs. Metadata observation
proves only existence/type at inspection time: NOT OS content readability,
semantic completeness, stable bytes, permission grant or race-free containment.
Actual sandbox remains authority; later read failure returns a Context Request.
No path-capability promise may be inferred from this check.

Append ordered literal source paths with file/directory information to the final
prompt AFTER validation, rebuild workflow wrapper and enforce the existing total
context budget. Label the list as navigation at time of inspection, instruct
Read/Glob/Grep discovery and named Context Request on missing dependencies.
Treat control-free paths as data, not shell commands. Prefer one small helper
owner; no generalized filesystem framework or duplicate source index.

Both synchronous and durable execution use delegate_inner. Queued jobs may
accept storage admission and then fail this guard when run; preserve terminal
failure evidence. Do not claim zero state effects or quota reservation. No
provider invocation on source-path rejection. Do not change jobs admission.

Verification: public unit tests for positive file/directory/order, absent/empty,
null/type/count/character limits, duplicate/traversal/control, missing, symlink
(including parent), FIFO rejection without opening it and metadata-vs-readability
claim. MCP consumer tests for shared schema, none/isolated contradictions and
missing read-only source before subscription preflight, plus unchanged old
execution lease and prepared/resume checks. For valid source navigation/prompt
budget, test a pure helper seam without live subscription calls. Preserve all
existing tests; no network in tests. Root independently checks MCP consumer
refusals and full regression after delivery; Worker cannot declare acceptance.

Writable files: mcp.rs and new tests/opus_source_paths.rs, paths relative to
apps/session-command-center-preview/. Existing tests and this contract are
read-only. Use existing dependencies. fmt/test/clippy use CARGO_TARGET_DIR and
TMPDIR given by sandbox; never try a denied command through a different tool.
Run cargo test --locked --manifest-path apps/session-command-center-preview/Cargo.toml
--test opus_source_paths and relevant opus unit tests. Root owns full check.sh,
release activation and integration. No commits/push/merge/deploy. No new services.
