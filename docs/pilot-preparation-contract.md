# Frozen P01 contract v1

Implement a bounded Rust source-and-experience preparation, not admission.
Module worker/pilot_preparation.rs exports prepare_pilot(&serde_json::Value)
-> Result<serde_json::Value, String>. Error string starts with one fixed class
plus colon: invalid_request, source_missing, source_digest_mismatch,
source_unreadable, experience_refused. Exact remainder/order unspecified.
CLI scalens worker pilot-prepare --request FILE prints JSON on success (0),
errors to stderr with empty stdout (2). No providers are called.

Closed request:
{schema_version:1, repo_root:string, state_root:string,
 sources:[{source_id:string,path:string,role:string,sha256:string}],
 experience:{request:<existing prepare request>,catalog:<existing v2 catalog>}}

repo_root/state_root must be absolute paths without parent traversal.
repo_root must exist as a directory; state_root may be absent (then existing
required experience preparation refuses). No cwd fallback. Existing paths
must canonicalize; roots may use OS canonical aliases (/var on macOS).
sources 1..16, unique source_id and path. source_id matches src-[a-z0-9-]{3,64}.
path is relative POSIX, normal components only, no empty component, dot,
parent, leading slash, backslash, NUL. sha256 lowercase64 hex.
role contract|helper|doc; at least one contract; helper is optional when
there is no dependency. Caller is responsible for declaring all helpers.
Reject symlink in ANY component below canonical repo root, nonregular file,
invalid UTF8, more than512KiB/file or2MiB aggregate. Bounded reads use limit+1
even if metadata changes. Symlink/nonregular/encoding/size => source_unreadable.
Path escape/invalid shape => invalid_request; not found => source_missing.
Validate the whole outer structure and catalog version2 before source reads.
No requirement to duplicate the existing catalog/card parser.

All source bytes read once; hash and returned text refer to those same bytes.
Missing file or changed byte hash refuses. Manifest digest is brief::digest
of the source metadata array {source_id,path,role,sha256,bytes}, in input order.
request_digest uses existing brief::digest of exact input JSON.
Call LearningCycle::new(state_root).prepare_experience(request,catalog).
Require catalog version2; its existing parser enforces required_cards.
Do not change existing v1/v2 experience compiler behavior.
Experience state is not altered. Existing compiler may create a coordination
lock on existing state; do not promise zero filesystem effects from it.
No new state directory/DB on refusal. No new DB or storage abstraction.

Success exact fields:
{schema_version:1,preparation_kind:"pilot_dispatch_preparation",
 advisory:true,policy_effect:"none",dispatch_allowed:false,
 repo_root:<canonical absolute>,state_root:<supplied absolute>,
 request_digest,manifest_digest,
 sources:[{source_id,path,role,sha256,bytes,text}],
 experience:<unchanged existing prepare_experience result>}.
dispatch_allowed:false is intentional: this validates supplied context only,
does not attest credential/quota/capability, reserve capacity, select a route
or authorize an external call. Hashes never prove semantic source completeness.
CLI implementation may raise the request byte-read bound locally if necessary
but never relax other CLI readers or compiler limits.

Acceptance:
0. Valid temporary repo and seeded existing experience => exactly this schema,
exact source text/bytes/digests, required advice included. Same bytes deterministic.
1. Relative root, traversal/absolute source, duplicate path/id, extra top field,
wrong schema or v1 catalog => refusal before any provider. No state directory.
2. Missing source and changed source bytes => corresponding distinct classes.
3. Symlink final or intermediate component, oversized and non-UTF8 => refusal.
4. Missing required evidence or insufficient experience budget => experience_refused,
no prepared result; direct existing v1 calls still behave as before.
5. Running from a different cwd yields the same output with absolute request path.

P01 owns only pilot_preparation.rs, its unit tests, worker/mod.rs module export,
and CLI binding/help. No change to existing preflight or learning behavior.
Use existing std/dependencies. No new runtime languages or dependencies.
Public build: cargo test --locked --manifest-path
apps/session-command-center-preview/Cargo.toml --lib
with existing CARGO_TARGET_DIR/TMPDIR. Never write source through Bash.
Root runs independent CLI acceptance outside worktree. Root gates are not
source grants. Read Ponytail then Worker skills before implementation.

Child tasks return JSON cases {name,changes:[{path,value}],expected_class}
against provided complete real fixture; success expected_class=null.
No invented APIs, Rust setup, placeholders, unknown CARD fields, or shell.
Each output at most2 cases. Critics later examine contract+candidate results.
