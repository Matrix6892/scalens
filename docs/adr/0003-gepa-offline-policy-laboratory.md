# Use GEPA as a bounded offline policy laboratory

## Context and motivation

The product needs a disciplined way to turn accumulated traces, test failures, and Sol feedback into better policy text without inventing an optimizer from scratch. DSPy would duplicate too much of the intended Rust runtime, while standalone GEPA already supports rich feedback, arbitrary textual policy components, held-out evaluation, and custom model/evaluator boundaries. At the same time, Python must not enter the production path, and a nominally temporary shadow experiment must not become a permanent substitute for an active improvement decision.

## Decision

Worker Orchestration will keep its production runtime, evidence ownership, safety gates, and policy activation in Rust while using a pinned Python standalone GEPA sidecar only as an offline Policy Laboratory. GEPA may propose worker-specific briefing, review, and critic policy candidates from rich run evidence, but it never changes safety invariants, routes live work, calls paid provider APIs directly, or activates its own winner; Sol remains the sole promotion authority.

Every shadow experiment must declare a finite evidence window before it starts, bounded by comparable runs and by time or resource budget. Reaching that boundary forces a terminal Sol decision to promote or reject the candidate; gathering more evidence starts a new versioned experiment rather than leaving a candidate permanently in shadow. Promotion requires frozen holdout evidence beyond observed baseline noise, no invariant regression, and a justified improvement in total efficiency rather than a globally hardcoded request count.

## Expected result

The product reuses a modern optimizer while keeping the live system Rust-owned, subscription-only, and fail-closed. Policy candidates receive a real path to activation or rejection, so the laboratory creates measured operational improvement instead of an endless collection of interesting experiments.

## Consequences

The Rust runtime will own a stable versioned data contract that can feed GEPA through a batch subprocess boundary. GEPA's checkpoints are disposable laboratory artifacts; the canonical evidence, policy versions, hashes, and promotion decisions remain outside Python. DSPy, Opik, and GEPA's agent runtime do not enter the production path.

A Rust reimplementation of the useful GEPA behavior is recorded as a possible future maturity experiment, not an MVP commitment. It becomes justified only when measured sidecar cost or control limits outweigh maintenance risk and a conformance corpus can compare the Rust implementation with a pinned upstream GEPA release. Upstream releases may be detected automatically, but adopting their behavior always requires an explicit reviewed compatibility experiment; code or semantics are never synchronized automatically.
