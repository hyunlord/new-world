# M1b calendar time and biological age

## Context

Roadmap v5 requires a 120-second colony day and generational turnover within one play session. Legacy rates were authored on a 1,440-minute day; changing tick counts without converting those rates changes daily outcomes. Biological age must remain distinct from the calendar used for seasons and production.

## Decision

Use the configured 10 Hz bridge clock, 1,200 ticks per day, six days per season and four seasons per calendar year. Pause and 1x/2x/4x retain the same fixed simulation step. Convert authored durations and rates through the shared day-scaling rules and rational system cadence.

Store life rules in colony RON. One biological year is one season (7,200 ticks); every age uses this clock. Stages are infant 0–3, child 3–9, apprentice 9–16, adult 16–60 and elder 60+. Apprentices remain authoritative children, with configured work/learning modifiers and no combat; adults may also learn. The UI reads the rule boundary and localizes the apprentice label in English and Korean.

Draw natural mortality once per day with keyed randomness. Convert each biological-year probability to a daily probability with integer sixth-root arithmetic. Keep starvation and other causes separate. Use the configured fertile window, gestation, birth spacing and food/bed multipliers.

Save format 31 refuses older colony saves with a life-clock compatibility message, while preserving supported baseline saves. Report person ages in biological years and birth/calendar buckets in calendar years.

The fast smoke default samples once per simulated day, with three seeds over 60 days and identical per-phase hashes/final digests across build profiles. Keep dense sampling available through SMOKE_EVERY; the warm 90-second ceiling remains unchanged.

## Alternatives considered

- Keeping calendar years as person ages would prevent the requested generational turnover.
- Scaling age alone would leave fertility, mortality, learning and UI on inconsistent clocks.
- Dividing annual mortality by six is not the requested compounded daily probability.
- Silently loading old colony birth ticks would reinterpret ages; explicit refusal provides an unambiguous compatibility boundary.
- Treating dense diagnostic sampling as the smoke workload confounded the comparison with M1a. D-V5M1-11 specifies daily sampling for the gate.

## Consequences

Headless simulation and live bridge pacing require separate verification. Paired day-60 outcomes and the eight-seed 96-day run test the daily conversion and life-clock behavior. The retained p90 results have no extinctions and one natural elder death per seed, but seed4/5 births remain below five; these are not passing acceptance results. The newborn 96-day adulthood contract is distinct from an observed cohort median.

This decision does not claim planner approval, a publication gate or M1b completion. Seed5 housing is assigned to M2 by D-V5M1-4. Publication remains conditional on review and the required gate.

## Date

2026-12-17

## Source

- Owner brief: `/Users/rexxa/work/art-img-data/v5m1/BRIEF_M1.md`, M1b and Rules.
- Planner decisions: `/Users/rexxa/work/art-img-data/v5m1/PROGRESS.md`, D-V5M1-3/4/6/10/11.
- Implementation: `b9df80d43`, `74f8bdc2e`, `fc4b2ef15`, `2d2ff38e2`, `cee943f82`, `345b97d74`, `78815232d`.
- Evidence: `/Users/rexxa/work/v5m1-data/review-m1b.draft.md` and `life-96-p90/summary.json`.
