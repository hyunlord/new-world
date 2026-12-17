# M1c continuous perspective camera — review evidence

Status: local implementation and M1c acceptance checks complete; planner review/landing pending.

The 3D rig owns focus, yaw and smoothed logarithmic distance. Camera2D mirrors presentation coordinates. Ground picking uses the actual terrain triangle diagonal; buildings, roofs and water surfaces are outside this ground picker. Camera movement does not call simulation mutators.

Planner D-V5M1C-7 defines Home as the lowest ID among nonempty settlements whose formation anchor is on the map. `home_settlement_id()` is the single replacement point for M2 player ownership. Follow and UI selection never change it. A second Home within 1.5 seconds fits all eligible settlements. People use society membership by AgentId; buildings have no ownership read and their framing footprint is assigned to the nearest eligible formation anchor, with stable ID tie order. This is presentation grouping only.

The effective distance ceiling solves the north-facing ground-span perspective projection for 80% viewport height using map dimensions, pitch easing and vertical FOV. It remains fixed while rotating to avoid zoom pumping. The configured 950 m ceiling remains available for larger maps. Geometry regressions still cover 15–950 m with the map ceiling disabled explicitly. Capture metadata distinguishes requested tile distance from effective distance.

D-V5M1C-7 defers genuine three-settlement readability to M3. Current seed 0 has one camp and 10 people. No entities are fabricated for visual evidence. Synthetic settlement dictionaries are confined to policy unit tests.

Validation completed on 2026-12-18: interleaved before/after performance and unpaused live-path timing (final checkpoint below). Implementation checks, clamped-max visuals and the day/night video passed at the checkpoints below. Historical baseline used native Metal Forward+, whereas initial candidate images used OpenGL Compatibility. Do not compare those timings or claim native-renderer acceptance from Compatibility captures.

References: /Users/rexxa/work/art-img-data/v5m1c/REFERENCES.md. No external code reused. Tunables use the existing params3d.json loader (the brief's RON wording does not match this view's existing data format).


## Verified checkpoint d2cb7b775 (2026-12-17)

Strict checks passed 99 scripts plus four tool scripts (98 FFI calls). Camera failures=0; all 120 rendered-surface rays pass (maximum error 0.00012396 m), with the original 32 first-wall cases and 2 mm anchor bars retained. Home policy has six checks; map sizing has four, measuring 219.594504 m and 0.800000 viewport height. Label checks pass 17/17. Smoke matched all 4,320 sampled ticks and final digests across both builds in 373 seconds; this is cross-build agreement, not a separate baseline identity run.

Eight native Metal/Forward+ tiles show readable terrain and the real village label at the cap without fog white-out. Requests for 250/950 m are recorded as requested distances; their actual distance is 219.594504 m on this map. The uncut day/night MP4 is 74.866667 seconds, 1920×1080, 30 fps, 2,246 frames. Evidence: `/Users/rexxa/work/v5m1c-data/camera-region-jump-fix-20261217-220031/`.

Visual review found an integer-only map zoom label displaying 0×; the next checkpoint reuses the existing HUD formatter. Night close-up lighting/material artifacts remain outside M1c. Native before/after and live timing are still unmeasured: host load never met the <8 admission condition during the completed capture batch. No review-ready marker is justified yet.

## Final capture checkpoint 6b966205a (2026-12-17)

After waiting for mux2, the final batch passed strict 99+5, camera failures=0, labels 17/17 and minimap controls 35/35, including the continuous fractional zoom regression. Reusing the HUD formatter makes the region readout 0.53×. Four final close/max tiles were inspected against the preceding eight-tile checkpoint; camera-scoped visual verdict 92/pass. This does not certify night art quality.

All eight native tiles and the replacement 74.866667-second 1080p/30fps MP4 completed at `/Users/rexxa/work/v5m1c-data/camera-readout-final-20261217-221356/`. Snapshot draw calls at 15/60/effective-max m: noon 564/871/949–953; night 608/957/955–957. These are tile counters, not steady timing measurements. All 50 pressure samples were normal; minimum available disk 420 GiB. `completion-audit.json` records source integrity, tests, tile metadata and ffprobe evidence. No jobs remain from this run. Performance admission remains outstanding; fixed-rate video is not frame-time evidence.

## Native performance checkpoint ed8f71c1e (2026-12-18)

Evidence: `/Users/rexxa/work/v5m1c-data/camera-interleaved-validated-20261217-231358/`. Two old/new pairs then live, all native Metal Forward+ at 1920×1080. Admission load 2.322–2.955; all 175 memory-pressure samples normal; minimum disk 413 GiB. Candidate source and bridge hash restored/verified. All ten 60-second phases have zero frames >33 ms and >50 ms; no thresholds waived.

| Arm | Phase | Median ms | p95 ms | p99 ms | Max ms |
|---|---|---:|---:|---:|---:|
| old-1 | noon | 4.8120 | 10.826 | 10.926 | 21.610 |
| old-1 | night | 4.6990 | 10.134 | 10.185 | 23.786 |
| new-1 | noon | 3.0800 | 11.556 | 12.352 | 24.536 |
| new-1 | night | 3.1365 | 11.344 | 11.660 | 25.522 |
| old-2 | noon | 4.6710 | 10.819 | 10.911 | 15.957 |
| old-2 | night | 4.6785 | 10.132 | 10.181 | 22.135 |
| new-2 | noon | 3.0780 | 11.561 | 12.400 | 20.987 |
| new-2 | night | 3.1210 | 11.300 | 11.602 | 15.926 |
| live | noon | 3.1660 | 11.505 | 11.899 | 27.824 |
| live | night | 3.1840 | 12.215 | 12.859 | 17.672 |

Intervals measure post-draw callbacks, not GPU/presentation latency. Old ladder spans 7.872–125.957 m; candidate spans 15–219.595 m, so these are different camera paths, not an equal-view speedup claim. Candidate tails are higher but remain below the unchanged frame bars. Live ticks advance 240→960 (noon) and 900→1620 (night).

| Arm | Phase | Close draws | Mid draws | Max draws |
|---|---|---:|---:|---:|
| old-1 | noon | 458.0 | 555.0 | 668.0 |
| old-1 | night | 446.0 | 592.0 | 707.0 |
| new-1 | noon | 570.0 | 861.0 | 945.0 |
| new-1 | night | 622.0 | 945.5 | 962.0 |
| old-2 | noon | 458.0 | 555.0 | 668.0 |
| old-2 | night | 446.0 | 592.0 | 707.0 |
| new-2 | noon | 561.0 | 861.0 | 945.0 |
| new-2 | night | 611.0 | 945.5 | 962.0 |
| live | noon | 637.0 | 1009.0 | 967.0 |
| live | night | 628.0 | 959.0 | 973.0 |

Candidate mid distance is the geometric midpoint (~57.39 m); baseline mid is Z3. The requested 950 m is clamped on the present map under D-V5M1C-7. `comparison.json`, `live-analysis.json`, `completion-audit.json`, and `retained-evidence-audit.json` retain the full measurements and checks. Previous geometry/smoke/media hashes were freshly checked; those tests were not rerun. Local review readiness is established; planner review/rebase/landing remain pending.
