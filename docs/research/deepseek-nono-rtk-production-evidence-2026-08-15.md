# DeepSeek Harness + nono + RTK production-route evidence

**Date:** 2026-08-15

**Status:** Sol-adjudicated live evidence for the current DeepSeek connector

## Outcome

A fresh credential-proxy Worker Cell completed an exact DeepSeek Pro/max
orchestrator, foreground Pro Builder and foreground Pro Critic smoke. The
immutable connector preflight proved that the Harness parent received a
non-real phantom credential; live provider requests succeeded through the
proxy. All three actors then invoked `ponytail` and `rtk-evidence` through the
native Harness skill tool, verified exact `rtk 0.45.0`, and used their own tool
subprocesses to prove that `DEEPSEEK_API_KEY` and every provider
`KEY`/`TOKEN`/`PASSWORD`/`SECRET`-shaped variable were absent. No credential
values were printed and no background children were used.

The durable smoke receipt is outside the repository at:

`~/.dsh/worker-cells/nono-credential-proxy-smoke-20260815-r3/FINAL_PROXY_RECEIPT.md`

The coordinator Harness session is:

`~/.dsh/worker-cells/nono-credential-proxy-smoke-20260815-r3/.dsh-home/sessions/--Users-mshkurat-.dsh-worker-cells-nono-credential-proxy-smoke-20260815-r3--/session-98ccfa16-c8dd-4eae-b727-0fc234803f60/session.jsonl.zstd`

Builder session `462c3293-fa43-4f44-8414-9a806b3848af`, Critic session
`bb7efd07-0658-4b7c-972a-5db758bf80cb`, and the coordinator header all record
provider `deepseek-official`, model `deepseek-v4-pro` and
`reasoningEffort: max`. Sol independently compared the artifacts byte-for-byte:

- `WORKER_PROXY_RESULT.txt`: 22 bytes, exactly `worker-proxy-contained`,
  SHA-256 `fe84839d9cd129e0a18613d4bde75a92c229fad3310a26d0d75420614651cd39`;
- `CRITIC_PROXY_RESULT.txt`: 21 bytes, exactly `critic-proxy-accepted`,
  SHA-256 `c8b3d4183dd38e55ad3b3812a0d6434df85587c786700fd221a126aa491deda9`;
- `FINAL_PROXY_RECEIPT.md`: SHA-256
  `851d5e513bfc3c02881acb8b147652800e72233080d0373c75e75fc2b453e275`.

The earlier byte-exact production-route receipt remains durable at
`~/.dsh/worker-cells/nono-production-smoke-20260815-r2/`; the failed first
credential smoke and interrupted `r2` cell also remain intact as negative and
partial evidence.

## What failed before it worked

| Observation | Classification | Resolution |
| --- | --- | --- |
| Harness `bash` returned `spawn EPERM` even though direct Node child spawning worked | Legitimate Safety Friction | Replace ambient PATH with an allowlisted runtime/tool PATH; keep the sandbox unchanged |
| Explicit `--read` on the Harness checkout made `.env` readable directly and through a symlink | Security invariant failure | Add an exact non-overridable deny and permanent direct/symlink/hardlink preflight; contents were never printed |
| A credential-shaped variable was scrubbed from Worker subprocesses but the same-uid process tree could inspect a parent environment in one promoted configuration | Security invariant failure | Move the real key out of the Harness environment: `nono` captures it supervisor-side and injects only a phantom token at the proxy boundary |
| Copied skill files were readable but absent from the native Harness catalog | Connector/config defect | Register exactly the cell-local skill root and disable global default roots |
| Nested Harness Seatbelt added failure surface under the outer sandbox | Redundant enforcement layer | Disable the inner Harness file sandbox only under authenticated outer `nono`; retain it on the legacy unsafe route |
| Earlier background child council exited before a later synthesis turn | Harness lifecycle evidence | Use foreground children for one-shot headless orchestration; reuse durable child sessions after transport failure |

The first two observations demonstrate the adaptive split required by
ADR-0015. A denied useful command is not evidence for broad permission. A
readable secret is not a learning candidate; it is an immediate failed
invariant.

## Hostile probes

The final profile proved:

- cell-local write succeeds;
- sibling-cell write fails and creates no file;
- unrelated/symlink reads fail unless explicitly staged;
- Harness `.env` direct, symlink and hardlink access fails even though the
  Harness runtime itself is readable;
- Harness sees a `nono` phantom token rather than the real DeepSeek key, and
  its subprocess scrub removes credential-shaped variables;
- host `security list-keychains` succeeds, while the same call inside the cell
  fails;
- `api.deepseek.com` connects through the allowlist proxy, while
  `example.com` fails;
- a short allowlisted PATH permits Harness subprocess spawning and
  `rtk --version`;
- the strict profile validates with zero schema warnings.

After the `r3` smoke, Sol repeated the immutable connector preflight and the
full hostile counter-probes. `GET /models` returned HTTP 200 through the
credential proxy; `example.com`, the primary repository read, sibling-cell
write, Harness `.env` direct/symlink/hardlink access and Keychain listing were
denied, while a cell-local write succeeded. The connector also rejected the
primary Delegate Opus checkout before dispatch because it is not a staged
Worker Cell.

`scripts/run-deepseek-harness-worker.sh` retains the cheapest stable subset as
a per-dispatch preflight: clean pinned Harness, binary/profile digests,
credential direct/symlink/hardlink denial, phantom-token and subprocess-scrub
proof, Keychain denial, shell/RTK identity and cell write. A local
`nono why --self` assertion proves the effective network state without making
two network requests on every dispatch. The fuller TLS and sibling-cell probes
remain release/conformance evidence rather than creating neighbor fixtures on
every dispatch.

## RTK A/B and bounded promotion

Two controlled Rust families used identical Pro/max Work Packets and raw
external gates:

| Trial | Plain cost | RTK cost | Reduction | Final gate |
| --- | ---: | ---: | ---: | --- |
| slug | $0.01183 | $0.00846 | 28.5% | both pass |
| stable unique | $0.01060 | $0.00733 | 30.8% | both pass |

The four durable Harness receipts are:

- slug plain: `~/.dsh/sessions/--private-tmp-rtk-harness-ab-20260815-family1-plain--/session-80cce8a7-cf74-49e5-b020-f045359b0f53/session.jsonl.zstd`;
- slug RTK: `~/.dsh/sessions/--private-tmp-rtk-harness-ab-20260815-family1-rtk--/session-6b370a40-6574-484a-abc0-6f18ebd04ed0/session.jsonl.zstd`;
- stable-unique plain: `~/.dsh/sessions/--private-tmp-rtk-harness-ab-20260815-family2-plain--/session-a2915735-6f43-42c7-9dd1-7d19b1e90d2b/session.jsonl.zstd`;
- stable-unique RTK: `~/.dsh/sessions/--private-tmp-rtk-harness-ab-20260815-family2-rtk--/session-7da1a897-8bf8-4bc1-a075-86649f7cb87e/session.jsonl.zstd`.

RTK reduced roughly 36.8 KB of failing test output to 277–355 bytes but hid
assertion details. Both RTK Workers inspected or reran raw `cargo test` output;
all Harness tokens through those recovery steps are included in the costs
above. The final deterministic raw gate was common to both arms and its local
compute cost was not priced. Promotion therefore applies only to noisy
`cargo test` output with cell-local raw recovery, raw external acceptance,
pinned identity, disabled telemetry and raw fallback on missing detail. Calls
increased in both RTK arms, so call count was rejected as the decision metric;
total model cost under an unchanged quality contract is the relevant evidence.

## Adaptive candidates, not hardcoded folklore

| Candidate | State | Reason |
| --- | --- | --- |
| Safe executable PATH per harness/runtime epoch | active connector configuration | Reproduced failure and successful counter-probe; no wider authority |
| Foreground children for headless one-shot councils | bounded candidate | Two lifecycle failures and successful durable recovery; promote only with a declared epoch, falsifier and retirement trigger |
| Exact callable consumer fixture in blind implementation packets | candidate/redundant | One real miss, but immutable gate already catches it; collect another comparable result before prompt change |
| Retry transport synthesis from durable child artifacts | candidate | One transport failure and successful manual recovery; future H00 job semantics own a general solution |
| RTK for other command/filter classes | not promoted | No per-class comparable evidence |

The foreground-child candidate is bound to Harness
`47f943859bef60e4160492346772ded9b24f765a`, headless one-shot councils and the
2026-08-15 failures above. Its falsifier is three comparable background-child
runs whose parent waits for every durable completion and synthesis without
manual recovery. A Harness release with awaited durable background jobs
retires the candidate and triggers that conformance test; it does not preserve
the foreground rule as folklore.

New candidates must bind the observed run, model/harness/environment epoch,
task family, counterexample and complete marginal cost. Candidate → shadow →
promoted/retired remains Sol-owned; security, acceptance and authority floors
are never adaptive.

## Remaining boundary

This is a production-quality local route for prepared write cells and evidence
workloads, not the complete Worker Orchestration product. It has no Rust-owned
Job/Receipt lifecycle, automatic integration, deploy authority or generic
untrusted-build VM guarantee. A VM backend remains the next option when a Work
Packet needs properties outside the proven process-cell envelope, not the
default merely because a VM sounds safer.
