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

## Owner addendum D-V5M1-18 — 2026-12-18

The owner accepted attempt 4 at 18:14 KST: a 1 px background-aware Style B contour
(1.5 px maximum far width) and dark roof-occluded silhouettes, with parameters in
`assets/3d/params3d.json`. Visible body albedo/lighting is unchanged. The accepted
D17 review scored 91/100 with no white/chalk patches on skin or clothing; interleaved
median frame time changed from 4.9895 to 5.1590 ms (+0.1695 ms).

Step 39 (`mux2_visibility`) is an OWNER-APPROVED EXCEPTION for the M1b and M1c
landings only, deferred to M1e. The preserved attempt passed 9/12 scenes and
115/120 rows; all rows were valid. Failing rows (visible/required pixels):

| Scene | Agent | Pixels |
|---|---:|---:|
| day1_night_one | 7 | 92/140 |
| day1_night_one | 1 | 69/140 |
| day1_night_one | 3 | 129/140 |
| day1_noon_half | 3 | 55/60 |
| day1_noon_one | 3 | 7/140 |

The 7/140 underwater-agent result raises a suspicion that the oracle miscounts
water/fog-covered pixels; this is not a demonstrated measurement bug. Do not
change thresholds, scene times, or the oracle to obtain a passing landing.

**M1e must make step 39 pass at unchanged thresholds or fix a demonstrated oracle measurement bug.**

Run the unchanged Mac fast gate on the committed HEAD and retain every gate.txt.
There is no step-39 known-exception switch in this launcher: allow it to report
the failure, verify every other selected step passes, and run the unchanged
crash detector separately under mux2 if step 39 stops the launcher before it.
Publication is a manual fast-forward only after these checks. For M1c, compare
step-39 rows with M1b: only the same people-contrast failure kind is covered;
new camera-caused failures are not. Record actual gates and remote SHAs in the
external landing markers, without claiming a globally green gate.

Source: `/Users/rexxa/work/art-img-data/v5m1/PROGRESS.md`, D-V5M1-18.
Evidence: `/Users/rexxa/work/v5m1-data/gate-m1b-20261218-d17/`
(`attempt4.patch`, `failed-rows.json`, `visual-verdict.json`, `frame-summary.json`).
