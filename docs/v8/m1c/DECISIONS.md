# M1c continuous perspective camera — review draft

Status: implementation in progress; no review-ready claim.

The 3D rig owns focus, yaw and smoothed logarithmic distance. Camera2D mirrors presentation coordinates. Ground picking uses the actual terrain triangle diagonal; buildings, roofs and water surfaces are outside this ground picker. Camera movement does not call simulation mutators.

Planner D-V5M1C-7 defines Home as the lowest ID among nonempty settlements whose formation anchor is on the map. `home_settlement_id()` is the single replacement point for M2 player ownership. Follow and UI selection never change it. A second Home within 1.5 seconds fits all eligible settlements. People use society membership by AgentId; buildings have no ownership read and their framing footprint is assigned to the nearest eligible formation anchor, with stable ID tie order. This is presentation grouping only.

The effective distance ceiling solves the north-facing ground-span perspective projection for 80% viewport height using map dimensions, pitch easing and vertical FOV. It remains fixed while rotating to avoid zoom pumping. The configured 950 m ceiling remains available for larger maps. Geometry regressions still cover 15–950 m with the map ceiling disabled explicitly. Capture metadata distinguishes requested tile distance from effective distance.

D-V5M1C-7 defers genuine three-settlement readability to M3. Current seed 0 has one camp and 10 people. No entities are fabricated for visual evidence. Synthetic settlement dictionaries are confined to policy unit tests.

Validation pending: current strict/camera/label/smoke batch; clamped-max day/night visuals; 60–90-second video; interleaved before/after performance. Historical baseline used native Metal Forward+, whereas initial candidate images used OpenGL Compatibility. Do not compare those timings or claim native-renderer acceptance from Compatibility captures.

References: /Users/rexxa/work/art-img-data/v5m1c/REFERENCES.md. No external code reused. Tunables use the existing params3d.json loader (the brief's RON wording does not match this view's existing data format).
