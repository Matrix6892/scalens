---
name: rtk-evidence
description: Compress noisy Rust cargo test output with pinned RTK while preserving cell-local raw recovery and an unchanged external gate. Do not use for other command classes, source reading, security decisions, or as a sandbox.
---

# RTK evidence

Use RTK only for the promoted filter class: noisy `cargo test` output.

1. Require `rtk 0.45.0`; if identity is unknown, use the raw command.
2. Set `RTK_TELEMETRY_DISABLED=1` and `RTK_TEE_DIR` to `.rtk-raw` inside the
   current Execution Cell.
3. Use `rtk cargo test`. Raw `cargo build`, npm and other RTK filters remain
   unpromoted until two comparable accepted A/B trials support each class.
   Do not run `rtk init` or install global hooks.
4. Check the exit code. If compressed failure output omits a needed detail,
   read the reported cell-local raw log or rerun the raw command once. Never
   infer a missing assertion.
5. Run the Work Packet's immutable external gate on raw, unfiltered output.

RTK is a compression adapter, not the source of truth, a filesystem reader, a
sandbox, or permission enforcement. Skip it when output is already short or
when filtering costs an extra recovery step without saving context.

The promotion receipt expires when the Harness commit, Node runtime, nono or
RTK binary, model, reasoning level, sandbox profile, or filter behavior changes.
Use raw output until the same-class A/B protocol is green again.
