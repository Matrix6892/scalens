# Local Git reconciliation evidence — 2026-09-09

Root inspected the source tree before integration. There is no configured Git remote. Backups of refs, tracked/index patches and nonignored untracked files live alongside this file. The accepted prior wave is committed as `06ca9772ce25e7f48ff31b89da7c3b364fca6ebb` on `codex/scalens-release-prep`, based on `main` at `86fcdedd43c5a0a23aadaf271e41c1ff66678946`.

| Historical branch | Candidate | Accepted equivalent | Evidence and disposition |
| --- | --- | --- | --- |
| `codex/e3-live-fixture-surface-20260822` | `270e691` | `cd9fda9` | Identical stable patch ID `e4f432067de02c822a93f25e5d4060afdde8e380`; content already applied. |
| `codex/nono-074-requalification` | `4688387` | `48f5f4a` | Identical stable patch ID `5b28b37260cbceb736429ed1e123fe4725665e1e`; content already applied. |
| `codex/ox8-b1-truth` | `3a626b1` | `632d39f` | Identical stable patch ID `67c5f276d2a30a72a3fcd65523158525a8c780f2`; content already applied. |
| `codex/p00-snapshot-cli` | `dbf7a04` and ancestors | `1c9c008` and earlier accepted commits | `git cherry` identifies three nonidentical ancestors, reconciled below. Do not restore the obsolete Python/JavaScript implementation. |

The three nonidentical P00 ancestors are accounted for as follows:

- `ed0392c`: the product spine patch is byte-identical to `a21c6b6` after excluding the two research files. Both research files are byte-identical at accepted `79fc4fd`. ADR 0040 is also identical. Later current-document amendments preserve the separately accepted bounded P00 authorization.
- `e9e82a0` versus `58b8c4a`: range-diff differs only in surrounding check.sh context and gate summary wording that retains the separately integrated OpenCode check.
- `87c4d9e` versus `41ace20`: same check.sh-only contextual difference. Functional source/test patches match.

`4a489bf` subsequently moved the executable control plane to Rust. Restoring candidate trees would undo that accepted migration.

Worktree inventory: 43 registered worktrees at this checkpoint, consisting of all 41 preexisting worktrees and two new release Opus snapshots. Seventeen historical worktrees contain 114 status entries; 30 individual changed files match the current source byte for byte. Directory status entries are preserved, not treated as recursive fingerprints. No worktree was removed, reset, cleaned or automatically accepted.

The dirty terminal-sequence and S3 packet-binding snapshots match the respective files at accepted `f1b0b8f` exactly. Current Rust consumers preserve ordered terminal-message recovery, pre-launch contention classification and packet identity validation. Other old Python/P00/OpenCode candidates are historical copies, not an instruction to restore their retired runtime. Recent Opus snapshots contain accepted wave artifacts plus superseded intermediate drafts; the reviewed current result is preserved in `06ca977` and the durable packet receipts. Runtime homes and project metadata remain outside versioned source.

Root completed the ancestry-only reconciliation of these four superseded branches in `f9574a2` using the `ours` merge strategy. The before/after tree hashes are identical, so no candidate source replaced the accepted runtime. All named branch tips are now ancestors of the release-preparation branch; refs and checked-out historical worktrees remain available. This is not acceptance of every uncommitted Worker draft.

`git fsck --connectivity-only --no-dangling` passed. Local backups and the exact before/after inventories are at `/Users/mshkurat/.codex/state/orch/scalens-release-20260909`. The release added one further bounded storage-repair snapshot, bringing the total to 44 without removing any of the original 41. Final source acceptance and local integration are described in [release status](../product/scalens-release-status-20260909.md) and the Git history.
