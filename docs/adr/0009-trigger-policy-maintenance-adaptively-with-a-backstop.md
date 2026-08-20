# Trigger policy maintenance adaptively with a mandatory backstop

## Context and motivation

Learning evidence accumulates continuously, so the system needs recurring compaction, grouping, and hygiene. Running a full audit after every fixed number of worker runs would be easy to explain but could spend expensive reasoning on batches with no actionable signal. Triggering only when an optimizer predicts value would be cheaper in the short term but could postpone maintenance indefinitely, allowing evidence debt, stale lessons, or incorrect grouping to accumulate. The intended outcome is useful maintenance rather than compliance with a schedule.

## Decision

Policy Maintenance Reviews use a bounded adaptive trigger. A cheap preflight tracks unreviewed comparable evidence, recurring or contradictory outcomes, Builder and Peer Critic regressions, policy conflicts, pending Task Family Proposals, model identity changes, and compaction debt. Sufficient signal may start a review before the ordinary interval.

A mandatory backstop limits both the number of relevant unreviewed runs and the elapsed time since the last full review. Reaching either limit starts a full review that the preflight cannot defer again. The exact thresholds belong to a versioned Sol-owned maintenance policy rather than the immutable orchestration kernel; initial MVP values will be calibrated from observed workload instead of treated as universal constants.

Every review records its total cost and verified yield, including accepted policy or family changes, retired stale guidance, useful compaction, detected regressions, and no-op outcomes. Repeated low-yield reviews may widen the ordinary interval within the backstop. Missed patterns, growing debt, or high-yield reviews may shorten it. Sol approves every threshold change that affects live behavior.

## Expected result

Maintenance cost should follow the amount and importance of useful accumulated evidence rather than a ceremonial cadence. Emerging problems can trigger early attention, quiet periods consume less expensive reasoning, and the mandatory backstop prevents temporary deferral from becoming permanent neglect. Measuring yield should also make the maintenance process itself improve over time.

## Consequences

The scheduler needs transparent signals, versioned thresholds, and a durable record of why each review ran or was deferred. A full review may occasionally produce no changes when the backstop fires; that is the deliberate price of guaranteeing eventual inspection. Changing the worker model or another comparability boundary may force an early review even when the ordinary evidence volume is low.
