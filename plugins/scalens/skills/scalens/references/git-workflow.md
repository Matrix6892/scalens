# Isolated Worker changes and Root delivery

Load this reference when a packet writes source or Root delivers several accepted
packets. A Git worktree is a separate checkout sharing repository history; its
branch and index keep one Worker's changes apart from another's.

## Before dispatch

Root records the accepted starting commit, one owner, exact writable paths,
dependencies, acceptance checks and local commit authority in each Brief. Use a
separate managed worktree and a `codex/` branch for every writing Worker. Freeze
needed uncommitted input in a separate baseline commit before branching; preserve
the primary checkout's unrelated changes. Read-only reviewers need no extra
checkout. Shared source files have one writer at a time.

Workers run only their assigned checks with their own build output. A Worker may
make a local scoped commit when the Brief grants it, and reports the commit,
changed paths, check results and unresolved limitations. A commit is a draft,
not acceptance. Workers never push, merge, create PRs, finalize another packet,
delete worktrees or prune registrations.

## Root acceptance and integration

Root reads the actual diff and evidence against the frozen criteria, requests
bounded corrections and independently checks material contracts. Integrate
accepted commits in dependency order into a Root-owned branch. Resolve overlap
there; never hide it by discarding the baseline or weakening a check. Run the
integrated gate before claiming completion. A source change after that gate
requires the affected checks again.

Before updating the primary checkout, check that its frozen input has not drifted
and preserve any new unrelated edits. Record each accepted packet and its commit
in the existing execution audit, and update `continue.md` with current evidence
and remaining prerequisites.

Root may push a review branch and create a PR within the user's authorized
delivery scope. Attach every created PR to this chat. Default-branch merge needs
its existing repository policy and passing checks; do not force-push or treat a
Worker report as merge authority. Leave working copies and caches intact unless
their existing lifecycle explicitly authorizes cleanup.

## Existing product boundary

This is Root's working protocol using native Git. It adds no automatic Git
controller. Current P00 proves bounded local commit only; remote Git/PR/merge
automation and broad H1 remain planning-only. Existing bridge worktree isolation,
source admission, cumulative diff and finalization checks remain authoritative.
