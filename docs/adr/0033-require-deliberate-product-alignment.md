# Require deliberate Product Alignment before technical planning

## Context and motivation

An LLM can produce a plausible product description much faster than a user can
understand its consequences. This is most dangerous when the user is an expert
in the product domain but not in one affected technical or operational area.
A polite paraphrase followed by “does that sound right?” makes agreement cheap
without proving that the user and agent distinguish the intended product from
a plausible adjacent one. The user named this accumulated gap **understanding
debt** and explicitly asked for protection against sycophancy and accidental
approval.

The Product Owner later made a second failure mode explicit: an LLM's breadth
can bombard a narrower-domain user with decision-bearing terms. The user may
not know which term changes the product, may not ask for translation, and may
answer “yes” to authoritative prose without recognizing its consequence.
Plain language therefore cannot be an opt-in presentation preference; it is
part of the acceptance boundary. This refinement is preserved as
[Intent Amendment 0001](../product/worker-orchestration-intent-amendment-0001-plain-language-decisions.md).

The Bureau principle “the executor understands the task” provides the base:
the professional writes what useful result they intend to create, how they
propose to create it and why the full path can work, then asks the client to
find what is missing. For a fast, persuasive LLM, written restatement or a
closed “did I understand correctly?” question is not sufficient evidence of
deliberate recognition.

## Decision

Every material new product intent passes a versioned Product Alignment before
technical planning. The minimum Product Intent Snapshot contains a Golden
Sentence and Sol-authored Intent Demonstration: customer/user and useful
outcome; proposed actions and non-actions; a plausible end-to-end operation or
distribution chain; representative scenarios, states, modes and exceptions;
observable done; scope/anti-goals; material projection conflicts; decision
authority; and open Understanding Debt. It lives inside the planning artifact
family rather than becoming another service or conversation transcript.

Alignment closes through a **Comprehension Handshake**. After presenting its
own concrete proposal, Sol asks an open question such as “What did I miss or
misrepresent?” and exposes one consequential boundary or disconfirming
interpretation. The Product Owner must correct, select or explicitly leave it
unknown. Generic assent, praise, emoji, silence or continued conversation does
not create an acceptance receipt. For a small reversible step, the first
observable artifact may carry the contrast, but only the Product Owner's
contentful response to that artifact closes the handshake. An accepted unknown
records the consequence if wrong and the owner of the next evidence; generic
assent cannot create it. No literal question count or three-confirmation ritual
is required.

The first acceptance surface for every consequential choice is a
plain-language **Decision Card**: useful outcome; what will and will not happen;
the one current choice; Sol's recommendation and reason; consequence if wrong;
and the cheapest next evidence. Technical detail remains available as a
secondary view. A decision-bearing unfamiliar term creates **Terminology
Debt** until it is translated into observable behavior, cost, constraint or
scenario, or shown not to affect the current choice.

The handshake proves recognition of a scenario or consequence, not recall of
vocabulary. A correction, scenario/boundary choice, consequence prioritization,
deliberate accepted unknown, or response after observing a reversible artifact
may create the external receipt. Generic assent after jargon may not. Sol uses
the cheapest sufficient evidence ladder—explanation, contrast, reversible
artifact, post-observation confirmation, then a separate stop before a
difficult-to-reverse effect—without requiring every rung for every task. Rust
may enforce artifact fields, states and receipt linkage; Sol remains
responsible for whether the wording is genuinely understandable in the user's
language.

The accepted artifact refers to a receipt outside its own digest. That receipt
records Product Owner identity, time, the presented disconfirmation, the
contentful correction/selection/accepted-unknown action and affected scenarios.
Before the runtime journal exists, the durable task transcript is the authority
and the planning document may only quote its provenance; the document cannot
issue acceptance to itself.

Open Understanding Debt blocks planning only when it can change current
product outcome, acceptance, authority, safety or a difficult-to-reverse
effect. Unrelated future uncertainty stays visible without blocking the current
scope. Sol cannot accept its own Product Alignment.

## Expected result

Fewer runs should reach implementation with a materially wrong product model.
Users should recognize the intended product through useful outcome, concrete
behavior, non-behavior, plausibility and consequences without having to
understand every technical detail or reread a long LLM answer. Simple work
should remain lightweight, while high-impact ambiguity becomes visible before
code gives it inertia.

Decision-bearing jargon should be translated before planning, fewer late
reversals should trace to misunderstood terminology, and nontechnical users
should be able to choose the intended scenario without being tested on the
technical vocabulary. Technical users retain access to the full detail.

## Consequences

Some work will deliberately pause before technical planning. This is useful
friction only while a material boundary remains unresolved; alignment length,
question count and quick approval rate are not success metrics. The product
must measure downstream intent mismatch and correction, not reward ceremony.

Sol incurs translation and sometimes prototype/preview cost, and may create a
false blocker by misjudging familiar language. To control that cost, only terms
that affect the current decision are governed, and the evidence ladder stops at
the cheapest sufficient rung. Neither term counts nor a fixed number of
confirmations is a quality target.

The accepted Product Alignment is immutable and digest-bound. Later material
goal changes follow ADR-0035 rather than silently editing history.
