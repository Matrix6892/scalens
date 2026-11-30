# Neon–Astra/Sol dispatch and acceptance

Neon Root owns the consumer decision, private oracle, writer assignments,
integration, and verdict. Astra or Sol owns a bounded result. Sol ↔ Astra
is same-lab adversarial QA. Neon supplies cross-lab oversight of OpenAI
results and verifies the deterministic evidence. Neon exploration remains
advisory. Work follows current authorization and the project SOP.

## Anti-Spiral Author Contract

Freeze these fields and lint the exact brief with `scalens-v2 brief lint`
when the v2 runtime is available.

- One consumer outcome and the decision it changes. Pin source, inputs, tool,
  config and lockfile where material. Name the incumbent, measurement unit,
  comparison conditions, and a cheap smoke test of the actual consumer.
- A two-sided corridor `[floor, ceiling]`. The floor names required behavior,
  quality and evidence. The ceiling bounds paths, scope, and full effort.
  Give an explicit word cap and step cap. Default hypothesis report cap is
  120 words, with the command and pinned evidence linked.
- One writer per mutable resource, isolated writable paths and output,
  and a verified lease for shared state. Name dependencies, fallback actions
  already authorized, resource limits and recovery. If a pinned input changes,
  start a new version and invalidate dependent evidence.
- At a blocker, stop the affected path. Report the exact component, error and
  next discriminating check, and finish independent work. For a timeout,
  inspect the original ID and actual state before retrying. Retry only with
  known idempotency or confirmed non-execution. For a frozen artifact, prepare
  and verify a minimal versioned delta for any required re-approval.

## Reverse-Brief Economic Rule

R0 and R1 use zero extra turns. The Worker includes these three lines in its
normal response or kickoff and proceeds within the brief.

1. Consumer outcome and pinned input.
2. Expected pass and failure plus the command that distinguishes them.
3. Write boundary, budget and stop condition.

Use a separate pre-execution turn only when
`P(catch) * rework_cost > turn_cost`. For example, when rework costs twenty
turn-equivalents the threshold is above 5%. Estimate this for R2 money,
irreversible effects or multi-writer boundaries. Use one or two distinguishing
cases to correct misunderstandings before release of authorized execution.

## Expectation-First Oracle and Neon Paranoia Triage

1. Before reading the artifact or summary, derive expected output from the
   original requirement. On the pinned result run the real consumer and a
   material failure case. Record expected vs observed, command and version.
2. For each suspected finding ask **“Which decision changes?”** Reproduce
   before fixing. Merge findings that share a root cause. Rank confirmed issues
   by impact and evidence rather than by the number of observations.
3. After two confirmed findings, require positive expected value for further
   discretionary investigation. Compare expected avoided harm or rework with
   verification cost. Never spend 99% of effort on 0.1% of value. Run every
   mandatory acceptance check regardless of the discretionary cutoff.
4. Root issues `accept`, `bounded rework`, or `cannot verify`. Give an exact
   defect and fix boundary or name the missing access or evidence. Distinguish
   prepared, tested, verified and accepted. Record a confirmed recurring class
   via the [failure playbook](failure-classes.md).

## Codex verification phrasing

Use literal terms for authorized QA, such as “independent QA,” “false
negative,” or “missed diagnostic.” Describe the actual action, target and
scope accurately. Record any safety refusal and stop the affected route.
