# Have Sol adjudicate every worker result and peer critique

## Context and motivation

The second cheap Worker can make every result easier for Sol to inspect, but only if its criticism itself receives feedback and improves. Skipping Sol for supposedly low-risk work would weaken final authority and remove the label that distinguishes a useful finding from a hallucinated one. Giving Builder and Critic separate goals would encourage local optimization rather than making the overall system more efficient.

## Decision

Every Builder result receives deterministic checks and criticism from the other cheap Worker, after which Sol reviews both the work and the criticism and remains the sole acceptance authority. The Peer Critic contributes an inexpensive second view but never accepts the work. Sol records which findings were valid, false, or missed and considers both how the Builder could have been briefed better and how the Critic Policy could produce better criticism next time.

Builder and Peer Critic improvement are two outputs of one Aligned Improvement Loop. Both are governed by the same Worker Brief, acceptance criteria, safety invariants, and total-efficiency objective. Their model weights do not change: Sol-governed policies and Candidate Lessons improve, while GEPA may later propose Shadow Policy Candidates from accumulated Adjudication Records subject to the Promotion Gate.

## Expected result

Sol should receive a progressively more accurate and useful first-pass review, reducing the effort required to find real defects without surrendering acceptance authority. Builder briefs and critic behavior improve together, so every role reinforces the same outcome rather than producing more agent activity for its own sake.

## Consequences

Every material result pays for deterministic checks, another cheap-model view,
and Sol adjudication even when the work is ultimately simple. The investment is
justified only if false findings, missed defects, Sol review time, latency, and
total accepted cost are measured. Neither cross-model agreement nor a clean
critic report can bypass objective gates or Sol acceptance.
