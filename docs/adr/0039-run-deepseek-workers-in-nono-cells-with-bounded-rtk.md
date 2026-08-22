# Run DeepSeek Workers in nono cells with bounded RTK

## Context and motivation

The Product Owner authorized a narrow implementation scope: use exact DeepSeek
Pro at maximum reasoning as both coordinator and fresh Workers, let them write
inside prepared cells, and remove sandbox friction only when evidence shows a
legitimate operation is blocked. The route must remain inexpensive and smooth
without turning a worktree, prompt instruction, or broad `danger-full-access`
setting into a security boundary.

Live evidence exposed both sides of that requirement. The first strict `nono`
profile confined cell writes, sibling-cell writes, unrelated reads, Keychain
IPC and network egress, but Harness shell calls returned `spawn EPERM`. The
failure was not a need for broader filesystem authority: Harness searched an
unrestricted user `PATH`, and its first inaccessible runtime directory caused
the spawn failure. A separate hostile probe then found a real boundary defect:
granting read access to the whole Harness checkout made its `.env` readable
through a symlink. These observations require different treatment. The first
is removable Safety Friction; the second is a security invariant failure.

Two controlled Rust A/B families also showed that pinned RTK reduced total
DeepSeek Pro cost by about 28.5% and 30.8% while all four arms passed the same
raw external gate. RTK compressed roughly 36.8 KB of failing test output to
277–355 bytes, but hid assertion detail, so a global activation would trade
away evidence quality.

## Decision

The current DeepSeek evidence connector has one promoted write-capable local
route:

- exact Harness commit `99f6f02fecdb7dff40c3fbc9470f5907c29f74ca`, exact
  `deepseek-v4-pro`, and `reasoningEffort: max` for the coordinator and all
  in-process children;
- a prepared workspace under `~/.dsh/worker-cells/`, wrapped by pinned
  `nono 0.74.0`, with writes confined to that cell and egress allowlisted only
  to `api.deepseek.com`; the proxy admits only `GET /models` and
  `POST /chat/completions`;
- the real DeepSeek key captured outside the sandbox by the `nono` supervisor.
  Harness receives only a short-lived phantom token, while the credential file
  is denied to the entire sandboxed tree by direct path, symlink and hardlink;
- a small allowlisted `PATH` plus read-only access to the exact Node runtime,
  rather than the user's ambient executable search path;
- only the cell-staged `ponytail`, `rtk-evidence` and `orch-worker` roots in the
  Harness skill catalog; global Harness and Agents skills are not inherited;
- Harness' inner file sandbox disabled only when the entire Harness process
  tree is already inside `nono`. Harness reports `danger-full-access` at its
  inner layer, but this does not grant host access: `nono` remains the
  authoritative OS boundary. The older `--local-unsafe` evidence path retains
  Harness confinement and is not promoted as a production cell;
- pinned RTK promoted only for noisy `cargo test` output. Raw output remains
  recoverable inside the same cell, the external acceptance gate runs raw,
  telemetry is disabled, and missing failure detail triggers raw recovery.
  Global `rtk init`, implicit hooks, source reading, sandbox claims and RTK as
  an oracle remain prohibited.

Every production dispatch, including `--check`, runs a fail-closed executable
preflight. It pins the Harness commit and clean worktree, nono/profile/Node/RTK
digests, rejects symlinked control directories, proves direct, symlink and
hardlink access to `.env` fails, proves the Harness subprocess scrub removes a
credential-shaped canary, proves Harness holds a phantom rather than a real
DeepSeek key, proves Keychain listing fails, and proves shell spawning, RTK and
cell-local writes work. A no-network `nono why --self` counter-probe must report
DeepSeek allowed and `example.com` denied. A failed probe blocks dispatch.

The completed credential-proxy conformance receipt is the 2026-08-15 `r3`
three-actor smoke. Its immutable connector preflight proved that the Harness
parent received only a non-real phantom credential; live provider requests
succeeded through the proxy. The coordinator, foreground Builder and
foreground Critic then used
their own tool subprocesses to prove that `DEEPSEEK_API_KEY` and every
provider-credential-shaped variable were absent. All three durable session
headers record exact `deepseek-v4-pro` with `reasoningEffort: max`; all three
invoked the cell-local Ponytail and RTK skills and verified `rtk 0.45.0`.
Byte-exact Worker and Critic artifacts and the final receipt remain in the
durable `nono-credential-proxy-smoke-20260815-r3` cell.

Observed failures enter one of two paths. A security-boundary failure becomes
an immediate invariant/probe repair and cannot be learned away. Legitimate
friction becomes a typed candidate scoped to model, harness, environment and
task family. It may change the PATH, brief, route or capability only after a
reproduction and a counter-probe; it does not become permanent prompt prose.
Sol remains the only promoter. Interface-shape errors already caught by an
immutable consumer gate are recorded as redundant learning candidates rather
than duplicated as another rule.

## Expected result

Fresh Pro coordinators, Builders and Critics should run real commands and write
only their prepared cell without receiving the real provider key or seeing the
Harness credential file, another
cell, unrelated Keychain state or unrelated network destinations. Ponytail and
RTK instructions should arrive through the native Harness skill mechanism for
the coordinator and every child. Common shell output should cost materially
less without changing the acceptance oracle or losing recoverable evidence.

When a Worker trips over a real tool or sandbox limitation, the system should
remove the smallest proven obstacle instead of either retrying wastefully or
opening the host. Repeated failures should improve routing and setup; singular
repository accidents should not accumulate as folklore.

## Consequences

This promotes the local connector for prepared DeepSeek write cells and
evidence workloads; it does not implement the future Rust Worker runtime,
reconnectable Job API, integration queue, Git Autopilot or production deploy
authority. The primary checkout remains unwritable by this route. A Harness,
Node, nono, RTK, model or profile epoch change invalidates the corresponding
receipt and requires preflight plus the relevant benchmark again.

The nono profile is currently pinned to the canonical local Harness checkout
because its credential deny and supervisor-side capture are path-specific. A
different checkout fails closed until its secret path and read set are
evaluated. The connector's promoted authority is the prepared write-capable
cell; its legacy read-only option is not an OS-level read-only product claim.
Stronger VM-backed
cells remain available for workloads whose required OS, build, network or
untrusted-code properties exceed this proven process-cell envelope.
