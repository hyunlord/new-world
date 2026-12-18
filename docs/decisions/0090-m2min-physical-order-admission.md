# ADR 0090 — Admit player work through existing physical jobs

## Context
Persisted M2 orders must constrain the existing assignment paths rather than merely
present parameters. Selection may stage multiple jobs before inserting components,
and autonomous hunger can create harvest jobs outside JobAssignSystem.

## Decision
Derive per-pass counts from existing jobs and increment for every pending offer.
Apply build priority before distance within the existing Build round; keep survival
and personal work priorities. Filter capped extraction targets during spatial selection.
Evaluate held will only after normal feasibility/needs admission and before reservations.
Store decisions in the existing format32 tail; unchanged inputs do not reevaluate W.

Use the held speed as integer work units derived from the saved job clock. Apply it
only to Working progression, including space and ordinary construction, never walking.
Combine rusty knowledge and will rates before integer quantization for owned construction;
independent tick pulses correlate and can erase the intended delay penalty.
A player-owned construction site requires an admitted job. Autonomous hunger selection
leaves player-owned plants to the normal order admission path.

Zone expiry/stock return uses physical inventory and normal cancellation. Remove only
owned marks; retain claimed family ownership. CancelArea relinquishes cancelled tiles
so a subsequent order or ordinary designation cannot inherit the old cap/deadline.
No new saved fields, dependencies, task queues or systems are introduced.

## Alternatives considered
- Save another assignment counter or speed accumulator: rejected; existing jobs and clocks
  provide deterministic authority across save/load.
- Apply will only to initial duration: rejected; that misses construction progression.
- Let autonomous harvest bypass W: rejected; it would reserve player work without consent.

## Consequences
This is an intended player-order behavior change, not a baseline identity claim.
Food staffing, active-job input refresh/interrupt status, public refusal witnesses,
physical remedies, return-to-home travel, order history presentation, localization,
owner video, full replay and performance acceptance remain later work. Terminal zones
leave the active order map; the existing command log retains issued intent.
No final gate or playable milestone is claimed here.

## Date
2026-12-18

## Source
Owner M2-MIN brief sections 2.2–2.4; ADR 0088–0089; runtime/jobs/player_orders.rs,
runtime/jobs/obedience.rs and focused assignment/obedience regression tests.
