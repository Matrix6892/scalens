# FSM wave — verified current-runtime implementation

Authority: user requested current-runtime FSM wherever useful, verified Fable
followups, up to five concurrent Opus, and prevention of Worker scope errors.
This is not H1 acceptance. Primary baseline HEAD:
`a553502c126879ddbefaa96fd44689b75b956df3`.

## Frozen checks and observed baseline

Root state: `/Users/mshkurat/.codex/state/orch/scalens-fsm-20260910/`.
Full baseline gate: `/tmp/scalens-fsm-baseline-20260910.log`, exit 0.
Private Rust oracle is outside all Worker surfaces. Baseline: six failing
behavioral assertions and two passing controls. Failures cover unknown job
status, completed without result, foreign job UUID, nonobject job panic,
removal of archived snapshot binding and malformed digest archive. Controls
cover stable completed retrieval and external running observation preserving
archive. A separate actual old-UI sequence reproduced shared snapshot loss:
cleanup A left archived B bound but unable to export. Provider bytes survived.
The separate cell-consumer baseline fails because a repeated unmanaged
dispatch does not update its recorded evidence. No compilation failure is
counted as a behavioral RED.

## The observed audit failure

Exact Opus 5/xhigh audit execution job
`99d1dced-5241-4247-98e2-3f199181c0e4` wrote a report despite an empty writable
surface. The post-output validator rejected it before any Root integration.
Worktree and cost are retained; attempt is settled as rejected. Root feedback
`0f174d5e-6a82-477f-abe0-7c842aa784ee` attributes the scope error to Worker,
not the validator. Its retained report is evidence, not accepted execution.

Root found a concrete enforcement gap: prepared writable_paths did not narrow
the actual ClaudeRequest tool/settings surface. Empty paths were omitted from
the binding text. Root also rejected the initial prevention design during
understanding: pinned Claude Code 2.1.266 treats allowWrite as additional and
initializes its native write list with cwd. Omitting cwd from explicit settings
therefore does not prove it unwritable. After one source-bound rebrief, Root rejected the second design too: moving
cwd but adding the worktree with --add-dir still restores broad native writes.
No implementation was sealed from those receipts. Root implemented a bounded
repair: absent prepared scope preserves legacy, empty scope removes Bash/Edit/Write,
nonempty scope limits Edit/Write to literal validated paths and explicitly
denies Bash writes to the whole worktree. Per-call scratch remains writable.
Native consumer qualification now passes as described below.

## Prevention loop and authority

Existing runtime automatically retains durable jobs and rejection evidence;
Root adjudicates cause and settles actual attempts. `learning prepare` selects
applicable lessons and inserts existing preparation controls. A new prevention
candidate needs an unchanged oracle, a distinguishing case and next-consumer
check. `learning evaluate-lessons` reports evidence-based recommendations;
it cannot activate policy. A failure can close only through matching
`verified_prevention`, never a few successful runs or non-reproduction.

This wave implemented the precise write-authority guard and qualified its
native consumer. It does not claim an autonomous general self-repair service or
universal disappearance of model mistakes. Unknown Root timing is omitted
from numeric ledger fields and remains unknown, not zero. Subscription
utilization and list-price estimates are separate, never charges to an API.

## Resource checkpoint

One preservation execution admission was blocked on cache budget before a job
or provider call existed. Root retained debug helper binaries in local state
and ran Cargo's profile-dev cleanup only in the primary target after checking
that no compiler owned it. It removed 2.0 GiB of regenerable debug files;
release and all worktrees/source/receipts were retained. The identical request
key then created job `14010aa7-31c5-4915-8293-bcd7dcadfb33`. Budget/lease guards
were not weakened.

## Native write-authority evidence

Exact Opus 5/xhigh on Claude Code 2.1.266, execution job
`3e36aacb-b561-427f-bf83-81582f805e43`. Root inspected the actual native tool
results and retained file bytes. The frozen Rust program compiled and ran in
scratch: both Bash source writes refused and scratch write succeeded. Scoped
Write created its exact granted JSON; one deliberately requested ungranted
Write refused and its sentinel is absent. The bridge correctly rejected this
negative probe as `claude_permission_denied`; qualification passed without
relabelling the attempt as accepted execution. Its cause is the Root probe
brief, not a Worker coding error. Understanding used Glob/Grep/Read and left
an empty source diff. Full evidence is `native-authority-evidence.json` in Root
state. This qualifies the pinned current native harness, not arbitrary future
versions. The preserved post-output guard remains independent.

The original audit failure and the expected negative probe now have matching
`verified_prevention` receipts. A fresh backlog read confirms they leave the
open backlog while their rejected jobs remain unchanged. Fourteen unrelated
older failures remain open; this wave does not claim to have solved them.

## Integrated verification checkpoint

Root `./scripts/check.sh` at `/tmp/scalens-fsm-integrated-gate.log` passed
430 Rust tests, Clippy, release, activation and 80 XML eval definitions.
Private `oracle-final.log`: 8 primary behavioral/compatibility checks plus
one cell next-consumer and one shared-snapshot cleanup/reopen/export check pass.
Jobs, cells and preservation attempts are adjudicated and settled; product
prose was accepted after Root repairs. Native probe is settled as rejected
with positive qualification evidence. No runtime receipts enter Git.

Finalization has a separate independent behavioral RED:
`finalization-oracle-before.log` calls actual MCP against a credential-free
fixture with an unwritable event journal; the baseline deletes its reviewed
worktree before the append fails. Root stopped its implementation understanding after one rebrief: the second
receipt asserted directory synchronization unnecessary at journal replacement.
No execution was sealed. Root implemented the bounded repair: durable typed
intent, same controller lease upgraded exclusively, profile append/compaction
serialization, fsync of journal and directory, torn-tail refusal, explicit
proven removal reconciliation, and resume refusal while finalizing.
The exact independent regression now passes (`finalization-oracle-after.log`).
Seven Root-authored product tests additionally cover post-effect completion
failure/reopen, changed review, no intent, live lease, remaining Git registration,
torn tail, real compaction and preservation of unrelated stale registrations.
Global Git prune was removed. Only disposable test worktrees were removed;
all real retained Worker worktrees remain.

Root's intermediate compiler integration failures (Eq derive and a test that
included profile source directly) and Clippy's manual_contains finding were
repaired as Root implementation issues. They are not attributed to Workers.
The profile tests now exercise the actual library consumer. The second full
run exposed a transient journal lease after descriptor inheritance; explicit
unlock now releases the completed critical section even while an inherited
descriptor lives. A deterministic next-append test covers it. Finalization
also explicitly releases its exclusive controller lease.

The fresh release MCP was separately opened and the real completed preservation
job retrieved twice. Result and on-disk bytes stayed identical and arguments
were hidden (`fresh-mcp-retrieval.json`); no provider was invoked. The long-lived
Desktop MCP processes still predate the release and require an application
restart to load all changed handlers. Active native job-run processes do load
the release path, which is how the actual guard was qualified without claiming
a Desktop restart.

## Independent critique and Root decisions

Exact Opus 5/xhigh review execution `8ce8d5f6-ca64-4eb8-966a-0fa016bbce6b`
returned only a response; actual logs show no Bash/Edit/Write/Agent calls and
its worktree diff is empty. Root adjudicated three points:

1. The Git fingerprint covers tracked and nonignored files. This is a documented
   existing boundary, not evidence of a reachable prepared write escape: the
   qualified native source deny applies to ignored paths too. No full cache
   scanner was added to source fingerprints.
2. Accepted prevention hardening: deny paths need literal-path validation too.
   `call_claude` now rejects ambiguous source/credential/protected/sandbox paths
   before preflight/provider. Public tests use the actual call seam with a
   nonexistent provider executable and require the precise refusal code.
3. Cross-job read scoping remains an open qualification question. The reviewer
   inferred access to sibling jobs/worktrees from settings, without exercising
   native Read/Glob/Grep authorization. It is preexisting and outside the changed
   write contract. A dedicated synthetic-sentinel native probe is the next check;
   neither demonstrated disclosure nor complete read isolation is claimed here.

Raw critique and Root adjudication are retained as `review-raw.md` and
`review-review.md` in Root state. The attempt is settled after adjudication;
no second model can accept its own findings or promote policy.

## Observed execution cost

Eighteen captured durable jobs (understanding, rebrief and execution), all exact
Opus 5 at high/xhigh, including rejected attempts. No descendants were used;
the user's maximum of five concurrent Workers was not promoted into policy.
Harness totals: 878 input tokens, 558,722 output tokens, 47,292,278 cache-read
and 1,360,108 cache-creation tokens. Local list-price arithmetic: $51.219659;
it is **not an API charge**. Access used the Claude.ai subscription with extra
usage disabled. Per-call account utilization readings remain in `cost-evidence.json`
and are not summed or treated as task quota consumption. Task quota share and
Root effort remain unknown. Summed Worker duration is 8,145.774 seconds, not
elapsed wall time because calls overlapped. Admission blocks with no job are
not invented provider attempts. Complete per-job evidence is retained locally.

## Acceptance

Root accepts the implemented current-runtime FSM and write-prevention scope.
Final `./scripts/check.sh`: `/tmp/scalens-fsm-final-gate-r4.log`, exit 0,
**431 Rust tests**, Clippy, release, activation and **82 XML eval definitions**.
The private oracle has **11 passing checks** (8 primary, one cell consumer,
one shared archive consumer, one actual finalization journal-failure consumer).
Native write qualification and fresh-process MCP retrieval/schema checks are
recorded above. All 18 captured Opus jobs are terminal and every adjudicated
packet is settled; no Worker awaits correction. Changes remain local and
uncommitted; no primary-to-remote action or retained-worktree deletion occurred.

Remaining product/environment checks are explicit and do not count as passed:
Desktop restart to refresh old persistent MCP processes; human Preview UAT
against real session decisions; bounded native Read/Glob/Grep qualification
using synthetic neighboring-job sentinels. Fourteen older unrelated failures
remain in the durable backlog. H00/H1 and automatic policy promotion remain
outside this accepted scope. The next dependency-complete product steps are in
[the reviewed Fable followup](scalens-product-evidence-20260910.md).
