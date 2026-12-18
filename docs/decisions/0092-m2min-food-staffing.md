# ADR 0092 — Make the standing food order drive available labour

## Context
Food-stock commands recorded days and minimum workers and suppressed autonomous
food planning, but assignment did not consume either parameter. This could leave
an explicitly requested reserve with no executable harvest work.

## Decision
Reuse the existing physical FoodSummary and expiration-aware lean_unmet forecast
at the requested horizon, independent of steward enablement and winter. Count
reachable fresh edible lots, including carried food; do not count promised output
as already stored food or apply the autonomous one-day pre-storehouse cap.

Below target, reuse the existing bounded edible-plant selection and harvest
designations. Match open marks to individual available workers, then supply local
marks to uncovered workers through the existing spatial index; unrelated expedition
marks do not consume this budget. Give available, hauling-enabled workers a food minimum round before
ordinary competing work. The minimum is a floor, not a maximum: after it is met,
ordinary food-deficit preference may admit more workers. Count existing and
same-pass pending edible harvest jobs. Existing needs, commitments, feasibility,
knowledge, reservations and will admission remain authoritative.

Specific expedition ownership wins over the broad food order. Food ownership
covers designated raw-edible harvest jobs; undesignated plants remain available
to personal hunger acquisition. Reuse held decisions, active will review and work
speed rather than introducing another assignment or consent subsystem.

## Alternatives considered
- Change only winter reserve policy: rejected; it does not represent an all-season
  target or a minimum staffing floor.
- Treat the minimum as a worker cap: rejected; food shortages may need more labour.
- Claim every edible plant: rejected; that would block personal hunger gathering.
- Add another persisted job queue: rejected; real jobs and pending offers suffice.

## Consequences
This slice staffs raw-edible harvest. Cooking and hunting retain their existing
assignment; the order does not build missing food infrastructure. A shortage with
no feasible harvest remains unfulfilled. No saved fields or dependencies are added.
Reaching the target stops forced staffing and new marks; already designated work
can finish through ordinary rounds, so the target is not a strict stock cap.
Playable UI, explicit unavailable statuses, refusal effects, actual remedies,
return travel, 30-person evidence, video, performance and final gate remain pending.

## Date
2026-12-18

## Source
M2-MIN brief sections 2.2–2.3; ADR 0089–0091; runtime/jobs/assign.rs;
runtime/jobs/player_orders.rs; runtime/steward/food.rs.
