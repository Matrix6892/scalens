# Scalens v2 — M0 Frozen Baseline `B` & Digest-Pinned Trust Lock (2026-11-30)

- **Branch / Base Commit:** `feat/scalens-v2` @ `e06025540d36df991a3af1f47f0478f0f6794a6b` (baseline measurement), upgraded by `b670f9546229f1f9da096a057559046db3c0bc49` (M0-A).
- **Host:** VPS Vint Hill (Linux x86_64, `rustc 1.100.1`, Cargo `--jobs 2`, `--test-threads 2`). Zero macOS runs.
- **Frozen Benchmark Manifest `input_sha256`:** `310648e99c627fd2799fab321a51b6a4910a4db966fb84d9f8518ec11091db4b`
- **CRIT-A1 Missing-Base Fixture SHA-256:** `2e281310f6ef22d354147ff9e720b893383ad880d520b03b04535048b431ba42`

## 1. Settling Experiment (`CRIT-A1` — Shared-Host `$PATH` Binary Drift)

Observed on 2026-11-30 14:10 UTC: an unrelated project on shared Vint Hill replaced `~/.cargo/bin/fplint` (`636,016 B`, SHA-256 `f10a9882...`) with a `3,125,448 B` binary (`44b221e0...`).

| Invocation | Executable SHA-256 | Bytes | Exit | Result |
|---|---|---:|---:|---|
| Committed `fplint` v0.2.1 (`--no-clippy --changed --base missing-ref`) | `f10a98829e1f540cf3d9f20c75758597a8058df6babfce2f7ddc3e8623a8adc1` | 636,016 | **2** | Failed closed |
| Live `$PATH` `~/.cargo/bin/fplint` (same args & fixture) | `44b221e010a55c4c19b3b8b38c51d52fe86d0166aa5529a3b5fa63ac060d5587` | 3,125,448 | **1** | Warned and silently fell back to full scan |
| `PATH="$HOME/.cargo/bin:$PATH" scalens-v2 pin run --pins ~/.local/share/scalens-v2/pins.json --tool fplint -- ...` | `f10a98829e1f540cf3d9f20c75758597a8058df6babfce2f7ddc3e8623a8adc1` | 636,016 | **2** | **Verified SHA-256 pre-exec, defeated poisoned `PATH`, 2 ms, JSON receipt emitted** |

## 2. Frozen Incumbent Baseline `B` (3 Runs / Task, Warm Cache, Median Wall ms)

| Stratum / Task | Median ms | Phase Breakdown (`ms / share / Amdahl ceiling 1/(1-f)`) |
|---|---:|---|
| **R0-1** Scan + API map (`122,533` Rust LOC) | 50.263 | Scan `44.113 / 87.8% / 8.17×`; map `5.293 / 10.5% / 1.12×`; harness `0.857 / 1.7% / 1.02×` |
| **R0-2** `broxy` onboard preview (`applied=false`) | 4.656 | Onboard `4.359 / 93.6% / 15.66×`; harness `0.297 / 6.4% / 1.07×` |
| **R1-1** `fplint-kit` full gate (`62` tests + clippy + lint) | 212.755 | Build `38.353 / 18.0% / 1.22×`; test `92.974 / 43.7% / 1.78×`; clippy `71.229 / 33.5% / 1.50×`; lint `9.225 / 4.3% / 1.05×` |
| **R1-2** `v2/` full gate (`19` tests + clippy + lint) | 9,047.416 | Build `58.371 / 0.6% / 1.01×`; **test `8,899.022 / 98.4% / 60.97×`**; clippy `82.913 / 0.9% / 1.01×`; lint `5.832 / 0.06% / 1.00×` |
| **R2-1** Brief + Triage + Memory panel/compress | 4.285 | Brief `0.860 / 20.1%`; triage `1.129 / 26.4%`; panel `0.807 / 18.8%`; compress `0.782 / 18.3%` |
| **R2-2** 10 atomic temp-write + `fsync` + rename cycles | 1,055.221 | **`fsync` `1,051.078 / 99.6% / 254.67×`**; write+rename `4.144 / 0.4% / 1.00×` |

- **Host I/O Profile during Baseline:** 30× 4 KiB `fsync` median **70.751 ms**, p95 **175.198 ms**; loadavg `12.51 / 13.34 / 16.06`; I/O PSI `avg10` = `32.86` some / `28.98` full.
- **Amdahl Implication:** Only `v2` test execution (`60.97×`, dominated by per-write `fsync`), `fsync` durability (`254.67×`), and `onboard` (`15.66×`) have single-phase ceilings >10× inside local CLI runs. End-to-end 10× on Root-active minutes must target dispatch/verification/rework elimination (M1–M3), not micro-optimizing 5 ms CLI parsers.

## 3. Frozen Incumbent False-Green Denominator (Target for M1)

All **3/3** known `REV-W1` self-report/keyword bypasses reproduced on `e060255` with exit `0`:
1. `brief lint` on `"Target 2. Preserve."` → `{"findings":[]}` (exit `0`).
2. `ambition advance` with caller-supplied `repro_cmd: "false"`, all-zero digest → `ESCALATE` to `R1_10x` (exit `0`), while `false` independently exits `1`.
3. `triage` on P0 with `counterexample: "fixture"`, `decision_changed: true` → kept with null location/repro (exit `0`).

## 4. M0-A Outcomes (`b670f95`)

- `scalens-v2 pin verify|run`: enforces manifest v1 schema, rejects symlinks & digest drift before exec, ignores `$PATH`, emits receipt with `sha256`, `wall_ms`, `stdout_sha256`, `stderr_sha256`, and preserves tool exit codes.
- `ambition scan` on Scalens: noisy `126` monoliths (led by 5,151-line `Cargo.lock`) reduced to `99` code-only monoliths (`cli.rs`, `scalens_cycle.rs`, `cycle.rs`); fixture/archive READMEs excluded from `manifest_signals`.
- `onboard` on Scalens: `detected.cargo` fixed from `false` → `true`, listing all 5 nested `Cargo.toml` manifests.
- `v2/` size after M0-A: **3,040 Rust LOC** (max file `347` lines, `22/22` tests, `clippy -D warnings` clean, pinned `fplint v0.2.1` = `чисто`).
