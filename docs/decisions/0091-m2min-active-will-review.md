# ADR 0091 — Recheck will while ordered work is active

## Context
The admission evaluator did not run for people already holding a Job. Changes in
fatigue, mood or task-site danger therefore left their initial decision and speed
in effect indefinitely. JobAssignSystem excludes those people from new offers.

## Decision
Before new offers, review active ordered jobs in AgentId order at the persisted
held_until deadline and subsequent authored review_ticks boundaries. The 10-tick
cadence coalesces ordinary changes instead of evaluating every tick. Reuse the
same adapter/evaluator as admission; unchanged inputs do not reevaluate. Resolve
risk at the physical job stage target, including delivery destination after pickup.
A renewed acceptance starts the existing 100-tick hold. A continuing delay retains ready_at.
Derive scheduling from saved decision clocks, without another saved queue or cache.

If the new decision cannot work, use normal cancellation to release reservations
and place carried items through the existing ledger-aware path. Later feasible
offers can resume work after actual recovery or delay expiry. Workers with due needs, combat or an already interrupted job
state skip will review. Flight and critical need systems retain their existing interruption
paths; W does not create or overwrite survival states. This pass does not add
pre-filter status or refusal effects.

## Alternatives considered
- Leave accepted speed fixed for the job: rejected; long jobs never react to inputs.
- Evaluate all workers every tick: rejected; unnecessary work and unstable decisions.
- Persist another timer/cache: rejected; existing held clocks reproduce scheduling.

## Consequences
Ordinary changes after a hold have up to 9 ticks of review latency. This is a
bounded runtime checkpoint, not a complete event notification system. Performance
at 30 people remains unmeasured. No system, save layout or dependency is added.
Food staffing, on-hold/impossible presentation, witness effects, physical remedies,
return travel, bridge/UI/locales and playable acceptance are still outstanding.
Tests exercise real assignment cancellation/component recovery, continued delay after save,
byte-identical save state, and a data-only review-cadence change.

## Date
2026-12-18

## Source
M2-MIN brief section 2.3; ADR 0088–0090; runtime/jobs/obedience.rs;
colony/obedience/decision.rs; sim-test/tests/chieftain_assignment.rs.
