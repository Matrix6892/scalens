# Own a thin Rust kernel and keep external systems replaceable

## Context and motivation

Worker Orchestration should benefit from mature work in Hermes, GEPA, Agent Skills tooling, and other agent runtimes instead of rebuilding every resolver, evaluator, or harness mechanism. At the same time, adopting one large external framework as the product would let its update cadence, mutable global state, learning assumptions, or provider model determine live behavior. The user explicitly wants the strongest existing ideas and code assembled into one efficient system, but also wants the production core in Rust, Sol to retain final authority, and individual models, harnesses, and laboratories to remain replaceable as better releases appear.

The thin initial kernel is not intended to become a permanent wrapper around a growing collection of external processes. Once the Worker system is proven, its ability to port, combine, test, and maintain valuable upstream mechanisms can itself demonstrate product maturity. That work is useful only when owning the Rust implementation improves the whole product enough to repay implementation, model-token, review, update-tracking, and long-term maintenance cost. A line-for-line rewrite that changes no product property is not evidence of maturity.

## Decision

Worker Orchestration will use a hybrid architecture with a thin **Live Orchestration Kernel** owned in Rust and replaceable external edges.

The Rust kernel owns the contracts and state that must remain true across every model and harness: Worker identity, the conflict-free Worker Brief, dispatch lifecycle, policy versions, evidence identities, test and critique records, Sol's adjudication, promotion gates, and audit receipts. Sol remains the sole final authority over dispatch conflicts, acceptance, and live policy changes.

Hermes, Pi, Codex, OpenCode, Claude Code, and later harnesses connect through versioned Host Adapters. GEPA and other optimizers remain replaceable offline Policy Laboratories. External components may execute models, expose skills and tools, validate formats, resolve packages, or propose policy candidates, but they may not silently mutate active policy, accept Worker output, or become the canonical evidence store.

Existing Rust libraries may be pinned behind these boundaries when their license, public interface, tests, and failure semantics fit. Every adopted dependency receives conformance tests against Worker Orchestration's own contracts so it can later be upgraded or replaced without changing product semantics.

After the MVP, the project will maintain a **Value-Gated Rust Convergence** track. A candidate may port one upstream mechanism or synthesize complementary mechanisms from several projects when a written comparison predicts enough benefit in correctness, security, reliability, latency, token use, observability, integration simplicity, or strategic control to exceed the complete lifecycle cost. The candidate must identify exact licensed sources, freeze the behavior to preserve, establish differential or parity tests before replacement, define measurable improvements beyond parity, and include an abort and rollback path.

Upstream monitoring creates reviewable update candidates; it never patches the Rust implementation or active policy automatically. Sol decides whether an upstream change affects the behaviors we own, whether the port should absorb it, and whether a new synthesis remains better than returning to the external component. Workers may perform the analysis and implementation, but independent tests, comparison evidence, and Sol acceptance determine success.

## Expected result

The MVP should ship faster by reusing strong source resolution, validation, compatibility, and laboratory mechanisms while keeping the high-value orchestration behavior coherent and auditable. A new Worker model, subscription route, harness, optimizer, or skill manager should normally require an adapter or dependency update rather than a rewrite of evidence, learning, or acceptance logic. External projects can improve quickly without gaining the ability to weaken Sol authority or production invariants.

As evidence accumulates, the product should progressively own only those edge mechanisms where a cohesive Rust implementation is demonstrably better than independent dependencies. Successful convergence means retained upstream parity, additional product-specific quality, lower or justified lifecycle cost, and an update process that notices relevant upstream advances without surrendering live authority.

## Consequences

The project must maintain explicit adapter contracts, pinned dependency versions, license records, and conformance fixtures. Some external products will be used only as references when their runtime overlaps the kernel, their library surface is unstable, or their behavior conflicts with the accepted learning policy. This adds integration work, but makes replacement and independent verification practical rather than aspirational.

Post-MVP convergence adds an upstream inventory, relevance monitoring, port proposals, differential suites, lifecycle-cost records, and periodic retain/replace/retire decisions. It also creates a failure mode in which dogfooding becomes expensive theatre. Therefore Worker throughput, Rust code volume, or the ability to complete a port cannot justify the port by themselves; verified product improvement per total cost remains the gate.
