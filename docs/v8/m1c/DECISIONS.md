# M1c continuous perspective camera — review draft

Status: implementation in progress; no review-ready claim.

The 3D rig owns focus, yaw and smoothed logarithmic distance. Camera2D mirrors presentation coordinates. Ground picking uses the actual terrain triangle diagonal; buildings, roofs and water surfaces are outside this ground picker. Camera movement does not call simulation mutators.

Planner D-V5M1C-7 defines Home as the lowest ID among nonempty settlements whose formation anchor is on the map. `home_settlement_id()` is the single replacement point for M2 player ownership. Follow and UI selection never change it. A second Home within 1.5 seconds fits all eligible settlements. People use society membership by AgentId; buildings have no ownership read and their framing footprint is assigned to the nearest eligible formation anchor, with stable ID tie order. This is presentation grouping only.

The effective distance ceiling solves the north-facing ground-span perspective projection for 80% viewport height using map dimensions, pitch easing and vertical FOV. It remains fixed while rotating to avoid zoom pumping. The configured 950 m ceiling remains available for larger maps. Geometry regressions still cover 15–950 m with the map ceiling disabled explicitly. Capture metadata distinguishes requested tile distance from effective distance.

D-V5M1C-7 defers genuine three-settlement readability to M3. Current seed 0 has one camp and 10 people. No entities are fabricated for visual evidence. Synthetic settlement dictionaries are confined to policy unit tests.

Validation pending: current strict/camera/label/smoke batch; clamped-max day/night visuals; 60–90-second video; interleaved before/after performance. Historical baseline used native Metal Forward+, whereas initial candidate images used OpenGL Compatibility. Do not compare those timings or claim native-renderer acceptance from Compatibility captures.

References: /Users/rexxa/work/art-img-data/v5m1c/REFERENCES.md. No external code reused. Tunables use the existing params3d.json loader (the brief's RON wording does not match this view's existing data format).


## Verified checkpoint d2cb7b775 (2026-12-17)

Strict checks passed 99 scripts plus four tool scripts (98 FFI calls). Camera failures=0; all 120 rendered-surface rays pass (maximum error 0.00012396 m), with the original 32 first-wall cases and 2 mm anchor bars retained. Home policy has six checks; map sizing has four, measuring 219.594504 m and 0.800000 viewport height. Label checks pass 17/17. Smoke matched all 4,320 sampled ticks and final digests across both builds in 373 seconds; this is cross-build agreement, not a separate baseline identity run.

Eight native Metal/Forward+ tiles show readable terrain and the real village label at the cap without fog white-out. Requests for 250/950 m are recorded as requested distances; their actual distance is 219.594504 m on this map. The uncut day/night MP4 is 74.866667 seconds, 1920×1080, 30 fps, 2,246 frames. Evidence: `/Users/rexxa/work/v5m1c-data/camera-region-jump-fix-20261217-220031/`.

Visual review found an integer-only map zoom label displaying 0×; the next checkpoint reuses the existing HUD formatter. Night close-up lighting/material artifacts remain outside M1c. Native before/after and live timing are still unmeasured: host load never met the <8 admission condition during the completed capture batch. No review-ready marker is justified yet.
