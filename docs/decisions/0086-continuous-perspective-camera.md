# ADR 0086 — One continuous perspective camera owner

## Date

2026-12-17. Status: implemented locally in v8/v5-m1c; performance accepted 2026-12-18; planner review/landing pending.

## Context

The Camera2D zoom ladder formerly drove the 3D view. M1c requires continuous close-to-region movement with stable cursor picking and existing selection/UI compatibility. Current worlds have one camp and no player-ownership identity.

## Decision

The 3D rig owns focus, yaw and logarithmic distance; Camera2D mirrors its presentation coordinates. Existing input, selection and capture entry points request rig operations. Keep one perspective camera, ease pitch and fog by log distance, and retain tuning in the existing params3d JSON loader. Ground picking follows the actual terrain triangle diagonal while default height sampling for placement stays bilinear.

Planner D-V5M1C-7 selects the lowest nonempty on-map settlement ID for the first Home, and all eligible settlements for a second Home within 1.5 seconds. `home_settlement_id()` is the M2 ownership replacement point. The map-dependent maximum fits about 80% of viewport height; 950 m remains the larger-map ceiling. Three-settlement readability is deferred to M3.

## Alternatives considered

- Keeping both cameras authoritative would retain conflicting zoom/pan ownership.
- A projection or scene switch would interrupt continuous movement.
- Bilinear-only ray picking disagrees with the rendered triangles; the preserved regression measured up to 1 m error.
- Adding a RON parser or bridge ownership field would widen this presentation-only milestone.

## Consequences

Legacy shortcuts still map onto distances, with small-map clamping. Ground picking excludes water and roofs. Follow does not redefine Home. Native interleaved and live frame measurements must pass before review readiness; offline movie frames are not performance evidence. No external code, dependencies, simulation or localization changes.

## Source

M1c brief and planner D-V5M1C-7 in `/Users/rexxa/work/art-img-data/v5m1c/`; implementation and verified checkpoint evidence in [M1c decisions](../v8/m1c/DECISIONS.md). The references file there records primary sources and licences.
