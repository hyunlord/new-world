## v5 M2-MIN — explain expedition prerequisites (2026-12-19)
### Added
- Per-order, per-resident path and practitioner-knowledge explanations before a will decision, selectable in the Korean/English order panel and shown on the person card without W or refusal.
### Changed
- Reuse scheduler target prerequisites; a potentially feasible alternative suppresses an impossible explanation. Tools remain optional where the scheduler permits bare-handed work. Build/food prerequisites, broader reassignment and natural-play/final acceptance remain outstanding.

## v5 M2-MIN — explain waits before order assignment (2026-12-19)
### Added
- A separate read-only resident-holds list explains food, water, sleep, combat and competing commitments before a person has an order decision. Korean/English order-panel rows select the exact resident, and the person card shows the observed hold without W or a fabricated response.
### Changed
- Reuse the scheduler's live-order and need predicates, excluding already represented decisions/returns and non-apprentice children. No saved field, command, runtime system or dependency; broad impossible-task reasons and final natural-play acceptance remain outstanding.

## v5 M2-MIN — named expedition replacement (2026-12-19)
### Added
- Recorded work-zone replacement selects a feasible resident for one concrete resource task using the shared will evaluator. Optional saved intent retains the source's order-specific exemption while the replacement follows ordinary assignment, needs, reservations and movement.
- Korean/English person-card action names the chosen resident. Historical source decisions remain visible, but no longer count as current responses or map badges. Stale choices reject rather than silently selecting someone else.
### Changed
- Reuse existing task inputs and assignment checks; no new dependency or runtime system. Build/food replacement, pre-decision impossible reasons and natural-play/final acceptance remain pending.

## v5 M2-MIN — real expedition escorts (2026-12-19)
### Added
- Overlapping order icons merge into per-state count badges in screen space and separate again on zoom-in; mixed population counters remain readable.
- Recorded two-defender escort remedy reuses draft movement and combat. Two free armed adults rendezvous at an owned, unreserved work-zone target before its risk discount becomes real; task changes, needs, death and manual orders retain physical authority.
- Optional saved defender ownership, pure bridge eligibility and Korean/English person-card action. Existing refusal history and delay clocks survive a failed rendezvous; lost protection or increased effective danger interrupts accepted work. Automatic return to the guard post clears outgoing attacks while preserving incoming fights.
### Changed
- Legacy colony refusal messages retain the historical life-clock format 31 after later save-format bumps; genuine legacy fixtures and the always-run refusal regression cover the diagnostic.
- No new system or dependency. Work-zone-only, already-armed/idle defender eligibility is explicit; natural owner-session and final acceptance remain pending.

## v5 M2-MIN — reject remedies after expedition stock completion (2026-12-19)
### Changed
- Rest-first and extra-ration admission share the physical-stock/deadline predicate used by expedition retirement. A completed stock target rejects rest immediately, even before the next assignment tick removes its order record.
- Reuse existing inventory accounting and UI eligibility; no new state, command, dependency or localization. Regression covers rejected commands, retained fatigue/W and byte-identical save/replay at the terminal boundary.

## v5 M2-MIN — threat holds in retained order decisions (2026-12-19)
### Changed
- Existing flight and draft components explain current order holds as combat and commitment, ahead of queued rest and independently of saved W. Reuse existing reason keys; no new localization, state, commands or dependencies.

## v5 M2-MIN — visible expedition returns (2026-12-19)
### Added
- The order panel, person card and map retain a localized return destination after expedition retirement, reading the existing saved return component. Current survival/commitment pauses take precedence over historical will bands; arrival removes the display. No new commands, saved state, dependencies or simulation policy.

## v5 M2-MIN — reachable expedition return fallback (2026-12-19)
### Changed
- An expedition whose home becomes unreachable retries the existing deterministic camp selection before releasing its work hold. All real hearth buildings are eligible fallback destinations; membership and distance ordering stay authoritative.
- Reuse existing navigation for blocked-path detours and preserve survival/draft/current-job priorities. No new dependency, system, saved field or Locale key; return UI and final acceptance remain pending.

## v5 M2-MIN — map order feedback and staffing summaries (2026-12-19)
### Added
- Read-only overhead order badges and localized, short-lived refusal bubbles in the existing 3D label layer. Current need holds override stored bands; finished orders and completed acceptance do not leave stale badges.
- Per-order staffing and recorded decision counts, with current holds counted separately and the dominant refusal term. Requested, minimum and maximum workers remain distinct from actual assigned workers.
- Existing windowed harness covers map identity joins, lifecycle, real saved refusal, Korean/English summaries and bubble expiry. Controlled fixture evidence is not natural-play acceptance.
### Changed
- Reuse SimReads, the existing label renderer, Locale and decision data; no new dependency, bridge API, simulation policy or saved state. Final natural-play/replay/performance/gate acceptance remains pending.

## v5 M2-MIN — completed expedition returns and readable order reasons (2026-12-19)
### Added
- Optional saved participation records actual zone Job assignment, so workers whose gathering already finished still return when the expedition ends. Never-assigned petitioners are excluded.
- Log-only safe-order check for the existing 30-founder cohort: risk0, Accept30, W72.5; separate cloned-world candidate admissions avoid reservation censoring (not natural gameplay).
### Changed
- Reuse physical return/navigation and preserve unrelated current work and survival actions; track only live order IDs. No new system, dependency or UI keys.
- D-M2-3: integer display for W, signed terms and remedy forecasts; the person Reason follows the actual order band/strongest displayed negative term or current hold, using readable disabled text. Stored bands and precise simulation scores are unchanged.
- Historical saves cannot reconstruct already-completed participation; their active jobs retain the existing retirement fallback. Escorts, replacement, full prefilters, return UI and final owner-session evidence remain outstanding.

## v5 M2-MIN — physical extra-ration remedy (2026-12-19)
### Added
- Recorded one-meal-per-person-per-order grant, paid through ordinary food consumption at the person's tile or from their own carry. The authored reward feeds real work admission; duplicate or stale grants reject.
- Optional named ration entitlement preserves existing format32 layouts. Person-card actions expose physical availability and localized cost/receipt (ko/en).
### Changed
- Reuse meal ledger, W evaluation and existing remedy controls; no new dependency or food system. Remote meal delivery, escorts/reassignment, remaining prefilters/return membership and final owner-session acceptance remain outstanding.

## v5 M2-MIN — active expedition workers return home (2026-12-19)
### Added
- Ended expeditions send active job holders home through existing navigation and normal movement cadence. Optional named `OrderReturn` persists the trip; untouched saves omit its codec.
### Changed
- Preserve survival/draft/flight/combat; defer new jobs, teaching, non-emergency harvesting and leisure until arrival. Missing/unreachable homes release the hold.
- Reuse cancellation, accounting and A*; no new dependency, system or Locale key. Earlier workers without a remaining Job are not recalled. Remedies, full prefilters, owner replay/performance/video and final gate remain outstanding.

## v5 M2-MIN — idle need holds and expedition interruption safety (2026-12-19)
### Changed
- Reuse the job-admission need predicate to explain food, water and sleep holds before an idle/leisure resident changes state; retain historical W separately and keep existing thresholds and availability guards.
- Expedition retirement releases job reservations/cargo without resetting an intervening survival action or its destination. Job-owned actions still cancel normally.
- No save fields, dependencies or locale keys added. Undecided-person/impossible-task explanations, physical return travel and remaining remedies/final acceptance are still outstanding.

## v5 M2-MIN — REVIEW-2 decision evidence (2026-12-19)
### Added
- Controlled 30-resident scenario exporting actual job-admission decisions, generated temperament inputs and a loadable UI fixture; comparison data is explicitly distinct from natural colony play.
- Rest-first acceptance compares predicted and resumed bands, retaining both W values as required by PLANNER D-M2-2; live UI captures exercise the same comparison.
### Changed
- Existing scene checks optionally hold rendered frames for a short review clip. Physical escorts/rations/reassignment, full prefilters/return travel and final owner-session replay/performance/gate remain outstanding.

## v5 M2-MIN — current on-hold reasons (2026-12-19)
### Added
- Read-only order/person hold reasons from current needs and commitments, localized in Korean and English separately from the saved will band.
### Changed
- A held person's current reason leads the card; historical W remains visible and the will-delay countdown is hidden until the hold clears. No simulation policy, save layout or dependency change.
- Partial checkpoint: residents without an existing decision, impossible-task explanations, actual escorts/rations/reassignment, expedition return and REVIEW-2/final acceptance remain outstanding.

## v5 M2-MIN — rest-first player action (2026-12-19)
### Added
- Recorded rest-first request, real sleep recovery through existing needs, and authoritative pending/availability on the person card (ko/en).
- Optional named ECS rest state preserves existing save32 tail and format31 migration; rest commands use the ordinary replay log. Tests cover eligibility, no instant fatigue change, real recovery, save/hash and replay.
### Changed
- Excuse resting residents from ordinary work; retain urgent needs and recompute actual will after recovery. Forecasts explicitly assume unchanged other inputs.
- Partial checkpoint: escorts/rations/reassignment, full prefilters, expedition return, 30-person actual-order table/clip, owner session replay/performance and final gate remain outstanding. No final playable acceptance claim.

## v5 M2-MIN — new-colony mode selection (2026-12-19)

### Added

- Settings entry for a new colony with a seed and default-on chieftain mode; the autonomous alternative uses the existing recorded mode command after world reset; default chieftain starts avoid a redundant rejected no-op.
- Korean/English replacement warning and cancellation before resetting the current colony. The selection is local to the new-colony flow, not a saved-world preference.

### Changed

- Reuse SimReads and the existing settings UI; no Rust state, save format, dependencies or simulation systems added. Actual remedies and the REVIEW-2/final playable evidence remain outstanding.

## v5 M2-MIN — visible order controls (2026-12-19)

### Added

- Chieftain order bridge and Korean/English UI for recorded mode, food-stock, template-build and resource-zone commands; reuse the existing placement and rectangle-selection tools.
- Active order and resident will views expose stored bands, exact signed terms and delay/hold deadlines. Remedy counterfactuals are previews only until physical fulfillment is implemented.

### Changed

- Keep presentation on the SimReads boundary and append the UI decision to ADR 0088. No new dependency or simulation subsystem.
- Partial checkpoint: physical remedies, complete pre-filter/progress presentation, expedition return movement, 30-person evidence, review clip, owner-session replay/performance and final gate remain outstanding.

## v5 M2-MIN — public refusal consequences (2026-12-19)

### Added

- Entering refusal emits one `OrderRefused` chronicle event with the actual W and witness count; the existing village feed/toast renders `M2_ORDER_REFUSED` in Korean and English (ADR 0093).
- Witnesses within eight Chebyshev tiles gain 50 permille discontent through existing Mood. Saved decisions suppress repeat effects, including changed inputs that stay in Refuse and save/load reoffers; recovery followed by refusal emits anew.

### Changed

- Reuse existing age/base mood initialization before early social events, before the first hourly mood pass. No new persisted fields, runtime system or dependency.
- Partial checkpoint: pre-filter presentation, actual remedies, return travel, order/person UI, 30-person evidence, owner video/replay/performance and final gate remain outstanding. No visual or playable milestone claim.

## v5 M2-MIN — standing food target staffing (2026-12-18)

### Added

- Food-stock orders drive expiration-aware reserve checks and bounded edible harvest work, independently of autonomous stewardship. Available workers fill the requested minimum through ordinary feasibility and will admission; the minimum does not cap later food work (ADR 0092).
- Specific expedition ownership remains authoritative, while undesignated plants remain available for personal hunger gathering. Existing and same-pass pending harvest jobs count toward staffing.

### Changed

- Reuse physical food forecasts, harvest designations, reservations and held decisions; no new dependency or save field.
- Partial checkpoint: cooking/hunting keep existing assignment; pre-filter presentation, public refusal effects, actual remedies, return travel, UI/en+ko, 30-person evidence, owner video/replay/performance and final gate remain outstanding.

## v5 M2-MIN — refresh will during active work (2026-12-18)

### Added

- Active ordered jobs review real will inputs at the saved acceptance deadline, then at an authored 10-tick cadence. Unchanged inputs do not evaluate again; acceptance still holds for 100 ticks and a delayed worker keeps the original deadline.
- A newly blocked decision releases the job, reservations and carried cargo through existing cancellation. Tests cover hold expiry, component recovery/reassignment, delay continuity, data-only cadence and byte-identical save continuation (ADR 0091).

### Changed

- Reuse the held decision clocks, evaluator and cancellation path; no new saved state, runtime system or dependency.
- Partial checkpoint: food staffing, explicit pre-filter status, public refusal effects, actual remedies, return travel, UI/en+ko, owner video/replay/performance and final gate remain outstanding. Ordinary active input changes are coalesced for up to 9 ticks after a hold; existing survival/flight interruption paths remain authoritative.

## v5 M2-MIN — physical assignment and held will (2026-12-18)

### Added

- Build order priority and worker caps, and resource-zone caps, count real jobs plus same-pass pending offers. Zone deadlines/physical stock targets release work through existing cancellation and ledgers.
- Feasible build/zone offers now use saved will decisions before reserving work. Delay deadlines survive reoffers and saves; petitions/refusals take no reservations. Cached speed scales actual extraction and construction work with a deterministic integer phase from the existing job clock.
- Regression coverage for real assignment, physical chopping, save/load decisions, cancellation ownership and autonomous harvest admission boundaries (ADR 0090).

### Changed

- Reuse existing job, designation, cancellation and command infrastructure; no new component, save layout, dependency or parallel task queue.
- Partial checkpoint: food staffing, active-job input refresh, public refusal effects, actual remedies, explicit expedition return travel, UI/en+ko, video/replay/performance acceptance and final gate remain outstanding.

## v5 M2-MIN — persisted orders and player ownership (2026-12-18)

### Added

- Replayable build, food-stock and resource-zone commands reuse existing sites and designations. New colonies enable chieftain mode; a recorded mode command restores autonomous stewardship.
- Format32 appends order ownership, parameters and held decisions; genuine format31 saves default to autonomous mode with empty orders. Chieftain state participates in colony hashes.
- Resident-to-will adapter reads existing HA, sleep fatigue, neutral-relative mood and skill level; task danger uses nearby predator state and species sight data.

### Changed

- Steward planning, daily layout growth and fallback gathering respect player-owned families; existing projects and recorded replay remain intact (ADR 0089).
- Integration checkpoint only: worker limits, food assignment, expiry/return, W admission, actual remedies, UI/localization and playable video remain outstanding.

## v5 M2-MIN — will calculation foundation (2026-12-18)

### Added

- Pure, data-driven integer will model with signed explanations, band/speed/delay evaluation, assignment-local decision holds and shared remedy counterfactuals (`sim-core::colony::obedience`, ADR 0088).
- Formula, exact-edge, malformed-data, delay/hold, serialization and remedy consistency regression tests. This library is not yet connected to live orders, UI or save32.

## v5 M2-MIN — landing gate (2026-12-18)

### Added

- `tools/v8/gate_lite.sh`: sequential fail-fast MacBook/mux2 gate with per-step timings; preserves FAST release skips, daily sampled smoke, unchanged 8-seed crash detector and required Godot checks. Each attempt records its own verdict; this is not a gameplay milestone.

## M1b life-stage display — 2026-12-17

### Fixed
- Label adolescent children as Apprentice / 견습생 using the configured life-rule boundary; keep authoritative Child state unchanged. Korean age display uses 살. New en/ko key: INSPECTOR_STAGE_APPRENTICE.

## M1b wall-clock pacing correction — 2026-12-17

### Fixed
- Drive the live bridge at the configured 10 Hz (40 ticks/s at 4x), matching 1,200-tick days to 120 real seconds at 1x. The camera and gameplay measurement read the same bridge metadata; headless tick rules are unchanged.

# Changelog

## v5 M1b — 1,200-tick days and the life clock (2026-12-17)

### Changed

- Colony days are 1,200 ticks (10 Hz, 120 s at 1x); rules and data authored on the 1,440-minute day are rescaled
  (`WorldRules::on_day`, `cadence_due`, `day_scaled_ticks`, per-minute need rates).
- Ages count biological years (one 6-day season each, `WorldRules::life_year_ticks`); fertile window, gestation,
  spacing, elder and adult ages come from `data/colony/life.ron`.
- Natural deaths follow a per-biological-year mortality table (daily chance `1 - (1 - q)^(1/6)`, integer sixth root)
  instead of drawn lifespans; conception is scaled by food reserve and bed load multipliers.
- Adolescents (9-16) work at 0.6x as apprentices (no hunting, still `Child`), learn taught knowledge at 1.6x;
  elders work at 0.65x and teach at 1.25x.
- Save format 31: colony saves older than 31 are refused (`SaveError::LifeClock`); baseline saves still load.
- House planner offers doors on the other sides when the hearth-facing side has no legal opening.
- Bridge: `ages_years` in biological years; world info `ticks_per_life_year`.
- Bronze alloy discovery uses cumulative copper production (`Made("copper_ingot", 3)`) instead of an eight-day
  practice window (D-V5M1-6): stocked smelters can stop without permanently blocking bronze discovery.

### Added

- `sim_core::rules::{LifeRule, MortalityBand, daily_from_yearly_ppm}`, `rng::STREAM_MORTALITY`; growth-csv fertility
  columns in the colony probe; env-gated (`WORLDSIM_MUX2_PROFILE=1`) house-planner reject counters and zone-growth
  telemetry.

## v5 M1c — continuous perspective camera (2026-12-18, local; review ready)

### Added

- Rig-owned focus, yaw and logarithmic distance; cursor-anchored wheel zoom, distance-scaled pan, selected-person follow, and founding-camp/region Home framing.
- Triangle-surface picking regressions, map-cap/Home/minimap checks, and reproducible noon/night camera tiles, movie and paused/live timing paths.

### Changed

- Camera2D mirrors the 3D rig; legacy zoom shortcuts request configured distances. Perspective pitch and fog ease with distance.
- Small maps cap distance at an 80% viewport-height ground span; 950 m remains the configured ceiling. Region labels and fractional zoom readouts stay readable.
- [M1c decisions](docs/v8/m1c/DECISIONS.md) record verified geometry/video and native interleaved/live performance (all ten phases: zero frames >33 ms); genuine three-settlement acceptance is deferred to M3 by planner D-V5M1C-7. No simulation, bridge or localization changes.

## v5 M1a — determinism tooling and fast smoke gate (2026-12-16)

### Added

- `sim_engine::PhaseObserver` and `SimEngine::{set_phase_observer, take_phase_observer}`: a read-only hook called after
  every system that ran (measurement only, never saved).
- `sim_systems::save::{encode_into, PartVisitor, visit_resource_parts}` and `save::world::{write_entities, write_layout,
  dump_entities}`: canonical state encoding for hashing (entities by ascending id, components by registry index in save
  encoding, archetype layout without `TypeId`, every resource part a save writes).
- `sim_test::phase_hash` (StateHasher, Recorder, `WORLDSIM_PHASE_HASH_*` install in `colony_engine`) and the bin
  `phase_hash`; `tools/v8/first_divergence.sh` (first tick + system + part + field between two builds) and
  `tools/v8/smoke_fast.sh` (3 seeds × 60 days, incremental vs gate-profile builds, identical per-phase hashes; 31 s warm).

### Changed

- `sim-systems` depends on the workspace `ron` (divergence dumps only).

## SIMFIX1 — day-life fixes from SIMAUDIT1 (2026-11-22)

### Added

- `data/colony/daylife.ron` (`sim_core::rules::DaylifeRule`, strict, embedded, not saved): job admission, hunt give-up,
  talk pacing and peer search tunables (ADR 0082; rows in `docs/v8/BALANCE_DEBT.md`).
- Mind nodes `accept_talk_invite_idle`, `accept_talk_invite_routine`, `prepare_drink`, `prepare_eat`,
  `starving_to_hearth`; derived fact `social_invited`; locale keys `MIND_FACT_SOCIAL_INVITED`,
  `MIND_FACT_HEARTH_AVAILABLE`, `MIND_BEHAVIOUR_STARVING_TO_HEARTH` (en, ko).
- `jobs::assign::{admission_estimate, admission_horizon, horizon_for}`, `housing::{roofed_dwelling_at, template_roofed}`.
- Harnesses `a_hut_is_a_roof_by_its_data_only` (data-only) and `harness_simfix1_daylife_invariants`
  (`sim-test/tests/simfix1_daylife.rs`).

### Changed

- Colony behaviour (intended; colony identity digests change, baseline unchanged):
  - sleeping in a usable `warmth: Roofed` Dwelling counts as a roofed bed; sleep is sampled from the night-rest start;
  - no new job whose estimate ends after bedtime − slack (when there is a bed); long jobs wait until hunger and
    thirst last; idle workers top up at 30.0;
  - talks: invitations read from the inviter's state, partners must stay free, untaken chases end after 30 ticks,
    talks last 20 ticks with relief paid per tick, partners are sought in a 4 × 4-tile block and paired in id order,
    and once a partner walks back the higher id waits for the lower one;
  - `finish_social_need_*` no longer cut a chase chosen from social memory the tick after it starts (it looped);
  - hunts end (`Stuck`) after 360 ticks or 90 ticks without closing in, then a 240-tick hunt pause;
  - routine places exclude tiles movement refuses; the visible-action read shows an Activity through its last tick;
  - a starving person without reachable food walks to the band hearth;
  - the steward skips a hunt zone that already exists; its planning pass can be spread over ticks
    (`daylife.steward.pass_slices`, shipped 1 = the whole pass every 360 ticks as before, D-SIMFIX1-24), and the house
    planner's capacity scan and the production-input node scans are cheaper with identical results;
  - the dev profile (the debug Godot library) builds sim-core, sim-engine and sim-systems at opt-level 2 (was
    sim-systems 1, others 0), keeping debug assertions and overflow checks (D-SIMFIX1-25);
  - the 3D props layer loads and draws every pile, station and yard model once at startup (no mid-play model load or
    pipeline compile), refreshes in stages on separate frames, reads `get_space` only when the overlay changed, and
    batches piles per 16 × 16-tile chunk within a 3 ms per-frame budget (params3d `props`, D-SIMFIX1-27);
- A continuing routine whose place left the place list keeps its own Activity place as target (previously an
  invariant panic, `MissingTarget`).
- Save format unchanged (26).

## INTEG1 — Style 2 on v8/main (2026-11-21)

### Added
- Style 2 terrain, mood, villagers, Tripo house shells and the 12 mocap motions from `v8/s2kit`, merged with history (merge commit). See `docs/decisions/0081-style-2-default.md`.
- Inside view (HUD button, V) opens the roofs near the view focus; a hovered house opens after 0.3 s.
- House section in the room panel ("X's house": first completion, template and era, rooms, beds, hearths, family, lodgers, free beds) and a clickable home line in the inspector (Korean and English).
- Style 2 hides are irregular pelts, the log-house gable thatch shows straw courses, and the cook's vessel is a round-bottomed clay pot.

### Changed
- Style 2 is the default play style; `--style=legacy` keeps the previous look for one release as a regression fallback.
- The camera pitch follows the zoom stage (z1 48°, z2 40°, z3 34°, z4 28°, z5 22°, `camera.pitch_by_zoom`), and the camera clamp keeps the tilted view on the map.
- Style 2 roofs stay closed at every zoom; only the selected, hovered or inside-view houses open.
- The Style 2 grade is expressed in the MOOD1 schema (one mood system); the legacy grade lives under `mood.json` `legacy`.
- Near Style 2 villagers pick their mocap clip from ACTION1's visible-action rows and cues (`mocap.clip_for_visual`), with fallback and idle/walk defaults.
- The art track's ADRs are renumbered 0074–0080.

## Style 2 villager motion capture — 2026-11-21

### Added

- Style 2 near villagers use 30 Hz motion capture for work, rest, gestures and two-handed carry. Transfers play once, with tools and fixtures aligned to baked grips.
- RON action specs retarget and reuse licensed CMU takes across four bodies, with nine physical checks and a portable skeleton export. See `docs/decisions/0080-style-2-motion-capture.md`.

## HOUSE1 — house identity and household ownership (2026-11-20)

### Added

- Houses as entities: `HouseId` reuses the root Dwelling building site; `HouseHistory` keeps the first completion tick (ADR 0073).
- Persistent households (`HouseholdId`, head, members, parent) and house ownership; residence rule data (`residence_rule` in `yards.ron`, absent = Neolocal).
- Chronicle kinds 74 `HouseholdFormed` and 75 `HouseOwnershipChanged` with Korean/English sentences.
- Bridge reads `get_house_snapshot` (incl. `household_groups`, `primary_household`, a housing `revision`) and `get_household_snapshot` (schema 19, read on demand, not in `SimReads.GETTERS`); `dwelling_site_id` resolves through the house index first.
- Save format 26 (housing tail); format-25 and older colony saves found households by rule 1 and recover first completion dates from the chronicle without events.
- Harnesses `harness_house_identity_survives_upgrade_and_room_split`, `harness_house_residents_match_reachable_beds`, `harness_house_legacy_dates_and_replay_are_exact`, `harness_household_ownership_exclusive_and_inherited`.

### Changed

- Colony behaviour (intended): an owned house's beds go first to its household and houseless sub-households, and spare slots lodge people without an open bed (D-HOUSE1-1); the steward's housing demand also counts households without a house. Baseline worlds are unchanged.

## ACTION1 — Visible villager actions (2026-11-20)

### Added

- AgentId-ordered visible actions with phase, physical target, partner, held items, tools and recipe.
- Recent pickup, deposit and equip cues and a validated visual-key table with explicit fallbacks.
- Replay and real-scene checks for the read model. The save format remains unchanged.

## Style 2 houses and daylight — 2026-11-20

### Changed
- Style 2 follows the built footprint through construction and completion, with layered thatch, planar roof joins and packed-earth cutaways. See `docs/decisions/0079-style-2-house-shapes-and-light.md`.
- Style 2 also roofs constructed rooms outside the template catalogue and gives daylight softer directional shadows, closer contact shading and gentler distance haze.

## Style 2 house shells — 2026-11-20

### Added
- Roofed template shells, five construction stages driven by site work, and an Inside view toggle for Style 2. See `docs/decisions/0078-style-2-house-shells.md`.

### Changed
- Style 2 shows clumped golden-tipped grass, keeps early tracks grassy, and gives the afternoon a warmer grade.

## Style 2 environment — 2026-11-20

### Changed
- Style 2 meadow ground, worn work areas, denser grass, fern understory and warmer daylight. The four villager rigs use joint-centred knee and ankle weights at all detail levels. Distant occluded villagers have stronger nighttime silhouettes in Style 2. See `docs/decisions/0077-style-2-environment.md`.

## Style 2 model kit — 2026-11-20

### Added
- Optional Tripo villager variants, modular thatch roof and log wall meshes, and shelter, hearth, rack, bed, and storage props. See `docs/decisions/0076-style-2-model-kit.md`.

## MERGE1 — UI1 and the MOOD1 grade on M-GROW (2026-11-19)

### Added

- MOOD1 day, dusk, night and hardship grade (`assets/3d/mood.json`), faded to the published map look between zoom 0.75 and 0.25.
- Warm room and window lights in occupied roofed rooms at night (camera-ranked pool, cap 24) and blue-grey night silhouettes for hidden villagers.

### Not merged

- DETAIL1 (terrain splat textures, grass cards, leaf canopies, cloud sky, height fog, SSAO tuning): superseded by art style 2.
- MOOD1's stencil x-ray and darker day outline: they failed or nearly failed step 39 at 0.25x; v8/main's depth-gap x-ray and outline stay.

## Style 2 anchor — 2026-11-19

### Added
- Optional `--style=s2` in the normal 3D scene with simplified ground, logs and thatch, CC0 vegetation and a retextured Tripo villager.
- Distance-driven walk and crowd/tree LODs for the anchor, plus the MOOD1 R4 zoom fade. See `docs/decisions/0075-style-2-anchor.md`.

## Slice 1 renderer experiment — 2026-11-19

### Added
- Local day-120 quality experiment with CC0 PBR materials, leaf-card vegetation, and the existing Tripo crowd animation.
- Standalone opt-in Forward+ capture and benchmark entry point, including paired GPU comparisons. See `docs/v8/slice1/README.md`.

## UI1 — settlement HUD (2026-11-18)

### Added

- Warm brown theme, bone pictograms, Pretendard body text and Noto Serif KR card titles.
- Resource and menu chips, grouped command buttons, connected evidence tooltips, person need bars and filterable growth entries in the chronicle.

### Changed

- The food chip shows available stock and daily consumption evidence. Harvest and depletion estimates require a daily harvest total from the bridge.

### Removed

- The persistent two-line function-key legend. Command tooltips carry the corresponding shortcuts.

## MOOD1 / DETAIL1 — 2026-11-18

### Added
- The existing clock blends daylight, dusk and night grades. A smoothed hardship grade reads the food runway, recent deaths and winter from the bridge.
- Occupied roofed rooms show emissive windows. The nearest eligible windows and fire sockets share a 24-light pool.
- Instanced grass and leaf cards add wind movement. A cloud sky and height fog add depth at low camera angles.

### Changed
- Terrain blends the existing texture atlas across tiles and keeps worn paths distinct. Ground, bark, rock and wood use surface detail and roughness variation.
- Render tuning for both passes lives in `assets/3d/mood.json`.
- Dusk and night use brighter blue-teal fill, and the daylight grade is warmer. A stronger distant villager rim improves separation from the ground.
- Leaf clusters extend past the canopy silhouette, with more colour variation and shaded foliage underneath.
- A visible-body stencil keeps x-ray silhouettes off villagers’ own surfaces. Hidden silhouettes blend once per pixel with a muted blue-grey palette at night.

## M-GROW-a — published f9caf0ba5, 2026-11-19

Full gate 51/51 (fullgate-a-3, step 41 PASS without waiver, max 46.9 ms) and crash detector PASS on the exact HEAD; receipts in `docs/v8/mgrow/MGROW_REPORT.md` (D-MGROW-3).

### Added
- Data-authored paths, five village layout categories, and dwelling residence/yard stages (`paths.ron`, `zones.ron`, `yards.ron`). Daily growth records its causes; steward building requests retain their rule provenance and link to their layout zone.
- Ground path stages, an optional zone layout overlay, localized growth chronicles and read-only yard props from existing 3D models. Decorations skip paths, doors and occupied tiles.
- Ordinary-steward `mgrow_village_grows` acceptance: seeds 0–3 × 120 days, observed dirt-path movement, caused zones, a dwelling and yard, with mid-run save/load and command replay. Selected-pack zone and yard extensions exercise data-only authoring.

### Changed
- Colony movement uses authored tile costs and step intervals; footfall decays over active tiles at day boundaries. Paved paths remain placed construction.
- Era-qualified dwelling upgrades require stocked materials and replacement beds, with at most one active dwelling construction per settlement. Initial values are recorded in `docs/v8/BALANCE_DEBT.md` for M-BAL.
- Save format 24 appends growth state outside historical nested wire layouts; known historical saves migrate through explicit admission and growth validation. See ADR 0070 and `docs/v8/mgrow/DECISIONS.md`.

### Removed
- None.

## M-POLISH+GATE — 2026-11-17

### Added
- Merged `v8/art-tex` (generated material textures) and `v8/gate-reuse` (D-GATE-2 receipt reuse) onto C3-b.

### Changed
- D-GATE-1: `[profile.test]` compiles at `opt-level = 2` with `debug-assertions` and `overflow-checks` kept; `sim-systems` test override also `opt-level = 2` (`rust/Cargo.toml`, `docs/v8/c1/C1_DECISIONS.md`).
- `tools/v8/gate.sh` refuses to start (exit 2) when `PLAY_ROOT` is unset or resolves to the owner's `/Users/rexxa/work/new-world-play*` checkouts, before taking the lock (`tools/v8/test_gate_play_root.py`).
- The learning helper only yields to the story banner when the banner shows a row; a taller decision-card stack pushes an empty banner over it (`mux_hud.gd`).

### Removed
- The `v8/art-ui` merge (734cefca7) is reverted: with it, camp framing put a resident under the task plaque at night (step 39 day1_night_half, 0 qualifying px; reverting it alone passes). The branch stays on `origin/v8/art-ui`.
- The `v8/3d-roof2` merge (4e1437eee) is reverted: its painted occluded people fell below the step-39 person-visibility threshold (e.g. 403 → 3 qualifying pixels); the branch stays on `origin/v8/3d-roof2` for a fix.
- `docs/images/mart21_seasons.png` (2D-era strip; kept at `fd3f59801`). The C2 contact sheet stays the current sheet.

## C3-b — iron chain, not yet published (2026-11-15)

### Added
- Steward rules 14–17: bloomery smelt when iron ore or bog iron is stocked (the missing bloomery is requested), bloom refining, and an iron axe for every colonist still chopping with a stone, copper or bronze axe (`pre_iron_axe` tag).
- Mind work nodes for bloomery smelting and forging.
- First-metal chronicle lines name their causes: "처음으로 쇠를 녹였다 ← 철 제련 · 괴철로 · 광석(채굴: ○○) · 숯", "처음으로 철 도끼를 썼다 ← 단조 · 철 도구 · 대장간"; the bloomery's missing charcoal shows as "괴철로에 숯이 없습니다 — 숯가마 확인".
- `c3_chain_iron` (seed 0: reveal → mine → charcoal → bloomery → bloom → smithy → bar → iron axe forged, held and used → mason bench, cut stone → mud-brick house upgraded to the cut-stone house, with mid-chain and full replays) and native captures 00–07.
- The C3 building scene lays a paved road and captures it.

### Changed
- Copper and bronze first-ingot lines list the same causes instead of the recipe name.

### Removed
- None.


## M3D-IMG Part T — material texture branch (2026-11-16)

### Added
- Generated 1024-square seamless terrain and material albedos, rough-surface normals,
  and padded shared atlases under `assets/3d/textures/`. Exact prompts and raw
  verification evidence live in `/Users/rexxa/work/art-img-data/tex/`.

### Changed
- Existing terrain/material shaders and static mesh materials sample painted detail
  with the existing palette tint. Simulation and the crowd/VAT path are outside this pass.
- Part T is delivered on `v8/art-tex` for planner integration; windowed capture and
  FPS acceptance remain conditional on the shared GPU gate.

## M-GATE-REUSE — 2026-11-16 (implementation branch, not full-gated)

### Added
- Content-bound complete debug-suite receipts, independent target inventory, and
  Python rejection tests using historical nested-output log excerpts.

### Changed
- Full gate step4 may verify a pre-gate receipt from the same frozen inputs;
  rejected or absent receipts retain the complete debug invocation (D-GATE-2).
- Debug summaries count final outer target results instead of nested subprocess
  result lines. Other full-gate requirements remain in force.

## M3D-SWITCH E2 — the 3D view is the only world view (branch v8/3d, not published)

### Added
- `scripts/world3d/labels3d.gd` (World3D/LabelLayer/Labels): the 2D layers' map text in screen space over the 3D view —
  blueprint site bars and progress labels, hover labels of item stacks, resource nodes, housing designations, pen and
  wild animals and visitor groups, room labels with R, ore-outcrop glyphs, drafted/sick/flee/mood marks over people,
  shared-spot counts below 1×, and rings over huntable deer; same keys, `labels.font_px` and hover rules.
- OrderTool `ghost_ok` and `template_preview`; the 3D overlay colours a blueprint or template footprint green or refused.
- `tools/v8/w3d_render_test.gd` and `w3d_labels_test.gd` (gate step 34 `w3d_render`), a 3D bounds check in the
  visibility validator, World3D per-layer probes in `mux2_perf_monitor.gd`.

### Changed
- `main.tscn` keeps `ColonyView` as a hidden container for OrderTool and WorldMarker; World3D is always added.
- `ViewProjection` answers only through the 3D view (no 2D fallback; the item, cycle and framing parameters are gone).
- OrderTool keeps the build-template state itself and draws nothing.
- Gate steps moved to the 3D view: 23 renderer agreement against World3D/People's drawn figures; 32 resolver parity
  materials only; 34 `w3d_render`; 36 ore renderer = World3D/Flora + labels; 38 camp framing and the visibility
  validator only; 39 the visibility receipt on the 3D view (`renderer: 3d`, no LOD); 40 and 46 the Why input test
  through ViewProjection; 41 stall telemetry with World3D per-layer time and a rebuild summary; 48 plant art on
  plants3d. `mart2_chunk_hashes.json` pins the 3D terrain chunk.
- `marker_layout.gd`, `site_ghost.gd`, `wall_baker.gd`, `tone.gd`, `view.gd` and `art_data.gd` trimmed to what the UI and
  3D still use.

### Removed
- The 2D world renderer: GroundLayer, TreeLayer, BuildingLayer, PlantLayer, FieldLayer, LivestockLayer, OutcropLayer,
  AgentLayer, AnimalLayer, VisitorLayer, OverlayLayer, RoomLayer, LodMarkers, the template preview, DaylightController
  and its CanvasModulate, `lit_warm_representatives.gd`, `wood_visuals.gd`, `ground_baker.gd`, `flora_resolver.gd`,
  and the shaders `ground_chunk`, `person_variant`, `tree_season`, `palette_swap`, `villager_ramp`.
- The `--renderer=2d` escape hatch (`renderer_switch.gd`) and the `renderer_3d` setting with `MUX_SETTING_RENDERER_3D`.
- 2D-only tools: the mux2 badge/marker/overlap/person-cache/wall-cache/bake oracles and their fixtures,
  `mux21_layout_test`, `mart2_ground_test`, `mart2_people_test`, `mart21_trees_test`, `mart2_ui_test`, `b5_tree_*`,
  `mart2_fps` (+ `.sh`), `mux21_fps`, `mux21_profile`, `mux2_render_profile`, `mux2_rebake_supplement`,
  `mux2_building_*warm_test`, `mux2_people_state_test`, `mux_renderer_test`, `mart21_shots`,
  `m6a_actions_visibility_test`, `flora_parity_fixture.json`.

## M3D-ASSETS — 2026-11-15 (asset branch; integration pending)

### Added
- Frozen content inventory and 572 deterministic static GLBs: 119 item codes × 3 stack sizes, 76 plant/crop/outcrop models, 63 station/wall/fence variants, one packed floor and 25 template concepts × 3 construction previews (`assets/3d/INVENTORY.md`, ADR 0067).
- Seven TRELLIS-derived animal species and 21 human models (three set-B originals plus 18 age/sex/era attachment variants), shared skeletons/clips and fixed-raw Blender reproducibility (`tools/3d/chars/`). Skinned GLBs are explicit and do not claim VAT integration.
- Separate manifests and game-camera family review sheets; raw evidence and Korean report are external under `/Users/rexxa/work/3d-data/m3d-assets/`. Requested remote C3 ref availability and living-model provenance are reported explicitly.

## M3D-1 — 3D view (branch v8/3d, not published; 2D stays the default)

### Added
- A 3D view of the colony (`--renderer=3d` or the "3D 보기" setting; ADR 0066): chunked terrain from elevation with
  hill plateaus, sloped river banks and animated water; seasonal low-poly trees, bushes, boulders and tinted ore
  outcrops with markers; walls extruded from the wall grid (log, block and palisade profiles joined by geometry), doors
  with frames and swinging leaves, fences, floor slabs; per-room gable roofs (thatch, bark, plank by era) with a
  cutaway at Z5, with the room overlay (R) and for the selected room or inspected person; construction outlines and
  rising wall sites; Blender-script stations (smelter and kiln lit with emissive and an OmniLight), camp buildings,
  bedrolls and item stacks; vertex-animated placeholder villagers tinted from the appearance data and placeholder
  animals; picking that opens the same inspector and panels as 2D; overlays and order feedback on terrain and plants;
  influence-channel maps on O; a sun and moon on the sim clock with seasonal tint and winter snow.
- `tools/3d/blender/` (deterministic model, rig, animation and VAT scripts), `assets/3d/` (models, VAT, bindings,
  params), `tools/v8/world3d_shots.gd`, `world3d_gui_test.gd` and `world3d_fps.gd`.

### Changed
- Screen ↔ world conversion in OrderTool, the camera zoom anchor, the causal panel and the story banner goes through
  `scripts/world/view_projection.gd` (identical in 2D).
- The camera controller takes a 3D zoom ladder and a screen rotation (both inert in 2D); the hidden AgentLayer skips
  its drawing-only badge work.
## C3-a — iron content, not yet published (2026-11-15)

Content pass for bible §4.4 on the C2 metal machinery (ADR 0066, `docs/v8/c3/C3_DECISIONS.md`). Gated together with the merged M-SIMCHECK fixes. Evidence stays outside git in `/Users/rexxa/work/c3-data`.

### Added
- Iron outcrops: iron ore on hills/mountains (now Connected) and bog iron (code 4) on plain/forest at or below river level; both within 80 tiles of the camp; seeds 0–63 all have iron in range (`c3_iron_origins`).
- The iron column of the tech map (ids 129–165): iron smelting, forging, iron tools, iron weapons, paved road (cosmetic floor piece, no speed yet), stone house, town wall and gate Connected; steel, plough, horse, bridge, aqueduct, reservoir, tower, warehouse, market, coinage, law, taxation, bureaucracy, writing, school, maps, militia, temples, geometry, quern, watermill, silk, purple dye, falconry and veterinary Inert with their pass named. Iron-era markers: iron smelting 3, forging 3, iron tools 2, paved road 1, stone house 1.
- 18 items (bog iron, bloom, wrought bar, iron axe/hoe/sickle/saw/knife/adze/spear/sword/helmet/shield boss, nails, cut stone; coin, book and steel edge Inert), 15 recipes (bloomery smelting, forge refining, anvil forging, stone dressing), stations bloomery/forge/anvil/mason bench, cut-stone wall, town wall and town gate pieces, and the cut-stone house (house step 5, upgraded from the mud-brick house). Bloomery and smithy templates are Connected.
- Chapters 8 "쇠를 녹이다" and 9 "쇠의 마을", the `no_iron_nearby` card and a `wrought_iron` goods row for worlds without iron.
- Published C2-b format-23 saves load through an exact-revision adapter (`legacy_bronze_v23`).
- Tests `c3_knowledge`, `c3_content` (`c3_recipes_resolve`), `c3_iron_origins`; ext_pack adds a bog-style outcrop, ore and bloomery recipe by data only.

### Changed
- Template tier range 1..=5. The neolithic `stone_house` row is unchanged so saves holding one still load.
- Bronze-era debts that named C3 now name the pass that will connect them (M-BAL, M-GROW).
- `c2_buildings` re-stocks a need-cancelled brick craft's inputs (the merged hearth-pile fix changed its trajectory).
- Chain captures use V3's subject framing (cherry-picked from the unpublished v8/visual-v3).

### Removed
- None.

## M-SIMCHECK — fixes complete, not yet published (2026-11-15)

Diagnosis pass (owner priority "simulation logic first"): seeds 0–15 × 48 days (2 in-game years), steward ON and OFF, no orders, scored against expectations written before the runs. Clear bugs fixed with a red-before test each; balance goes to M-BAL (`docs/v8/BALANCE_DEBT.md`), unfixed logic defects to `docs/ISSUES.md` (SIMCHECK-1…10). Raw runs and the Korean report stay outside git in `/Users/rexxa/work/simcheck-data`.

### Added
- Regression tests: `store_completes_with_steward_template_house_wall`, `m6a_off_winter_fallback`, `distant_hunting_pack_keeps_first_response_until_it_approaches_without_redraft`, `spine_era_steps_down_only_after_a_full_practice_window_below`, `winter_fuel_reserve_covers_only_the_winter_days_left`.
- ADR amendments: 0052 (D-SIMCHECK-1, hearth-pile food store), 0045 (approach response), 0026 (era step-down), 0036 (storehouse boundary, winter fuel reserve).

### Changed
- A rule-10 storehouse that reuses walls of a steward template house is adopted (`steward/completion.rs`); r1 had 6/16 seeds re-placing 2–5 storehouse waves, seed 15 none adopted (08e7139fc).
- A steward-OFF colony with no zone, no food plan and a standing hearth stores food on the hearth pile, so the R2-1C winter fallback can run; OFF seeds 0–4 starvation deaths 43 → 0, steward-ON fingerprints unchanged (6d3de1064). OFF fixtures re-baselined: rest regression premise, `c1_chain_goat` zoneless window.
- An early defence response is kept until the pack has come within release range once; r1 drafted, released and re-drafted on all 50 raids, now one batch of four per raid (aacb52d1e). `c1_chain_goat` accepts a knowledge-lapsed capture cancel as a capture-loss witness.
- The era steps up on live progress but steps down only after a full practice window below its threshold; no saved field (e7c80ccf5). Seed 0: 13 → 3 era rows.
- In winter the steward's fuel reserve covers only the winter days left; no late six-day reorder (seed 1 firewood bill was 58 → 357 on day 46.25) (ec3d93182).

### Removed
- None.

## C2-b — published 8e4170c42, 2026-11-12

### Added
- Ordinary ore mining on revealed outcrops: mine designation (code 7), job (code 26) and command; data-driven yield, exact ledger, depletion that keeps geology; `mining` knowledge gate; F7→9 order mode.
- Tin by trade: data-gated tin goods rows (`requires_knowledge`, `absent_outcrop_tag`), the `tin_shortage` card and a card-origin `TradeFromCard` command.
- Metal chronicle lines (first ingot, tool upgraded, first tool used) with recorded sources; chapter 7 reads the first bronze tool use; the workshop panel names missing smelter fuel.
- Steward rules for a smelter request (copper ore stocked) and cast-axe replacement; mind facts and work nodes for mining, smelting and casting.
- `c2_chain_bronze` (seed 0: reveal → mine → smelt → cast → copper axe → card tin trade → bronze axe used, with mid-chain and full replays) and `c2_mining`.

### Changed
- Save format 23: 27 completed-job counters and a metal-provenance tail; genuine C2-a format22 saves load through an exact-revision adapter.
- A held axe is replaced by a strictly faster stockpiled cast-metal axe on the ordinary pick-up stop.
- Charcoal is smelting fuel only and no longer hearth fuel (D-C2-B-1).
- B4 observer and scorer reproduce the gated goods rows.

### Removed
- C2-b debt text on the now-connected `mining` and `tin_sourcing` nodes.

## C2-a — published ad790ddd1, 2026-11-12

### Added
- Registry-backed surface ore origins and factual discovery, Bronze knowledge/items/recipes/templates, and data-only extension coverage. Mining and the full tin-to-bronze chain remain C2-b.
- Recurring physical wool production reuses livestock jobs and ledger placement.
- Content-sized Why panels with explicit proficiency/threshold text and domestic birth wording; native capture readiness checks wait for the actual completed minimap.

### Changed
- Typed256 knowledge masks preserve old ordinals and lower128 wire fields; format22 records ore and authoritative upper neighbour words. Genuine C1-b format21 input was preserved before editing.
- Authored material-look overlays color new metal and mud-brick placeholders through the existing renderer without modifying pinned imported art.
- Paused chronicle views drain all existing pages so later birth and discovery causes remain visible without simulation ticks.
- Frozen prechecks precede every full gate; the start C1-b binaries remain both smoke comparisons' BASE. Exact publication receipts are external and remain pending.

### Removed
- C2 custom animal silhouette rendering/schema is deferred to the separate art-import branch under D-C2-1; existing species/state codes and manifest fallbacks remain stable.
- No content family or historical fixture is removed. The128-node capacity ceiling is replaced without renumbering.

## C1-b — published 4a44336e7, 2026-11-10

### Publication
- Published exact `4a44336e7782f2b27615d942b5cd54dbfee89406` through v8/wip then v8/main after B4 full49/49 PASS. External C1-b-publication.json binds the gate and remote SHA checks. The focused/pending statements below are retained historical checkpoints.

### Added
- Data-driven livestock sidecar, ordinary capture/milk/slaughter jobs, physical pen feeding, biological age, breeding and typed immutable event causes. One colony-only system reuses existing work, reservations and atomic product placement.
- Live pen rendering, forage diagnosis, capture-triggered chapter5 and a pinned first-kid Keep/Slaughter card, with Korean/English text and selected-pack species coverage.

### Changed
- Preserve the original d30 paired-smoke BASE and the single wild-boar Inert switch. Starting biological and work values are authored before outcomes.
- Format21 appends livestock and three Skills counters; exact authenticated19/20 readers retain historical counters, buildings, knowledge and mind dictionaries. Three genuine published-a20 fixtures and the original BASE19 save pass focused continuation checks.
- Focused core/system/bridge suites, all-target Clippy, data-only extension and bilingual tech/recipe native checks pass. The physical goat chain passes seed5 within60days with mid-work roundtrip/twins/full command replay; all six native checkpoints and actual Korean/English controls pass299 checks/error0. The frozen full publication gate remains pending.
- Rebind a renderer's local snapshot on world reset instead of clearing the recursively frozen SimReads dictionary; preserve the native run that exposed the engine error despite a zero harness failure count.

- Align integration fixtures with ordinary livestock rule11 while preserving preboot rejection, frozen historical ids and complete data-field comparison; retain the aborted first B gate.

- Derive livestock anchors and picking from actual shared sprite geometry; retain the current hit area and minimum-id overlap selection. D-C1-3 expands frozen prechecks to step33 and every fast non-render step; interrupted B3 remains incomplete.
- Isolate the gate-function failure tests from an inherited preflight selector. The complete r2 preflight exposed the leak before B4; retain its red result and require a new frozen preflight after the one-line test fix.

### Removed
- None.

## C1-a — published 094fea092, 2026-11-09

### Added
- Climate/terrain/elevation origins for wild species, five seasonal crops with physical seed sources and imported seed goods; neolithic recipe, item and knowledge data.
- Grain-specific storage, buildable pen, oven house and smokehouse over ordinary physical piece jobs; staged livestock chapter/card and ko/en labels.
- Origin, catalogue, real crafting, building, extension and prior-save tests; focused execution and bilingual native captures pass; exact-head A3 full49/49 passed.

### Changed
- Expand knowledge masks to128 bits while preserving historical node ordinals and validating actual format19 saves. Missing efficiency/healing/social effects remain explicit debt.
- Open fence enclosures do not grant roof shelter or draw an opaque template roof. No balance calibration or held-out evaluation.
- Authored garment codes resolve to the existing wrap silhouette and individual palettes; the workshop storage explanation refreshes on language change.
- Following the first gate's frame-ceiling failure, reuse immutable template rotations within each steward house search; retain candidate order and live occupancy checks. Focused equivalence and A1/A3 retained summary/churn comparisons pass; full baseline identity and existing step41 waiver pass in A3.

- Preserve A2 draw-only stall evidence separately from the repaired native house search; D-C1-1 requires a fresh full gate and permits only one conditional same-binary stall rerun. Correct the external fixture-list delimiter with a pre-launch assertion.

### Removed
- The64-node authored knowledge capacity limit. No content family is removed.

## M-SPINE-b — implementation IN_PROGRESS, 2026-11-08 (not published)

### Added
- Data-defined building templates over existing pieces: six Connected and sixteen Inert; housing growth Connected and reserved storage/workshop growth Inert with debt. Build/upgrade commands retain persistent site, piece and command-origin provenance.
- Format19 building sidecar and predecessor readers, assigned-bed home reads, housing zones and material-aware steward template selection; build panel groups, cause text and data-driven roof/material/glyph and item-shape placeholders.
- Authored construction-chain, data-only extension, negative provenance and native preview/gallery checks. These are implementation only: b compile/runtime/save/visual/crash/full-gate verification is NOT_RUN and b is not published.

### Changed
- Reuse existing physical blueprint costs, piece jobs, completion callbacks and storage; activate overlapping floor/furnishing layers in authored order. Connected upgrades preserve footprints (4×4 log→stone); the3×3 hut is not expanded.
- Reserve persistent aggregate/piece provenance ids because legacy construction is keyed by tile/ECS; housing reuses the existing zone allocator. Generated debt includes reserved templates and growth zones. Milestone13 remains incomplete pending b verification and publication.

### Removed
- None.

## M-SPINE-a — published c467c0a36, 2026-11-08

### Added
- Authored four-era thresholds and ten lanes, per-era weighted coverage, knowledge tier/status/debt and completed-job Practice discovery. Wider practitioner masks preserve the historical node prefix.
- Twelve paleolithic nodes, five metadata-only items, flax-stalk cord production and the spear gate; unsupported behaviors remain visible Inert content with generated debt.
- Read-only four-column technology map, era gauges, grey pending cards with debt and prerequisite-chain highlighting; selected-pack era/lane/node extension proof.
- Format18 predecessor migration and generated-content debt consistency checks. Real ko/en technology-map captures pass at1920×1080 and1440×900 windows; paired8×48-day smoke has no extinction or KnowledgeLost. Exact-head gate and release benchmark results are recorded separately in the external publication receipt.

### Changed
- Keep selected-pack locale additions inside the strict strings table; the existing scene test now checks and captures the extra lane, grey card and debt in both languages.
- Extend the ordered economy bridge recipe expectation with appended cordage, retaining every historical recipe code and workshop mapping.
- Era coverage denominators use authored nodes within each era instead of absent-marker weights; all existing marker weights remain unchanged. No balance tuning or thermal model wiring.

### Removed
- The fixed643‰ progress cap and the two-era-only technology-map layout; authored node weights are unchanged.

### Publication
- Published exact `c467c0a36466ec86419ae66bfb702e37c2566b30` at2026-11-08 01:01:16KST through fast-forward `v8/wip` → `v8/main`. Full attempt5 gate49/49 PASS, exit0, using only the existing step41 waiver. DEBUG3119PASS; RELEASE raw counter3118PASS (proven interleaved child summary, retained unchanged); both0FAIL/14ignored. Earlier aborts/failures and the attempt3 protected-path incident remain disclosed in the [a report](docs/v8/spine/M_SPINE_A_REPORT.md).

## M6b Stage 2 — in progress, 2026-11-06 (not published)

### Added
- Authored retting, spinning, weaving and tailoring chain, physical spindle/tool capabilities, linen apparel and a weaving era marker. `recipes.ron` passive-process metadata controls qualifying wet time and capacity; all starting tunables are tracked in `docs/v8/BALANCE_DEBT.md`.
- Persisted `ProcessingState` with ordered workshop-owned batches; outputs enter the ledger only on actual placement. Format17 saves append processing and retain finite garment wear across physical owners, with explicit frozen format16 readers and predecessor catalog admission.
- Read-only weaving diagnosis/chapter facts, a single explicit dress-order card (expiry does nothing), Korean/English chronicle and clothing text, physical top/wear inspector reads and authored appearance routes. Chronicle codes57/58 and clothing-comfort modifier16 are appended.
- Authored data-only, pending-process, physical wear and save migration tests. These are implementation, not executed proof at this checkpoint; native tests, full in-game chain/captures, identity, smoke, C3 and full gate remain NOT_RUN.

### Changed
- Reapply only `acb31be40`'s production winter-fuel floor per physical hearth and its regression test (57lines) from deferred Stage2 history; it was excluded from published Stage1.
- Adapt the existing gate to D-FEATURE-FIRST technical/C3/smoke requirements instead of obsolete held-out/improvement bars. Existing files only, five-file net193lines including the feature-first gate change/tests net189; motivating conflict and Python47 PASS are recorded in the M6b report. No new gate framework.

## M6b Stage 1 — published 16dc9120d, 2026-11-06

### Added
- Data-defined emmer/flax crops, physical seed and field jobs, persistent soil and crop failure causes; explicit field controls, cards, diagnosis, chronicle and chapter facts.
- Format16 cultivation tail with exact published format15 migration, bounded cultivated-food intake fractions and separate seed consumption accounting.
- Actual expiry-time hungry-member predicate, projected through the existing M6a summary for paired BASE/candidate validation.
- Read-only field phase rendering; dedicated crop/field art remains planned in [#687](https://github.com/hyunlord/new-world/issues/687). Weaving and room-temperature simulation belong to later stages.

### Changed
- Interrupt a food journey with reachable drinking water when thirst is saturated and hunger is not; preserve ongoing meals, unavailable-water food journeys and baseline priorities.
- Bound proactive food and seed-consuming cooking commitments, separate fuel conversion from construction logs, and plan a real roofed Storehouse. Durable wild harvest shares edible headroom with accepted output and executable grain cooking, including autonomous gathering.
- Preserve exact navigation and Water-target choices while avoiding redundant neighbor checks, repeated at-source searches and per-search frontier allocation; packed frontier keys retain the original priority order.
- Compare affordable home sites by actual hearth route cost; preserve clearing caps and complete-shell access. Use reachable water routes and retain owned navigation through work; blocked evening idle routes can return to gathering.
- Plan initial field area from annual seasonal consumption and a replacement share, constrained by physical seed and a 1.25× planned-area ceiling.
- Execute urgent existing fuel bills regardless of steward planning mode or scope, preserving numeric work priorities, bill bounds, knowledge and active jobs. This creates no new bill or gathering order.
- Prioritize local conversational topics by existing decay deadlines within actual evening gatherings; retain learning/rehearsal limits, gains and decay. Teaching remains an explicit player/card command; expiry sends none. Survival tool production retains its immediate path.

### Fixed
- Reduce repeated house-preview navigation, placement checks and geometry work while retaining candidate order, route choices, commands and live navigation statistics; strict frozen-fixture parity is required before adoption.
- Require a passable public food-owner tile for availability and fresh target binding, matching real meal execution; adjacent construction access cannot make food under a wall site actionable or hide a farther edible stack.

### Publication and earlier validation checkpoints
- Published exact SHA `16dc9120decbd9f6d7f851b2b90e16de7c891182` through wip then main. Final49/49 gate exit0; step41 strict50ms FAIL, existing waiver PASS (56.445/57.929ms); debug/release each3076PASS,13ignored; baseline and C3 PASS. The following checkpoints remain historical, not current publication status.
- Owner decision D-S1-3 (2026-11-06) accepts frozen1648–1679 behavior b0bfd8b84/a4572b09c, retaining raw improvement misses (logs27/32; cold29/30 exposed) and all BASE-relative safety requirements. BASE comparison and the remaining steward defects are tracked separately. The later multi-hearth winter-floor repair acb31be40 is deferred to Stage2, excluded from this publish candidate. Full gate and publication remain pending.
- Goal section0 permits a documented performance remainder up to1.15. M6b Stage1 accepts only n200_script tick_p99_us up to1.15; every other scene/metric remains limited to1.10 and all absolute C3/RSS ceilings remain mandatory.
- Cal43's fixed three-pair Mac comparison at load1<8 measured script p99 1009→1149us (1.138751), preserving the original1.10 FAIL. Script mean515.259→530.564us (1.0297) and n2000 mean1.0898 pass1.10. Both script arms retain200 residents; jobs taken1052→1443 and completed797→1037 describe the changed workload, not a population normalization or isolated causal explanation of the tail. The accepted tradeoff retains the qualified farming/food/survival behavior after exact navigation, snapshot, memory, roster and social-lookup optimizations; new held-out and full-gate evidence remain required. This allowance is capped, scene/metric-specific and must be evidenced by the actual gate; supplemental DGX cal39 script1.161806 remains FAIL and is not covered.
- Runtime candidate `a0ec36d1`: calibration-26 PASS, ordinary relative-safety fixtures 34/34 PASS, strict baseline identity run22 PASS (228,748 values, zero differences). Fixed-card validation: 16 paired runs, 14 kinds and 18 command routes PASS, with zero rejected commands.
- Frozen held-out 1520–1551 completed but failed cold (27/30 exposed) and logs (27/32; required 28). No publication. Independent food-access repair p34 passes calibration27, ordinary34, baseline identity23 and paired cards. Three failed performance preflights remain preserved; the subsequent exact-choice navigation/Water optimization passes the unchanged paired six-scene performance gate. Baseline identity24, ordinary34 and calibration28 pass; all24 natural summary/events/chronicle files are byte-identical to calibration27. Final16-world cards and14-kind/18-route checks also pass; complete card results equal p34. Frozen1616–1647 then completes but FAILS cold28/32, KnowledgeLost29/32 and101vsBASE83+3, and expiry-hunger30/32. Both rejections remain; no publication gate is claimed. See [the release report](docs/v8/m6b/M6B_REPORT.md).

## M6b Stage 0 — stopped, 2026-11-04 (not published)

### Changed
- Correct KnowledgeLost and survivor contracts to merge-base-relative comparisons (D-S0-1).
- Restore the published M-LOOP/M-READ gate for Stage 1; keep incomplete generic-gate work in #685.

### Removed
- Retire 406 added tools files and 15 observer Rust files; restore their published consumers. Added tooling now consists of two contract/test files, 696 physical lines including tests. Full per-file counts are in docs/v8/m6b/S0_TOOLING_INVENTORY.md; source history and external raw evidence remain retained.

## M6b Stage −1 — 2026-11-02 (published 2f6993009)

### Changed
- Restore published BASE stewardship through eight default rules, off/None experimental settings and no-action card expiry, retaining optional code and command encoding.
- Present role presets in the existing priority table; passive display never assigns work, while explicit selection changes only named priorities.
- Correct card teacher/technique identity and recipe/workshop lookup. Preserve every attempted command receipt, including rejected retries.
- Compare fixture summaries with exact qualified exclusions and strict coverage/types; reject missing bench ceilings and empty stall evidence.

### Fixed
- Show current resident task purposes and counts in the plaque from existing read-only snapshots, distinguishing preparation from participation and idle assignments from current tasks; unknown data stays unknown.
- Migrant recommendations account for arriving people, reachable completed roofed bedroll capacity, the existing fuel target and initial food demand; missing facts fail closed without changing explicit acceptance.
- Trader arrival text explains the existing seasonal visit rule without inventing historical causal links.
- Card actions wrap and overflow scrolls while preserving the requested text scale; the plaque clears the action row and paused locale changes refresh cards and goals.
- Omit absent-speaker punctuation and avoid presenting a repeated food request as its own cause.
- Keep work-priority column names aligned and visible while the person list scrolls.
- Reserve the visitor/warning band and actual folded-alert height; scroll long story and visitor lists without shrinking requested text or hiding decision controls.
- Chronicle groups retain actual event sentences and expand to their original causal links; avoid numeric kind/cause summaries and incorrect cold/starvation labels.
- Keep status feedback clear of foreground controls using wrapped side gutters or a reserved row; reuse priority/technology scrolling and reserve space for a causal popup beside an open list.
- Trader recommendations now open the existing terms dialog without sending an exchange; available stock excludes already owed goods and stale selections require review.
- Card-run acceptance rejects any per-world mortality increase and incomplete synchronous receipts; benchmark logs retain the exact admitted load sample.
- Bind each benchmark arm's summary and child environment to its own full product SHA, rejecting mismatched summary metadata instead of inheriting the candidate label for BASE.
- Published format14 save loading after inherited steward field insertion: explicit format15 output and frozen formats11–14 migration. Unpublished ambiguous LOOP14 payloads fail explicitly.

See [M6B_REPORT](docs/v8/m6b/M6B_REPORT.md) for exact verification state; no publication or full-gate claim is made here.

## M-LOOP (ended unpublished; steward acceptance failed)

### Added
- Bridge reads `get_card_harvest_target` (harvest rectangle validated like `cmd_designate_harvest`: a plant, unmarked, reachable from camp) and `get_command_log(start)` (command-log rows; player and steward commands share the log, no source field). The bridge list `docs/v8/bridge_api_read.txt` also gains the previously unlisted `cmd_set_steward_extended`.

## M-READ — 2026-11-01 (Claude Code; published: product 71e7ad86, gate 3 51/51 in READ mode)

Owner decision D13 (2026-11-01): the M-READ gate mode is approved — step 25 compares interleaved against BASE 313ea92b (≤ ×1.10 per scene), steps 44/45 compare the M-CORE fixture worlds BASE vs candidate (normalised), step 41 uses the M-UX2.1/M6a stall waiver (one 53.382 ms frame at zoom 1.0, none over 60 ms, capture complete). BASE and M-READ bench rows appended to PERF_LEDGER (M-CORE and M6a had appended none). 30-second diagnosis test: candidate 6/6, BASE 4/6 (separates only on Q3/Q4).

State diagnosis, why-not records, requests and the current-task plaque.
Brief: [READ_GOAL](docs/v8/read/READ_GOAL.md); decisions in [READ_DECISIONS](docs/v8/read/READ_DECISIONS.md).

### Added
- Read-only diagnosis framework (`diagnosis.ron`, ADR 0055): 5 subject kinds (person, stockpile, hearth, room, settlement), 20 checks with chains to depth ≤ 5, answering Q1/Q3/Q4/Q6.
- Why-not records in the mind selector: up to 2 blocked candidates per MindChoice with first failing predicate (node, band, fact, op, threshold, actual). Per-person bounded ring of 4 entries, recorded only when the chosen node changes, allocation-free (272 B/person; interleaved bench ≤ ×1.029 vs BASE).
- Requests v0 (`requests.ron`): 5 rules mapping blocked-node facts to villager requests. Hourly aggregation with ≥ 2-of-4-hours threshold, at most 3 shown, steward status by tag.
- Current-task plaque: top request or first unfinished goal, with a validated marker tile (uses the order tool's `can_place` / nearest tree).
- Bridge getters: `get_settlement_diagnosis`, `get_person_diagnosis`, `get_subject_diagnosis`, `get_why_not`, `get_requests`, `get_current_task`.
- DiagnosisSystem (priority 250, hourly) and RequestsSystem (priority 251, hourly). Presentation-only caches in SimResources (`#[serde(skip)]`).
- 36 locale keys (ko+en): `DIAG_*`, `REQ_*`, `READ_*`.
- Normalising script `tools/v8/read_normalise.py` listing excluded keys: `why_not`, `diagnosis_cache`, `requests_cache`.
- `DIAGNOSIS_AUTHORING.md`, `MIND_AUTHORING` why-not section.

### Fixed
- Legacy saves (before M-READ) loaded without DiagnosisSystem/RequestsSystem; the loader now adds them (found by gate step 37).

### Unchanged
- `mind.ron` policy, steward rules, all gameplay systems.
- Identity PASS: 228,748 shared values, 0 differences, 0 one-sided paths (32 seeds × 120 days).
- Colony preservation: determinism, soak, story, neighbours all NORMALISED MATCH.

## M6a repair R2 — 2026-10-31 (Claude Code; published: product d67b42fff, gate2 47/48 with the only failure on a withdrawn bar)

Owner decision O-1..O-4 (2026-10-31 09:40 KST): `no_hungry_spoilage` is withdrawn as a specification defect (it samples hunger at the midnight expiry); the other eleven held-out bars pass. Step 41 uses the M-UX2.1 stall waiver: one 54.014 ms frame at tick 361 at zoom 1.0, none at 0.5, none over 60 ms, capture complete. New process rule O-2: a bar at 0/8 on the first calibration round is stopped and confirmed or withdrawn before the freeze.

R2 brief 2026-10-30 ([M6A_R2_GOAL](docs/v8/m6a/M6A_R2_GOAL.md)); decisions in [M6A_DECISIONS](docs/v8/m6a/M6A_DECISIONS.md#repair-round-r2--r2-brief-2026-10-30-claude-code).

### Changed
- Winter stocking can displace held ordinary work: in summer and autumn, while the store is short, a share `ceil(adults × deficit)` of adults (by AgentId) takes the new duty node `stock_winter_duty` (score 15) over the fed-work hold (10). The neighbours fixture's villages had starved every winter with 0–3 harvesters and 14,000+ ripe pieces in reach (r2-2).
- The winter part of the store target counts only food whose remaining life covers the days to the end of winter; summer roots that would rot in winter no longer satisfy it (r2-3). Neighbours fixture seeds 0/1: 0 → 18 and 0 → 22 alive of 10 founders, starvation 16/17 → 0/0, KnowledgeLost 54/52 → 0/0, trades 7/0 → 7/2 (BASE 18/24 alive, 0 deaths, 7/7 trades). Cost: in steward worlds the spoiled share of harvest rises 0.461 → 0.656 on calibration seeds 0–7 (stores above target), with 0 starvation.
- The winter duty and the lasting-food measure apply only when no steward food plan runs (steward off, or scope Housing); with the steward planning food a colony keeps R1's behaviour exactly (r2-14), after calibration round 1 showed steward worlds flooded with summer roots (diversity 0/8, cooked share 5/8).
- Gate step 30 asks the village to live: survivors ≥ founders − 2 and 0 KnowledgeLost per world (r2-1).
- The "spoiled ≤ 30 % of harvest" bar is replaced for the R2 evaluation by `no_hungry_spoilage` (≥ 28/32 worlds) and `covered_storage` (≥ 90 % pooled), because 99.3 % of spoiled units (R1 source 95.6 %) spoiled while stores were above target (r2-7).
- Bench regression removed without behaviour change (exact memos, a heap-ordered `nearest_where`, cached meal provenance; r2-9).
- M6a R2 bench justification: the remaining timing over BASE is the food chain's own work (selection over the M6a food nodes, physical food targeting, harvest assignment, storage admission); R2 diagnostic interleaved pairs at load < 8 measured n200_script mean ×1.110 / p99 ×1.141, n1000_wolves ×1.096 / ×1.082, n200_side64 ×1.085 / ×1.014, n200 ×1.046 / ×1.014, n1000 ×0.971 / ×0.851, n2000 ×0.748 / ×0.870 (R1 gate: n200_script ×1.257 / ×1.364); allowed only up to ×1.15 on mean and p99 in every scene, allocator and C3 bars unchanged (r2-10).

### Fixed
- R1 stall-capture fixtures no longer inherit the gate deadline; the oracle log counts the 24 visibility controls (r2-16).
- Gate step 41: the nested stall capture kept the inherited GPU lane descriptor (EBADF before capture; r2-4).
- Gate step 39: only people whose body bounds are fully on screen are judged; partly clipped people are recorded (r2-5). Step 40 records which part of the empty-tile toast check failed (r2-6).

### Added
- Evaluation protocol `repair_r2` (fresh held-out 1360–1391, unlimited logged calibration rounds, R2 deadline) and the observer's spoil-moment and placement records (r2-7).

## M6a repair R1 — 2026-10-30 (42/48 gate PASS, acceptance FAIL, not published)

Owner decision2026-10-30 11:20KST opens a separate defect-repair protocol: at most2 calibration rounds, fresh seeds1328–1359 and unchanged bars. Retired1296–1327 and prior FAIL evidence remain below. Diagnosis covers66 hunger deaths, cooking dependencies, arithmetic and actual HUD occlusion; see [R1 diagnosis](docs/v8/m6a/M6A_R1_DIAGNOSIS.md).

- Repair actual meal admission, propagate existing cooked demand into ingredient procurement, and restore autonomous physical harvest-to-storage work. No plant yield/density or bar changes. Scoped regressions, clippy and documentation checks pass; round2 standing soak now passes4×20days with0deaths/0KnowledgeLost, while fresh evaluation now completes with spoilage3/32(required26) as its sole failed bar.
- Prefer empty/same-age storage and arrival owners before avoidable oldest-age mixing; preserve the mixed fallback and authored lifetimes. Round1 failures remain; final round2 fixes soak but still fails the≤30% spoilage predicate in all8 calibration worlds. Both repair rounds are consumed; freeze without further tuning.
- Actions-only background alpha preserves controls while the same half-zoom person improves52/45→89/98 qualifying pixels. Retained eight-scene visibility80/80, KO interaction20captures and why-input42/42 pass; final fresh-world visibility fails for a different day20 person clipped at the top viewport edge (16/60), while the original day1 actor now passes90px.
- This pass may use the owner-authorized step41 stall waiver only after all other steps pass, with at most2 evaluation frames>50ms per zoom, none>60ms and complete authenticated capture. Current authorization is NOT_ELIGIBLE because fresh held-out acceptance fails; final stall capture fails before launch with EBADF from missing inherited lane-FD forwarding and prior failures are not retroactively waived. Exact frame/tick evidence belongs to the final R1 receipt and report.
- Exact P26 full gate finishes42/48:25performance(valid33pairs),30trade0,39clipping,40empty-toast2/42,41captureerror,45spoilage FAIL. Standing soak4×20days passes0deaths/0KnowledgeLost. No post-freeze retuning or third calibration; P27 is docs-only NOT_FULL_GATED. Stall waiver NOT_USED; there are no current stall frames to report.
- Review branch updated after every repair; main/wip remain BASE5b0c8881. #670–673 remain OPEN until eligible publication and issue readback.

## M6a food chain — 2026-10-30 (acceptance FAIL, not published)

Frozen held-out acceptance **FAILS**: survival29/32 (required30), cooked-share
24/32 (required26); all other scored bars pass. Independent raw audit confirms
both failures without finding a scorer defect. P9 freeze and candidate receipts
remain unchanged: no tuning, fifth calibration, reseeding or waiver. BASE32
completes on P10 `bd799460c25a7019dd5d3f30296587c96674615b`.
Story comparison completes32 worlds x3years per arm; P11 final-gate-1 completed43/48 PASS with16,26,39,41,45 FAIL. No publication or issue closure; main/wip remain BASE5b0c8881.
Temporary M6A-1 [#670](https://github.com/hyunlord/new-world/issues/670) art and
M6A-2 [#671](https://github.com/hyunlord/new-world/issues/671) held-out failure
remain OPEN. See the report for the score and independent raw audit.

### Final P12 result / P13 documentation
- Full-gate-2 on `a9ae9c87cfc322ff9ef06db7c3de470f799a7be3` completed exit1 without timeout/signals:44/48 PASS,26/39/41/45 FAIL; gate1 remains43/48. New BASE strict validation passes with64 deterministic files identical (timing excluded); held-out still fails the same two bars.
- Current visibility52/60 pixels (owned210, valid, unstable0) differs from gate1's45/60; other7 scenes pass. Current complete stall receipt records52.056ms at34.448181s/tick361/advanced1; half max49.157ms/no over50. NO M6a waiver. Current performance33 valid pairs/66 admitted/0 invalid/0 NOT_RUN, all6 C3 PASS does not clear acceptance.
- No publication or issue closure; #670–673 OPEN and main/wip remain BASE5b0c8881. P13 is docs-only NOT_FULL_GATED, distinct from frozen productP9 and gateP12. Goal remains incomplete; no post-freeze tuning or fifth calibration.

### P12 verification follow-up
- Preserve P11 `3191890c` gate1 failures: step16 three of471 assertions; step26 starvation9/9/9/10 and KnowledgeLost0/2/1/0; step39 half-zoom agent9 visibility45/60 pixels (other7 scenes PASS); step41 actual52.771ms frame at tick361 advancing1 tick, complete capture, **NO M6a waiver**; step45 frozen acceptance FAIL.
- Four test/proof tools isolate child fixture environments and add explicit pinned successor proof v2. Focused40 tests PASS with parent unchanged; all473 Python tests PASS. Applied review is author review; separate `p12-independent-review.md` found no blockers. AST/compile4 PASS; LSP unavailable. No product/policy/scorer/candidate/calibration changes. These were NOT_RUN at the P12 repair checkpoint; their completed results are recorded above.
- Step25 passes33 valid pairs/66 admitted invocations/0 invalid pairs, C3 all6; retain pre-admission NOT_RUN1 and15-minute wait. #672 soak and #673 visibility are OPEN; valid failures are not waived or reclassified as invalid fixtures/newly proven layout regressions.

### Added
- Data-defined seasonal plants, physical harvest jobs, food ownership and daily
  spoilage, cooking, dietary records, drying and pot storage. Format 14 adds
  historical evidence with an exact format-13 decoder; earlier migration
  boundaries remain explicit. See [ADR 0052](docs/decisions/0052-item-food-chain.md)
  and [ADR 0054](docs/decisions/0054-food-operation-evidence.md).
- Food planning, physical storage-capacity expansion, food inspector/why reads,
  food chronicle entries and batched plant-phase placeholders.
- Bounded calibration, held-out and fresh performance evidence tooling with an
  explicit simulation-successor gate; no inherited M-CORE or M-UX2 waiver.

- Historical acquisition receipts and explicitly colony-wide flow intervals;
  actual first cooked intake and preserved-placement operation parents in Why.
  Internal operation records remain hidden from the owner feed through UI data.

### Changed
- P8 source `e2ba280f345202b7f334b213ea2c13e2de828c46` has an authentic
  49.22-second release build, pre-commit identity8 and full documentation checks.
  Actual ordinary-command hunger evidence reaches tick10031/day7. P8 hunger
  metadata passed, but direct review of32 PNGs required revised wording. P9
  qualifies the death-time snapshot; all32 recaptured KO/EN images at1.0/1.25
  pass focused readability review. This is not full UI acceptance.
- Preserve P8 full-capture FAIL (four stale hidden-kind53 expectations and six
  early missing cases), and P9 full-capture FAIL after30days (13/15 cases;
  hunger Why and pot missing). The modal-obscured first capture stays rejected.
  The repaired harness clicks the actual migrant Later button and verifies no
  tick or wave change; full2 recaptured46 PNGs without the obstruction. Focused
  hunger2 (32 PNGs) and pot1 (3 PNGs) complete the scoped15-case composite;
  pot1 is disclosed format13-fixture UI/migration evidence, not a natural run.
  All81 PNG hashes and27 common product inputs were verified. Independent
  visual reviews retain the full2 missing cases and placeholder-art limitation.
- Add KO/EN labels for cooked, novel-group and cooked-novel food facts exposed
  by native Why input. The native rerun passes with18 screenshots. Identity9
  passes summary, Chronicle content, raw samples and determinism before P9.
- P9 `5c7e05e677cebda16fea5825f88d83561acd9d2d` passes fresh33/33
  performance pairs (zero invalid; allocation/C3 pass). Calibration4/4 is complete
  and frozen; candidate held-out1296–1327 completes32 worlds at72 days.
  Calibration3→4 is PASS_OBSERVED_ONLY, not full-state/internal-action identity.
  BASE comparison now fails survival/cooked share; story and final48-step gate
  remain pending. Publication is blocked.
- P10 observer correction (`bd799460c`) is restricted to seven tools: the BASE72
  entrypoint, runner and tests, successor proof and tests, and gate source/evidence
  adapters. Preserve the original BASE observer72 startup failure before simulation.
  A distinct authenticated BASE-library adapter passes seed0 qualifications at48
  and72 days; this is not BASE held-out or gate acceptance. Preserve original P9
  freeze/candidate receipts, runner/scorer, policy and bars; no fifth calibration.
- Mind continuation replays changed numeric facts only when every authored
  predicate keeps the same truth value; reads, errors, cadence and per-person
  cache capacity remain unchanged. P7 passed fresh paired performance;
  the subsequent P8 evidence source requires its own fresh verification.
- Colony eating and food alerts read actual items. Steward cooking reconciles
  accepted order ownership while preserving player edits. Chronicle visibility
  admits supported kinds through explicit data entries.
- Active food actions retain their physical owner through movement; winter
  reserves require food that lasts through winter. Preservation gets its own
  deficit budget and keeps the selected eligible workshop. Prepared cooking
  can request daytime heat backed by actual fuel; see ADR 0053.
- Boolean food availability avoids destination sorting, and job eligibility
  rejects incompatible states before checking food needs. Bundled mind policy
  text is borrowed by the compiled program while saved/dynamic text stays owned.
- Loose-haul searches discard stale positive sightings when a whole item spec
  has no storage destination, allowing the existing global absence proof to
  suppress repeated searches without changing job selection.
- Actual pot-scroll and hunger-cause-chain captures supplement the phase and
  food UI evidence; the current contact sheet contains twelve disclosed shots.

### Removed
- Colony authority of the V7 abstract food counter; the baseline path remains
  separate and requires fresh identity verification.

This entry records implementation, not acceptance or publication. Preserve the
calibration1 survival failure and earlier valid performance failures. P7 passed
33 fresh performance pairs; calibration3's24 files were byte-identical to round2,
with cooked share and winter stores still7/8. P8 intentionally changes historical
evidence, Chronicle identities and full-state fingerprints without policy tuning.
Its uncommitted source passed497 system tests and authentic old13 migration checks;
P9 subsequently passes fresh performance and completes final calibration/freeze
and candidate held-out. The original BASE observer CLI rejects72 days before
simulation; qualified adapter subsequently completes BASE held-out with acceptance FAIL.
Story comparison is now complete; full-gate results remain pending. No publication SHA is claimed.
See [M6A_DECISIONS](docs/v8/m6a/M6A_DECISIONS.md) and
[M6A_REPORT](docs/v8/m6a/M6A_REPORT.md) for retained evidence and limitations.

## M-UX2.1 최종 게시 — 오너 수용 조건 기록

**M-UX2.1 수용·게시: STRICT_PASS.** 전체 gate 소스와 먼저 게시한 제품 소스는 [ff6af820a](https://github.com/hyunlord/new-world/commit/ff6af820aa1fb4e2d894fa7e4e814bdf897a7868)다. 이 뒤의 문서 전용 후속은 **NOT_FULL_GATED**이며 새 전체 gate 실행을 주장하지 않는다.

원래 strict stall 결과와 모든 실패 영수증은 보존했다. ISS030/#515와 자연 재굽기10.493ms/4ms 목표 미달 ISS347/#658은 OPEN이다. 이번 stall 예외를 자연 재굽기나 M-CORE side64에 확대하지 않는다.

근거: [gate](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/full-gate/gate.txt) · [terminal](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/full-gate-terminal.json) · [수용 판정](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/candidate-waiver-audit.json) · [런타임 동일성](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/docs-runtime-equality.json) · [원격 확인](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/source-publication.json). raw gate exit=0; raw 결과를 수용 판정으로 덮어쓰지 않았다.

원래40단계 네 실패 중 폭 초과는 EN 제목의 최소 폭 때문에342local×1.25=427.5screen px가 되어 재현됐다. 제목 줄바꿈과 실제 헤더 높이 반영으로420px·반 화면 높이 상한을 유지했다. 나머지 세 열기 실패(top why tool/scale1.0/scale1.25)는 수정 전 EN 재현에서도 통과했으므로 원인 해결을 주장하지 않는다. 실패 당시 EN·열린 연대기·빈 기록 토스트는 보존하며 외부 입력/카메라 상태 가설은 미확정이다. 원래42검사는 byte-identical, 추가 EN/KO53검사씩과 원래 독립42검사 통과 근거를 별도로 기록한다. 성능 개선이 입증되지 않은 Topbar 변경을 되돌렸고 #657 배치 수정은 유지했다.

집중 검증: [입력/제목/닫기/폭/높이](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/why-product-verification.json) · [#657 정보창 비겹침](/Users/rexxa/work/mux21-data/resume-20261029/continuation-0050/why-code-visual-review.json). 이전 FPS7/7을 보존하며 이 문서 추가가 새로운 FPS 측정이라는 뜻은 아니다.

00:50KST 오너 조건: 이번 패스에 한해 zoom별 완전·유효한 평가 창에서 50ms 초과 프레임은 최대 2개, 최대 프레임 시간은 60ms 이하이고 캡처 오류는 0이어야 하며, 다른 45단계는 모두 통과해야 한다. 기간·순서·틱 진행·원시 해시·캡처 및 호스트 유효성 검사는 유지한다. 원래 strict FAIL과 raw exit는 보존한다.

이번 실행 waiver 사용 여부: **미사용 — STRICT_PASS**. raw 결과와 별도 수용 판정이다.

| 최종 zoom | 평가 시간 | 최대 ms | >50ms 프레임 목록 (elapsed / interval / tick / ticks_advanced) | strict 결과 |
|---|---:|---:|---|---|
| 1× | 300.000148s | 49.313 | 없음 (0개) | PASS |
| ½× | 300.007146s | 46.243 | 없음 (0개) | PASS |

각 zoom의 >33ms/분은 `[1,0,0,0,0]`. 캡처 오류0, raw complete=true, wrapper exit0. 시작 가능 구간과 전체 캡처 관측 모두 PASS; 최대 load1=4.572754, 다른 Godot/빌드 없음. 관측 간격 최대1.104s이며 정확한 arm 시작 시각이나 subsecond 활동 부재를 주장하지 않는다.

| 소스 / topbar 상태 | 1× >50ms 수 / 최대 | ½× >50ms 수 / 최대 |
|---|---|---|
| e47ee10d8 / 원래 topbar | 1 / 50.018ms | 0 / 47.588ms |
| 99a35a8c2 / theme 변경 | 1 / 50.768ms | 0 / 47.121ms |
| ff6af820 / theme 변경 되돌림 | 0 / 49.313ms | 0 / 46.243ms |

이전 e47 초과 프레임: elapsed34.534225s,50.018ms,tick361,ticks_advanced=1. 이전99 초과 프레임: elapsed34.537230s,50.768ms,tick361,ticks_advanced=1(실제 sim tick 1개 진행). 99에서는40단계 실패 때문에 waiver를 적용하지 못했다. theme 변경은 초과 프레임 수를 줄이지 못해 도움이 입증되지 않았고 #657에 필요하지 않아 되돌렸다. 이번0개 결과는 단일 관측이며 되돌림의 인과적 개선이나 stall 해결·재현성을 입증하지 않는다.

프레임 표에는 elapsed, interval, tick, ticks_advanced를 보존한다. 이 단일 실행 비교만으로 stall 원인이나 개선을 입증했다고 주장하지 않는다.

이하 실패·진행 기록은 당시 이력이다.

## M-UX2.1 D22 repair — 2026-10-29

### Changed
- Bound the causal popup title by wrapping; budget body height from actual header/theme dimensions. Preserve420px screen width, half-screen height and existing explicit-input/drag rules. Preserve #657 inspector separation.
### Added
- Explicit EN/KO coverage inherits the unchanged42 Why checks and checks supported1/1.25/1.5 scales, title and close-button fit.
### Removed
- Unmeasured HudTopbar color-invalidation optimization and its61-line optimization-only test, per00:50 owner direction. Historical code/tests remain in99a35a8c2; no marker/Rust changes. Full gate pending on the final repair commit; D21 raw failures remain below.

## M-UX2.1 D21 — 전체 게이트 실패로 미게시

**BLOCKED / RED / NOT_PUBLISHED — 최종 전체 gate 44/46 PASS, 40·41단계 FAIL.** 전체 gate 소스는 `99a35a8c2a28b20858f40833a04355399d4f83a6`이며 2026-10-28 21:55:49–23:44:48 KST 실행의 최종 exit는1이다. 이후 로컬 문서 전용 후속은 **NOT_FULL_GATED / NOT_PUBLISHED**다.

21:55KST 오너 지시의 예외는 (a) 다른45단계 전부 PASS, (b) 각 zoom의 평가 창에서50ms 초과 최대2프레임 및 최대60ms 이하, (c) 완전·유효한 영수증과 캡처 오류0을 모두 만족해야 한다. 이번40단계 실패로 (a)가 성립하지 않아 **NO WAIVER**다. 수정·재실행·게시·이슈 폐쇄 없이 중단했다. 목표4시간/하드5시간, 보수적 마감2026-10-29 02:52:54KST(17:52:54UTC)를 사용했으며 deadline 강제 종료가 아니다. [오너 지시 초안](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/D21-owner-note-draft.md) · [실행 예산](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/plan.json).

40단계 `mux2_why`:42검사 중4실패(raw exit1). 현재 캡처의 EN·열린 연대기 상태와1.25배 폭427.5px를 관측했으나 외부 입력 인과는 미확정 가설이며 실패를 무효화하지 않는다. [실패 진단](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/why-failure-diagnosis.json). 41단계는1×50.768ms로 원래 strict 기준 FAIL, ½×47.121ms PASS; 원본 raw FAIL과 wrapper exit1을 보존한다.

| zoom | 이전 e47 >50ms 개수 / 최대ms | 이번99 >50ms 개수 / 최대ms | 이번 초과 프레임 elapsed초 / intervalms / tick / ticks_advanced |
|---|---|---|---|
| 1× | 1 / 50.018 | 1 / 50.768 | 34.53723 / 50.768 / 361 / 1 |
| ½× | 0 / 47.588 | 0 / 47.121 | 없음 |

HudTopbar 중복 테마 무효화 방지 후1× 초과 개수는1→1, 최대는50.018→50.768ms다. ½×는0→0, 47.588→47.121ms다. 이 관측으로 stall 개선이나 원인 해결을 입증하지 못했다. [전후 비교](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/e47-vs99-stall-comparison.json).

**입장 부하 감사 PASS(보수적 시작 구간 관측).** 두 순차 arm의 가능한 시작 구간 전체를315회 관측으로 둘러싸 확인했으며1분 최대 부하4.4741<8, 다른 Godot·cargo/rustc 없음이다. 정확한 arm별 UTC를 추정하지 않았다. 후반14:41:57UTC의1분 부하11.6421도 보존한다. 완전한 캡처·오류0과 시작 조건은 확인되지만 실행 내내 저부하였다는 뜻은 아니다. 실행 전체가 조용했다고 주장하지 않는다. 후반 부하 상승 원본을 보존하며 시작 시점 조건과 실행 중 안정성을 구분한다. [시작 구간 감사](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/step41-start-validity.json) · [실행 중 관측](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/step41-validity.json).

[46단계 원본](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/full-gate/gate.txt) · [종료 영수증](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/full-gate-terminal.json) · [예외 불가 판정](/Users/rexxa/work/mux21-data/resume-20261028/continuation-2155/99-waiver-audit.json). 필수 FPS7/7, 최신24개 요청 화면과 이전 실패 근거는 유지한다. 자연 재굽기10.493ms/4ms 목표 미달도 유지한다.

닫은 이슈 없음. ISS030/#515, ISS343/#638, ISS344/#655, ISS345/#656, ISS346/#657, ISS347/#658 모두 OPEN이다. 원장347행/fixed203/open111/deferred31/won't fix2 유지; 게시·폐쇄 링크를 만들지 않는다.

이하 이전 기록은 당시 이력이다.

All notable changes per pass. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Older history (pre-V7, V7, revitalize passes 1–21, art passes 1–13b, world-model
WM-1–6) is summarised in [docs/HISTORY.md](docs/HISTORY.md); the full record is at
tags `v7-final-sim` and `v7-final-art`.

## M-UX2.1 continuation — 2026-10-28 16:15 KST (final gate pending)

### Changed
- Preserve the valid 45/46 gate result (step41: one 50.018ms frame); guard redundant topbar theme invalidations with a 20-check regression, recapture UI, and require another full gate. Timing benefit remains unverified.
- Restore standalone legacy performance mapping and dispatch UI validation from its bound caller; add extraction/delegation/failure regressions.
- Admit UI successor report-only perf/nav repetitions without leaking P7 acceptance mode.
- Reserve inspector space in warning/draft roster layout; recapture Korean1.0/1.25 inspector/chronicle/defence with actual nonoverlap assertions.

Marker and simulation paths unchanged; owner retains seven FPS bars. Full gate/publication pending; original failed attempt below remains preserved. Natural rebake10.493ms remains open.

## M-UX2.1 resume — 2026-10-28 (red gate, blocked, not published)

### Added
- Exact marker geometry/cache/presentation regressions and real seed0 Korean inspector, chronicle and defence capture tooling.
- Owner-approved published-UI successor gate adapter: exact runtime identity, retained historical failures, fresh paired standing comparison and deadline/overlap evidence. It does not extend M-CORE's performance exception.

### Changed
- Quarter markers cache placement at stable tile targets and solve maximal free-space intervals; current leaders, colors, glyphs and picking remain active.
- Owner chronicle kind visibility comes from `assets/ui/chronicle_feed.json`; personal records and Why remain available.
- Defence toast polling follows the chronicle cursor independently of the ordinary action sequence. Composed Korean tool-quality text preserves word boundaries.

### Removed
- Unused production marker occupancy helpers; the original implementation remains frozen in the regression oracle.

All seven required release FPS bars pass on b0401ca2e; final runtime audit confirms equality with gate source6ed4e1996. Natural quarter rebake is10.493ms maximum per frame, missing the4ms aim. Final gate steps1–15 exit0, but step16 fails with one NameError(root) in405Python tests. Step17 was interrupted;18–46 and final GPU recheck are NOT_RUN. Legacy step12 perf exit0 lacks per-repeat admission evidence and is not fresh acceptance. Stop-on-red terminated only the owned process group; terminal actual/wrapper-15, deadlinefalse. No repair, retest, regate or publication followed. All owned issues343–347 remain OPEN; remotes main/wip remain3814828c. This closeout is report-only, NOT_FULL_GATED.

The original blocked record below remains historical. Current acceptance and publication evidence is recorded in `docs/v8/mux2_1/MUX21_REPORT.md`.

## M-UX2.1 — 2026-10-26 (blocked, not published)

### Added
- Common historical FPS instrumentation and quarter-zoom diagnostic attribution in `tools/v8/mux21_fps.gd` and `mux21_profile.gd`; independent historical builds, explicit census ranges and provenance checks. Strict parser/FFI and short windowed execution checks pass; these are not acceptance FPS evidence.
- Regression issue ISS-343 / GitHub #638 and the Korean incomplete report now preserved at `docs/v8/mux2_1/MUX21_BLOCKED_20261026.md`. First full capture is invalid at load6.80→13.05; valid comparisons0/12. Contended BASE marker refresh averages25.053ms, a diagnostic candidate only.

### Changed
- No production renderer/UI or simulation changes. Repeated shared-host load blocks required comparisons and bisection; full gate and publication remain unperformed. Preserve all original thresholds, failed attempts and unchanged remote BASE.


## P7 최종 게시 확인 — cb162f3c

- **M-CORE P7 수용·게시 완료:** [cb162f3c638ab9569dd7127e5dee7d38c5d3927f](https://github.com/hyunlord/new-world/commit/cb162f3c638ab9569dd7127e5dee7d38c5d3927f)에 전체45/45 exit0 및 terminal0이 귀속된다. v8/wip·v8/main·v8/core-review 원격 SHA를 journal에서 확인했다. 측정 런타임은 `826a7ecd9e38ca3fc1fff253baa0933aee593022`이며 문서/검증 도구 HEAD를 새 런타임으로 표시하지 않는다. side64 평균/p99 raw FAIL만 P7 JUSTIFIED, 다른 standing/C3 PASS다. 이 문서는 게시 후 docs-only 후속이며 자체 전체 게이트·새 런타임 빌드·후속 문서 SHA의 게시를 주장하지 않는다. 다음 단계는 M6 신석기다.
- 이슈 #639/#640/#641/#643/#644/#645의 실제 CLOSED readback을 확인했다. #642/#646/#647/#648 및 잔여 범위는 이 승인으로 닫지 않는다.

## M-CORE performance repair — 2026-10-27 (in progress, not published)

- Planner P-1–P-6 resume repair after the original p8 failure: ordinary red gates require diagnosis, correction and full re-run. The original failures below remain historical evidence. Required performance is standing step25 without justification plus C3 time ceilings; the mind/old0.5 ratio remains a target. Timing requires each interleaved repeat to start at1-minute load<8, with all three loads retained.
- Preserving commit p12 `1ca297b82` passes ten literal colony summary hashes, the exact D26 canonical outcome/why comparison and baseline identity. Valid candidate8 timing still fails the standing bar, invoking the separately validated planner P-3d fallback (D30).
- The scheduled candidate retains validated active ownership between agent-phased eight-tick full evaluations, with immediate incumbent/critical/finish guards and real effects every tick. It preserves initiating causal IDs without fabricated scores/witnesses; policy157nodes and scores stay frozen. Compact guard caching, batched lifecycle writes and metadata/history reuse reduce redundant work.
- Candidate14 preserves the scheduled calibration summaries while caching exact guard paths, leaving scratch untouched on exact hits, and acknowledging verified untouched primary snapshots. Core83/runtime-save168 tests, strict clippy and default release pass; final paired session passes N1000/N2000 and C3 but fails required n200_side64 mean/p99; publication remains blocked. Alias/invited/replay refresh fallbacks remain; the cache is derived and cold after load.
- Exploratory candidate2 shadow passes OFF2031192/2041927 and ON1684600/1692967, with independently reviewed categories, control identity,16live guard replays and13primitive adapter cases. Core53/runtime118 tests and strict clippy pass. These exploratory captures remain historical. Final committed826a7ecd round2 shadow and fresh held-out1264–1295 outcomes/why now pass, with exact frozen-source and independent review receipts. The final33-pair session fails required side64 mean1.348105/p991.314991 versus BASE; full45 gate stopped22:41:15KST for the22:43 hard stop: INCOMPLETE/wrapper143, steps1–24 exit0 (step12 timings INVALID), step25 interrupted,26–45 NOT_RUN. No publication or stall waiver is claimed.
- P-5 report-only diagnosis records all48chronicle kinds and explicit unknown ancestry; story-depth instrumentation follow-up ISS341/#647 remains OPEN. See CORE_STORY_DIAGNOSTICS and CORE_DECISIONS.

## M-CORE — 2026-10-26–27 (final FAIL, not published)

- Final p8 gate `44e0a0266c085d409c16c77f4a2a0181b8a2a750` completes42/45,exit1 in7012s (Oct27 04:02:02–05:58:54 KST). Failures:25 bench,41 native stall,45 core evaluation. Both stall arms complete;1×max91.652ms/two>50ms fails,½×max49.522ms/zero>50ms passes. Isolation42/data-only43/shadow44 pass. Goal-directed stop/report: no tuning, waiver, retry or push; worktree/evidence retained and locally fixed issues remain remotely OPEN (D24).

- Final performance is valid FAIL:33 accepted pairs/66 members, invalid0, admitted load4.1201171875–7.06201171875. N1000 tick2.082979→19.927196ms (×9.566682), mind/decision×13.150984; N2000 tick38.421873ms. Twelve standing1.1 regressions and both C3 time ceilings fail; the two CORE report-only bars also miss. After-build memory C3 passes; synthetic full-ring9060.066667B/person is a separate report-only miss, not natural occupancy. No waiver: publication BLOCKED, ISS339/#645 OPEN, full45-step gate pending (D23, CORE_PERF).

### Added
- Owner contract at `docs/v8/core/CORE_GOAL.md`; isolated branch from published M-UX2 `9855bd082ad88a4c49296410f206f148d98c4df9`.
- Measured decision/seam inventory: 91 semantic rows, 247 observer keys, 11 complete groups / 66 worlds, explicit zero counts and admitted inclusive costs in `docs/v8/core/CORE_INVENTORY.md`; evidence and sequencing decisions in `CORE_DECISIONS.md`.
- Approved depth roadmap preserved verbatim from Appendix A in `docs/v8/DEPTH_ROADMAP.md`.
- Off-by-default `perf_arms` observations with 247 runtime keys, primary/twin isolation, zero-hit rows and strict complete-fixture aggregation. Inclusive costs remain diagnostic, not quiet performance evidence.
- `worldsim_probe story-yield` schema 2 measures verified cause edges and distinct observed kind paths per calendar year, retaining missing-ancestor diagnostics and partial-year exposure. Twelve focused tests and a two-world 25-day ordinary-probe fingerprint control pass.
- Separate CORE outcome scorer for matched BASE/new-brain worlds and exposed-only cold-snap arithmetic; ten tests and synthetic CLI controls pass. Receipts bind both scorer and validator files. Held-out seeds have not been run.

### Changed
- P6 production switch committed locally as `fbc9a9babc9bb5df1d06ca1e655901e480521f66`, frozen policy unchanged. Committed p7 `be12050c951dfb025f3440d34b657eec0663b817` isolates the legacy selector in `runtime/baseline/decision`, separately removes dead colony gates/job seam and retires the live old-shadow runner; external freeze-4/p5 source and binaries remain. Two-file pure-move hashes and six preserved-body fuel regressions on the real mind pass. Final systems309, default/feature focused19+2+6, perf observer4, isolation source/registration4, formatting and strict Clippy pass; independent scoped review approves, and post-isolation capture now passes: 228,748 baseline values/zero differences, 64 chronicle files/19,683 entries equal excluding git_sha, nine OFF and ON summaries equal to the switch capture; ON determinism PASS (D20). P7 is committed locally. Optional `sim-baseline` crate dropped to avoid an additional shared-helper/registrar split; neutral mechanics remain shared (D20).
- Planner correction (2026-10-26 22:00 KST), recorded in CORE_DECISIONS D10: timing admission is 1-minute load <8 before every repeat with all three load averages recorded; comparison binaries must be interleaved in one session. Earlier contended arm timings remain INVALID. Three high-load windows 15 minutes apart permit non-timing work before final measurement.
- ROADMAP schedules M-CORE and M6–M11; superseded M6-finalization/M-PERF rows remain as history. VISION carries the approved v1.0 definition and retains the previous definition.
- The initial default and feature measurement-tool binaries match BASE on 228,748 baseline values, 64 chronicle files, raw samples and all nine OFF fixtures; both ON two-seed 24-day controls match, as does the feature eight-seed 48-day control. The corrected final-tool binary also passes the full baseline/OFF and ON 24-day comparisons. Mind modules and authoring records are implemented; final round-4 shadow-stage acceptance is 99.913210% OFF / 99.805452% ON, zero unexplained categories and zero residual port defects. Earlier round-1 FAIL and round-2 not-accepted results remain in CORE_SHADOW. The admitted BASE design share is s=0.699002982 at N1000; the total-tick ratio bar is 0.700498509 and mind/old-decision bar is 0.5, neither an achieved improvement. Production registration is switched in the working tree and its captures are complete; the switch is committed as p6; post-isolation identity also passes. Final paired performance, held-outs, native UI, story comparison, full gate and publication remain pending.


- Production colony registration and decoded-save routing now use the mind while baseline retains the old selector (CORE_DECISIONS D19). Switch validation passes 310 systems, 11 command and 7 full-save tests plus formatting/Clippy. The completed capture chain exits 0: baseline compares 228,748 values with zero differences, 64 chronicle files / 19,683 entries equal, and equal raw digests; all nine OFF fixtures have exact coverage with zero violations; the ON two-seed ×24-day probe reports DETERMINISM PASS. Evidence: `/Users/rexxa/work/core-data/switch-capture-1.log`, `switch-safety-1/`, `switch-safety-1.log`, `switch-steward-1/`, `switch-steward-1.log`, and `switch-dev/`. Colony changes after the switch are not claimed byte-identical to BASE. These captures are not held-out, timing or full-gate acceptance; p6 is committed as `fbc9a9babc9bb5df1d06ca1e655901e480521f66`; publication remains pending.

- Narrow external BASE Cargo.lock provenance validation retains immutable manifest/pin and original ancestor/equal-Rust-tree rules; all 15 validator fixtures pass after preserving initial RED/path-alias failure. No BASE rebuild, measurement or performance acceptance follows (`core-data/final-perf-plan.md`, D20).

- Final p7 features[] build and held-out/story capture chain complete (all seven exits0). All outcome bars pass, retaining seed1238 wolf deaths BASE0→mind3 and distinct cold exposure denominators17/19. Why coverage469721/469721 and strict critical12159/12159 passes. Story is reference-only MEASURED:64world-years each, entries7676/19722, zero deep chains, missing ancestry121/125; no story-quality or numerical acceptance claim (D22).
- Native UI02 REVISE is retained; native03 now passes independent pixel/integrity review of14 real PNGs after Why-locale and MindChoice47 repairs. Hunger/threat transitions, unchanged input hashes and EN/KO critical feed verified; one candidate per popup and2–3line summary wrap limit the claim. Chronicle RED10, intermediate fixture failure1 and finalGREEN12 retained; strict5files/FFI60 pass. ISS337/338 locally fixed, GitHub643/644 OPEN until publication. Final performance, full gate and publication remain pending.

### Fixed (working tree, not published)
- Routine cooldown fallback and invitation-preview boundaries (ISS-333), and Idle+Job presence versus ownership/release predicates (ISS-334), with preserved RED/GREEN evidence and final round-4 shadow audit. The narrow selected-node/AgentId gather-quarrel RNG correction (ISS-335) retains baseline RNG and port effects; measured colony exposure remains zero. Fixes are in local unpublished p5 `0ef68a1d2b6eb946e150963071b2e623fa58d4b0`; GitHub #639/#640/#641 are registered and OPEN pending publication. Broader ISS-048/#524 debt and historical ISS-132 are unchanged.
- Completed full-runtime calibration candidate on seeds 0–7 ×48 days: six outcome bars 8/8, cold-snap fuel 5/5 exposed (3 unexposed), determinism PASS, reason coverage 135,368/135,368 and critical choices 2,984/2,984 with zero failures. Policy frozen before held-outs; these are calibration results, not final acceptance or publication.

## M-UX2 — 2026-10-26 (p18 published under owner decisions)

- Added: owner playtest contract preserved first at `f2103ad47`, isolated `v8/mux2` worktree, strict visibility/stall and defence/flee regressions. Initial defence regression fails3/3; after repairing one missing-health fixture, all5 flee cases fail on actual behavior. Original failed runs remain recorded. No acceptance or publication claim yet.
- Records: scope, frozen dependency input and unchanged acceptance bars are in `docs/v8/mux2/MUX2_DECISIONS.md`. Prior M-UX failures remain historical evidence.

### Added
- M-UX2 Korean progress report, per-commit file inventory and twelve-panel evidence sheet; failed acceptance and unpublished remote state are explicit.
- Independent default-on steward defence, fast approach response, player-intent protection and deterministic physical-weapon assignment. Save11 freezes v7–10 layouts; Chronicle46 carries actual batch count. Focused defence17 plus2,058 exhaustive matching cases, fingerprint1, actual v10 migration1 covering4saves and legacy-wire1 pass; full gate and natural-world acceptance remain pending.
- Opt-in immutable M-UX2 observation, exact transient fatal-animal provenance, physical-wall housing checks and paired ON/OFF scorer. Observer4 and scorer14 focused tests pass. Both32-world arms must match frozen provenance; only ON thresholds govern acceptance. No held-out results yet.
- Optional native/script frame profiling, including system/prune/snapshot-freeze timing; simulation never reads it. The original debug baseline fails the stall bar at both zooms; no improvement claim yet.

### Changed
- Published p18 [`b19f91b15f8ad1b4f6b140b17d0d7960e895a4cd`](https://github.com/hyunlord/new-world/commit/b19f91b15f8ad1b4f6b140b17d0d7960e895a4cd) to both v8/wip and v8/main under owner D-A..D-C. Original failures remain historical; p16 owns the41/41 full gate. p19 records publication/registry receipts only; its documentation checks are attributed separately to the root verification run. Non-forced worktree removal failed because only untracked .omo/ and graft/ remained.
- Owner D-A..D-C corrects cold-snap acceptance to exposed worlds: frozen ON20/20 PASS alongside original20/32 FAIL, without rerun or policy change. The1000-person half-scale35.98FPS target moves to M11 (ISS332 open); all four fresh measurements are valid (N100/half164.882764487796; N200/half119.291035278699,full225.75111993954,quarter35.1016343917384), and publication requires N100/half≥60FPS. Retain rebake7.239ms, prior stall failures and ISS030 OPEN. Technical gate remains p16 41/41; no new gate/publication claim. Earlier blocked entries retain their historical contract context.
- Final technical gate on p16 `b530eb26d43ef99bb426ad3e454b294875dc230b` passes41/41,status0 at15:53:08KST, with fresh final-step stall capture and5,891 unchanged input hashes (D24). Both zooms pass the original bar; ISS331 is scoped process/fixed. Previous gate/capture failures remain. Held-out fuel20/32<24/32 and valid FPS10=35.982133928869<60 keep final acceptance BLOCKED/NOT_PUBLISHED. Subsequent p17 records are documentation-only and are not a new full-gate run.
- p15 gate ends40/41,exit1: step23 rebuilds the debug bridge after stall3 capture, and step41 correctly rejects its changed hash (D23,ISS331 OPEN). Default stall capture now occurs after all builds before strict verification; explicit receipts remain verify-only. Four order/failure regressions move RED4→GREEN4; full rerun is pending. Stall3 PASS remains limited to its captured binary; FPS10 and held-out failures still block publication.
- On p15, independently audited stall3 passes both arms:1×max45.363ms/bins1,2,2,2,1 and half49.829ms/bins1,0,2,0,1, with zero>50ms. Startup3.828/4.329s and all earlier failures remain retained; half has0.171ms headroom, with no causal cache-removal claim (D22). Valid FPS10 still FAILS at35.982133928869; natural rebake NOT_MEASURED. p15 full gate fails40/41 on binary binding, p14 remains40/41 exit1, and FPS/held-out failures block publication.
- Stall2 completes on p14 but remains FAIL:1×45.759ms/>50=0/bins1,1,0,0,2; half108.817ms/>50=5/bins5,0,3,2,0. Reject tree caching for no demonstrated getter benefit, not a proved causal regression (D21). After the p14 full gate (40/41 steps, exit1 solely failed stall receipt), restore all six candidate paths exactly to p13; retain capture fixes and original oracles. Candidate-specific probes are removed with the candidate, not to turn a failed test green. Post-removal Python191, fmt/clippy/debug bridge and docs/schema pass; full gate and fresh normal-debug stalls remain pending. No acceptance is claimed.
- Historical p14 candidate (later rejected by D21): retain the view-side tree conversion candidate with native 2/2 and actual Godot 22/22 frozen-dictionary checks; keep failed controls (D19). Reject/revert owner classification reuse despite 115 functional checks: valid FPS8=36.926600998528 shows no observed improvement over FPS5=37.2035. Its production/oracle/gate changes are removed and tested files remain external. Existing owner99/extent75 and all original oracles plus the actual tree probe remain; post-revert Python73 (16.741s) and all original oracles plus the tree probe pass; valid FPS9 also FAILS at37.0299790343991 (2,222 matching rendered frames/60.005435s,load7.175→6.294,topmost/visible/focus true,debug restored). The single foreground pair does not establish statistical significance. Tree stall acceptance and full gate have not run; held-out fuel20/32 remains binding FAIL.
- Fix capture rendering observability and window continuity (ISS330, D20): primary post-draw counts, Engine comparison, boundary window evidence and windowed/topmost capture retain all durations and thresholds. Focused Python73 passes in16.750s; valid FPS8 maintains2,216 matching rendered frames but FAILS60FPS at36.926600998528. Preserve FPS7 zero-draw failure; this is a capture-process fix, not performance acceptance.
- Align the live bridge API regression with the current `bridge_api_mux2.txt` inventory already used by gate step 13 (ISS329, D18). Only its docstring and expected-list path change; exact export equality, historical inventories and removed-API checks remain intact. Retained baseline: 204 tests / 1 failure in 30.393s; rerun: 204 tests OK in 28.598s, exit 0. No production API or policy changes; full gate remains NOT RUN.
- Gate evidence accepts the genuine format10 scene manifest with strict identity checks and preserves failure exceptions across lock context managers (D17). Original stall failures remain failures.
- Renderer/tooling p9 candidate: bounded label/extent placement, geometry caches, actual lit warmup and append-only bake evidence. Why42 and immutable text1625nodes/22PNGs pass scoped checks; independent UI review now passes22images. DDA/cell-reuse experiment is reverted/rejected despite222focused checks: valid FPS5=37.203518943 shows no observed benefit over FPS4=37.9236362595418. Failed runs remain external; no DDA fixture/reference ships. Post-revert37Python tests and all pre-experiment oracles pass; final5minute stalls and full gate remain pending. Frozen64world held-out is VALID/FAIL (ON fuel20/32<24); publication stays blocked. Separate engine_ui_facts6→7test-only correction passes9tests; original full preflight failure retained (D16).
- Native p8: frozen House/Bills/input/navigation optimization comparison preserves228,748 baseline values (0differences),64Chronicle files/19,683entries (except git_sha), and all9colony summaries. Independent dirty-nav counter controls correct an eager-cache discrepancy; focused heap/navigation references pass. Optional phase telemetry is diagnostic only. Current-policy migration of9genuine format6–9 files passes; historical-future0PASS/4FAIL remains separately attributed, not waived. Native workspace checks are in progress; final runtime/full-gate/held-out acceptance remains pending (D15a).
- Causal explanations open only through explicit Why/Alt actions, fit a compact anchored panel and use an empty-result toast. Korean text wraps by words with visible alert counts; saved defence settings and causal event categories are localized. Windowed input30/text1652 and independent two-scale visual checks pass, with prior failures retained.
- Half-scale keeps route-I figures; quarter markers have bright light/household/dark rings. Coincident figures gain non-obscuring counts and inspector cycling. Candidate5 passes eight immutable-input GPU scenes and independent visual review; marker21/coincident17 and selected/drafted21 checks pass. Current-policy scenes and 1,000-person FPS remain pending.
- Housing now requires a constructed perimeter and actual door; natural terrain cannot satisfy the physical-house target. Built-space job eligibility reuses the existing actionable sleep threshold and real bed availability, preventing exhausted workers from reserving work they immediately cancel. Housing/steward14+10, sleep6 and fuel11 focused tests pass. Calibration2 reaches8/8 physical houses and protects all4 exposed cold-snap worlds; unexposed4 remain failures in the fixed denominator, so the calibration aggregate remains FAIL.
- Avoid repeated house reservation search after workshops exist and cache deterministic workshop sort keys. Frozen before/after binaries preserve all228,748 baseline values,64 Chronicle files and all9 steward-OFF colony summaries;16 controlled reference scenarios also match. This does not establish the final frame-time bar.
- Flight chooses reachable safe roofs using actual routes and speeds, rechecks every30ticks, and uses a defended hearth only as fallback. Pending bites cannot kill a person after roof entry. Flee/wildlife24 focused tests pass.
- Fuel hauling precedes competing work at the worker's same Haul priority while preserving higher priorities, Haul=0 and existing jobs. Historical seed5 reproduced90loose fuel with reachable capacity and repeated Hunt/Chop selection; expanded regressions change4fail/7pass to11pass.
- These are intentional colony-policy changes: expect different orders, survival, fuel stocks and colony fingerprints, including OFF colonies affected by flight/hauling. Baseline identity and broader comparisons remain pending; do not call them behavior-preserving.

### Removed
- Rejected M-UX2 tree conversion cache and its candidate-only probes/checker tests. Six paths restore p13 exactly; original tree schema, renderer checks and all mandatory acceptance bars remain. Candidate source/evidence is preserved in p14 and external artifacts.

## M-UX + REVIEW — 2026-10-25 (in progress)

- Removed (C candidate, verification ongoing): eight unused wood-frame helpers and the127-line legacy ArtSpriteLibrary plus UID. Live daylight lookup, all15 world_0 UI bindings, assets and V7/baseline remain. See D46/C_CLEANUP_VERIFICATION.md.
- Stage B gate2 passed36/36 at5e20c65a1d52ba2a96a6e524614d3a7679f31a44 and both wip/main were verified after fast-forward publication; gate1 failure remains recorded.

- Changed (B gate repair, test-only): preserve the first full gate failure (31/36, status1 at60f337169), align five stale fixtures with the current catalog/API and explicit bootstrap. Three focused Rust tests, Python133, rebuilt Locale runtime/strict and workspace clippy pass; product behavior sources remain unchanged. A clean full rerun is required before publication (D45, ISS305/306/308–310).

- Changed (B5, focused Rust, windowed path and recapture verified; full stage gate pending): versioned flora selects and persists actual tree wood material; felling and aligned bridge/tree/stump/canopy reads share it. Format10 freezes explicit format9 migration and retains historical tree oak. D44/ADR0044 define intentional material and old-save visual differences; ordinary chop/haul exposes the original stump and actual pine/oak walls in six windowed captures; no blind species or owner approval claim.

- Changed (B4 H, focused and recapture verified): hunters keep stockpile priority and otherwise carry meat through the ordinary haul path to legal live-hearth ground. Both pickup and travel validate actual item specs and destination conditions; phase1 controls4/expected failures3 become23 final boundary/save/replay passes, with33 existing regression passes. Original baseline identity is unchanged; nine OFF recaptures have two literal-equal summaries and seven retained intended-delta sets, zero invariant violations. Calibration8×48 is VALID with1665 crafts; all107 natural haul terminals remain UNRESOLVED, not successful-delivery proof. Full B gate remains pending; the frozen four-arm heldout later passed the registered F4a/F9a and controlled arithmetic bars, without establishing uniform natural improvement (ADR0043/D42; B4_HELDOUT_VERIFICATION.md).

- Changed (B4 T, ordinary recapture verified): authored optional trader policy uses fresh adult/recent practitioner counts, rare-era precedence and weights30/10/1 while keeping saved NeighbourRule layout and historical purchase semantics. Public boundary tests15 and independent observer8 pass; existing neighbours16 pass. Original identity228748/0 and nine valid OFF recaptures pass: three summaries identical, six changed with preserved trade/economy diffs and zero invariant violations. Commit-linked BPT calibration8×48 is VALID with1644 exact primary crafts, controlled2304cold rows/32paid finishes; acceptance remains NOT_CLAIMED (ADR0042/D41).

- Changed (B4 P, unit verified): explicit migrant answers and actual arrivals now check current all-Agent capacity for the complete wave, without reserving slots or partial admission. Ten boundary cases and existing neighbours/FFI/save regressions pass; saved fields and generation-only capped semantics stay intact. Generic capacity-refusal wording remains ISS291. See ADR0041/D40 and `B4_P_VERIFICATION.md`; original identity228748/0, nine literal OFF summaries and BP calibration8×48 pass. No capacity event occurs in those calibration worlds, so no natural improvement is claimed. Full Stage B gate/publication remain pending.

- Added (B4 O, unit verified): opt-in immutable probe observations, controlled apparel/craft fixtures, strict independent arithmetic scorer and frozen evaluation preregistration (ADR0040/D39). Eight calibration worlds complete48days; all1773 primary craft events reconcile, controlled2304cold rows/32paid craft finishes validate. Ordinary summaries, command logs and saves match B6 with observation OFF/ON at ticks100/4000. Final original identity/nine OFF/no-player-orders ON comparisons pass, as do final48-day observation OFF/ON and post-craft save equality. Held-out acceptance is NOT_CLAIMED; first ON input mismatch and corrected rerun remain recorded.

- Changed (B6, unit verified): resource snapshot collection and basic Food/Water/Sleep consumption now live in cohesive child modules behind the original facades. Focused tests, rebuilt renderer agreement and fresh original identity/nine literal OFF/frozen Stage A ON comparisons pass; full Stage B gate remains pending. No performance improvement claimed.

- Stage B core checkpoint `e90b7bb86` is committed with original identity, nine literal OFF summaries and frozen Stage A ON summary/eight logs identical; core372/save14 and historical continuation3 pass. It is not published. Stage A p13 gate3 completed35/35 and was published to both targets; its held-out failures remain unchanged.
- Added (Stage B, under verification): pressure/animal registries, actual identity through effects/hunting/history/presentation, format9 with frozen6/7/8 readers, and seven-family selected-pack simulation/UI fixtures. Sparse novel illness provenance is cleaned on recovery/death. Gate step36 `data_only_ext` passes its focused simulation/headless run (39 checks); separate windowed pack40, bundled UI284, isolated M5 UI43 and scale220 checks pass. Current core378 and strict clippy pass; original identity, nine literal OFF summaries and frozen Stage A ON summary/eight command logs pass; full Stage B gate remains pending. Intermediate codec assertion, fixture failures and the shared-settings isolation incident ISS283 remain recorded.
### Added
- M-EXT core bridge exports `bootstrap_catalog`, `create` and `get_content_catalog`; snapshot schema9 introduced full-width core content columns and `wall_is_door`; ecology schema10 adds pressure/animal metadata. The gate uses the pass-specific103-export `docs/v8/bridge_api_mux.txt`; historical API lists are retained.
- Frozen staged owner contract (`docs/v8/mux/MUX_GOAL.md`, `ee10a4ea2`), execution decisions and initial issue registry. Stage A was published at ca9f531ca; B/C publication remains pending and failed A8 acceptance bars remain failed.
- Historical early Stage A component evidence: shared controls/alerts/lessons registries, visible camera dock, bulk read-only UI facts, and recorded steward commands with v6-save migration. Latest component checks:67 strict scripts/57 FFI calls,254 alert checks and128 learning checks. These are component results, not stage acceptance.
- Exact baseline and nine-fixture capture/comparison tool, plus separate opt-in steward evaluation and gate fixture.
### Changed
- Stage A gate2 completed2026-10-25 09:07:08 KST, exit0, on clean p12 f38d488f43156145a44898671e77b26b3ee6c496:35/35 steps exit0; workspace debug/release each2060 passed/0 failed/1 ignored. Receipt: `/Users/rexxa/work/mux-data/gate-stage-a-2/gate.txt`. ISS031/032 are fixed by p12 plus gate2; public28 named defects are fixed narrowly, while003/006/009/030 remain open. Physical input remains NOT_VERIFIED, A8 acceptance FAILED and measured latency unresolved. As of this document preparation, p13 final-report HEAD gate3 and publication remain pending; no future gate or owner acceptance is claimed.
- Stage A gate1 at6b0f572e4 finished2026-10-25 08:03:24 KST with status1:32/35 steps exit0. Workspace debug/release each report2059 passed/1 failed/1 ignored; both fail `chronicle::tests::discriminants_are_stable` (stale45 count, actual46). Inventory closure reports only DESIGN.md uncovered among2221 paths/1943 rows. All other steps, including steward2-seed×24-day determinism/ledger, pass. At gate1, ISS031/032 remained OPEN pending a fresh full gate; minimal count/code/name and single inventory KEEP-rule/row repairs do not establish a full-gate pass. Raw evidence: `/Users/rexxa/work/mux-data/gate-stage-a-1/{gate.txt,test_debug.log,test_release.log,inventory_closure.log}`.
- Renderer candidate adds dark water, natural-rock shore rounding and visible soft snow/drifts (MUX D9/D17/D18). D21 navy/night-tint correction passes CPU and actual GPU contrast plus a fresh20-image review at90/100; faint quarter-scale drifts and localized rocky ledges remain disclosed.
- UI scale run5 passes220 runtime assertions with nine-image visual review91/100; integrated UI run14 passes268 with eight-image visual review92/100. The current HUD sheet contains eight UI14 frames. An actual completed10-bed roof at tick2880 remains distinct from survival acceptance. Controlled Rust D27 assignment at tick5027 is separate evidence.
- D32 (`f1532878b`) compares global usable firewood with summed settlement daily requirements over the whole winter in both goals and alerts. D33 (`c20e1fdee`) repairs notification replacement/queue handling, causal-panel visibility and English/Korean command refresh; strict run5 passes67 scripts/57 FFI calls and scoped code review finds no actionable defect.
- Visual failures remain recorded: UI10 88 REVISE (empty action toast), UI11 89 REVISE (stale Korean commands/clipped English alert), UI12/13 each268 checks with1 fit failure and89 REVISE (316/308 then312/308 px). UI14 fits274/308 px without relaxing thresholds. D33 negative controls preserve18 failures/193 checks and1 label failure/6 checks.
- Calibration rounds1–5 remain FAIL. D30 freezes policy after five of at most six rounds; completed held-out ON scores stock32/32, beds30/32(required32), zero-cold-deaths31/32(required28), fuel21/32(required24), survival22/32(required32), ledger32/32. A8 acceptance is FAILED; no policy tuning follows held-out inspection and no waiver is implied.
- D29 cached sorting passes exact8-seed ON summaries/commands and full seed5 save equivalence, plus candidate-opt1 OFF identity228748 values/zero differences and9 literal fixture summaries. Candidate-a5 and paired held-out OFF also pass. D29 p9 is committed at91f029e9e. Active debug-window run2 exits0: ON/OFF advance means2422.547/1634.375us, ON max500592us. Earlier1.05-second spikes remain recorded; large stalls persist. These sequential diagnostics establish no calibrated speedup or gameplay-FPS acceptance. Both automatic gameplay rounds are now complete; see the separately scoped D34 evidence.
- D34 profile1 is committed as p10 78af5e245: only sim-systems dev opt-level1, with debug assertions/default overflow checks retained.673 source hashes verified and both tick1441 debug saves byte-identical. Four automatic gameplay phases complete: ON1x/4x11.949/47.173TPS, mean118.216/114.380FPS, max649.902/646.191ms including startup; OFF mean119.103/117.776FPS, max447.113/444.356ms. Recurring ON boundaries73–99ms remain; ISS030 stays open. No unchanged-FPS/calibrated-speedup/resolved-stall claim. Fresh scoped unit10/integration9 with1 ignored and explicit v6 migration1 pass; OFF safety passes9 literal summaries,228748 values/zero differences and64 details (git_sha excluded). Baseline perf exits0 at06:55:07 KST; dedicated ui-perf-2 exits0, stable=true,600 samples/phase: lifetime bound345us (272+73), startup/warmup retained, proving only the paused tick1 scene. AF01 UI14 bound545us uncertainty and prior381/455us measurements remain recorded; no overall-budget/FPS claim. Full gate and publication pending (`docs/v8/mux/D34_VERIFICATION.md`).
- D31 test-settings isolation is committed at d0c7f2b04; explicit paths and production ON defaults are preserved. Historical renderer fixtures explicitly select OFF through ordinary commands; corrected agreement and GPU ground run4 pass without golden changes. Pre-D34-profile full sim-test exits0 with1403 passed/0 failed/1 ignored across102 result summaries; the ignored case retains separate v6 evidence. Full gate, stage acceptance and publication remain pending.

- Changed (V8-PLAY2, 2026-10-25): protect launcher worktrees and embedded-data builds; add preparation-only mode and current Korean play/key guide (`docs/v8/play2/PLAY2_REPORT.md`).
## M-ART2.1 — 2026-10-24

The in-game look finished before M-EXT (`docs/v8/m_art2_1/MART21_GOAL.md`, record `MART21_DECISIONS.md`, report
`MART21_REPORT.md`): textured water with rounded shores, ART-TREES' summer-green species with seasons, the ¼× map with
baked canopy, household rings on the LOD markers, and D19 (`a1c20220`) brought through a gate. No simulation change
(identity byte-identical); one bridge read (three snapshot columns). Gate: 34 of 34 at `3a51636d` (bench ×0.983–×0.992,
alloc/agent +0 B); FPS 1× 290.2, ½× 190.2, ¼× 242.8, 1,000 people ½× 149.1 and ¼× 137.5.

### Added
- Rounded shores and hill edges (`scripts/world/art/ground_baker.gd`): the water outline is the closed-form signed
  distance field of the water tiles opened and closed by a disc of `water.shore_radius_px` (22) — straight shores on
  the tile edge, quarter circles at steps, diagonal water kept joined — cached as 32 × 32 quadrant masks per
  (quadrant, 2 × 2 pattern, noise phase) and applied with native blits; coverage `water.contour_soft_px` (6) dithered,
  the 10-px bank and 2-px ink following the contour; undug hill tops round against open ground (`hill.edge_radius_px`
  16) except where a face hangs (D2).
- Water lift (`ground_layer.gd` `water_lift`, `shaders/ground_chunk.gdshader` `water_lift`): per chunk an RGB offset on
  the unchanged 05 water texture so its mean clears every land ground touching water by 0.10 luminance at full night
  and 0.12 turns of hue, at every zoom's map tint, recomputed per tone (D3).
- ART-TREES import (`tools/v8/art_import.json` `source_commit` `f182769f`, `flora` section; `assets/v8art/flora/`): the
  species catalogue and habit defaults with schemas, 21 frames, 21 canopy masks, the canopy-mass texture and the
  data-only fixture `tests/test_alder.json`; `art_import.py --verify` checks catalogue paths and bound species (D4).
- `scripts/world/art/flora_resolver.gd`: the port of `resolve_flora.py`; parity on 352 cases
  (`tools/v8/flora_parity_fixture.json`, expected from the art line's own resolver) in gate step `resolver_parity`.
- `shaders/tree_season.gdshader`: per-pixel CIELAB season shift on the canopy mask, bare winter frames for deciduous
  trees, the snow cap band, a first-day-of-season blend with a per-pixel dissolve between frames.
- ¼× canopy bake (`ground_baker.gd` `_canopy_pass`, `ground_layer.gd` `_prepare_canopies`): at texture factor 4 tree
  tiles carry the season-tinted canopy mass, darkened at the edge; the tree layer hides their sprites
  (`trees.quarter_canopy`, `canopy_radius_px`, `canopy_edge_px`, `canopy_edge_value`).
- Household rings on the LOD markers (`agent_layer.gd` `household_keys`, `lod_markers.gd` ring colour per instance,
  `lod.household_ring_rgb` six hues) from three new read-only `get_agent_snapshot` columns `mothers`, `fathers`,
  `partners` (`sim-bridge` `collect_kin_columns`; snapshot_schema.md) (D5).
- Tests: `mart2_ground_test.gd` §7–8 (L-shaped river radius, straight edge, bank follows contour, hill corners, water
  texture std, contrast by day / winter / drought, fords, the step instrument along water edges);
  `tools/v8/mart21_trees_test.gd` (four seasons per species, bare winter, the data-only species, ¼× canopy and
  hidden sprites, households; windowed canopy saturation, autumn records, the five ¼× map classes' ΔE) in gate step
  `mart2_render`; `engine_appearance_ffi.rs` `kin_columns_line_up_with_the_snapshot_and_the_kin_component`;
  `tools/v8/mart21_shots.gd` (the compare set and the seasons strip from saves).

### Changed
- Trees resolve (species, size, season, variant) through the flora catalogue; bindings `trees.species` names species
  ids by weight (still a keyed hash: M-EXT replaces it with the snapshot's species column); stumps are the felled
  species' stump; berry bushes use the ART-TREES bush frames with their species' season tint.
- `render_params.json`: `water` gains `shore_radius_px`, `contour_soft_px`, `texture_lift`, `map_mode_colour`
  (replacing `colour`; `texture_std` removed); new `hill` and `trees` sections; `lod.household_ring_rgb`.
- The M-ART2 rendered tree check draws through `TreeLayer.make_plant` in summer; bare-land samples skip tree tiles.
- Review fixes (MART21_DECISIONS D7): the quadrant-mask cache key (canopy and shore masks collided; new
  `mask_cache_isolation` test), household keys kept by AgentId and cleared on reset, a dissolve keeps each frame's
  own season, the ¼× canopy tinted by exact per-pixel Lab, sprites hidden only where a canopy was baked, schema.py's
  remaining rules in the flora resolver, season names by code from bindings `trees.season_by_code`, no tint halo
  around ¼× forests; new tests `shore_pixels_quarter_circles`, `canopy_edges_all_sides`, `season_state`.
- `docs/images/mart2_compare_sheet.png` now shows old · M-ART2 · M-ART2.1 for six scenes; `docs/images/mart21_seasons.png`
  added; `docs/images/mart21_contact_sheet.png` replaces `mart2_contact_sheet.png`.

### Removed
- D19's flat water recolour (`tone.gd` `water_colour`, 18 lines; `water.colour`, `water.texture_std`).
- The TRIAL2b tree, stump and bush sprites (`assets/v8art/structures/{oak,birch,pine}_{large,small}.png`, `stump.png`,
  `berry_full.png`, `berry_bare.png`; at `v8/art-polish2` `c8ed8608`) and `tree_layer.gd` `tree_id` / `_tree_cfg`.
- The old straight bank and ink masks (`ground_baker.gd` `_ink_pair`, the water-side `_side_mask` path).

## M-ART2 — 2026-10-24

### D19 pre-gate terrain review
- Changed: ground-only ENV1 maxima to mean luminance 0.38 and mean saturation 0.30; separate blue-water contrast
  and per-terrain map tint controls in `render_params.json`. Standing-tree source files remain unchanged.
- Added: real-GPU tree saturation and all-zoom water/class separation checks in `mart2_ground_test.gd -- --rendered`,
  including a deliberately capped-tree negative control; ADR 0035 and the D19 evidence record.
- Prior gate/FPS numbers below describe `32cd61a7`; they do not certify the D19 renderer revision.

The adopted art in the real game (`docs/v8/m_art2/MART2_GOAL.md`, record `docs/v8/m_art2/MART2_DECISIONS.md`, report
`docs/v8/m_art2/MART2_REPORT.md`): 64-px tiles in one projection, route I people with face variants, the material
system for walls/floors/doors, ground/water/edges/hill faces by code, LOD markers, day/night/winter by tone, every
renderer tunable in `assets/v8art/render_params.json`. No simulation change (identity byte-identical).

### Added
- Part 0: ADR 0033 (the extensibility contract: kinds are data; the renderer names no content and resolves through
  `assets/v8art/manifest.json`, `bindings.json` and the material resolver) and ADR 0034 (renderer data flow:
  snapshot → resolution → chunks and sprites → tone); the extensibility checklist in `worldsim-architecture` and
  "the renderer resolves through manifests" in `worldsim-godot`; AGENTS.md's first screen names the contract.
- Part 1: `tools/v8/art_import.py` + `art_import.json` copy the adopted art from `v8/art-polish2` at `c8ed8608` by git
  object reads (bytes unchanged, idempotent, `--check`, `--verify`) into `assets/v8art/` (664 files, 13.9 MB):
  route I frames (36 looks, 340 frames), POLISH2 portraits (34 looks × 6 variants, 128 px), the material system JSON,
  schemas and textures, ground and water textures, the snow overlay, trees and structures with anchors, items,
  wolf and deer sheets, face variant and transform records, top colours; `manifest.json` (id, role, path, source,
  SHA-256, size, anchor/footprint, the 36 logical looks with their two fallbacks) and `LICENSE.md`; hand-written
  `bindings.json` (sim codes → art ids, one place to add content) and `render_params.json` (every tunable);
  `assets/v8art/README.md` and `ADDING_ART.md`.
- Part 2 (bridge reads; no simulation change, identity byte-identical): `get_agent_snapshot` columns `sexes`
  (0 male, also without `Sex`; 1 female), `look_ids` (index into the 36 logical looks, nested age × sex × top × hair)
  and `variants` (face variant 0–5; elders 3 or 4) from the pure collector `sim_bridge::ffi::collect_appearance`
  (`ffi/appearance.rs`). Hair style and face variant are pure functions of the AgentId (not saved).
- `rust/crates/sim-bridge/data/appearance.ron` (schema 1, read strictly with unknown fields rejected; a malformed file
  sends look 0 / variant 0): the look axes, the life stage and top mappings, the hair and variant hash constants and
  the elder variants.
- `get_space` columns `wall_materials` / `floor_materials` (the `MaterialId` u32 bit pattern as i32, `-1` none),
  `wall_styles` / `floor_styles` (the building blueprint's name in PascalCase: `LogWall`, `StoneWall`, `Door`,
  `PackedFloor`; `DugFloor` for a dug hill tile) and `wall_categories` / `floor_categories` (the material's registry
  category: `Stone`, `Wood`, `Animal`, `Mineral`, `Plant`, `Mod`; `""` unknown) — MART2_DECISIONS D6.
- `ffi/material_category.rs` and `sim-bridge/build.rs`: the bridge embeds every `sim-core/data/material/**/*.ron` file
  so a category resolves without the disk (the live `material_registry` is asked first; it is empty in today's worlds).
- `worldsim_probe --ascii … --people-json` writes `appearance` (`agent_id`, `x`, `y`, `sex`, `look`, `variant` per
  person) from the same collectors (C2 agreement extended to appearance).
- Tests `engine_appearance_ffi.rs` (pure function across save/load and a twin, spread of hair and variants, elders and
  children, the people JSON = the bridge, baseline) and two `engine_space_ffi.rs` tests (columns = `TileGrid`,
  categories from the material files on disk, no material hashes to `0xFFFFFFFF`, baseline empty).
- Part 3 (`scripts/world/art/`): `art_data.gd` (manifest, bindings and params lookups; F12 reload in debug builds with
  the toast "렌더 설정 다시 읽음"), `material_resolver.gd` (a port of the art line's `resolve.py` with its loader
  checks: style exact → blueprint → category default → document default; tint material → category → style),
  `ground_baker.gd` (16×16-tile chunks of 1,024² px baked on the CPU with native `Image` ops: runs of one ground per
  blit, 12-px noise-dithered blends, 10-px dithered banks into transparent water, displaced 2-px ink), `wall_baker.gd`
  (walls.py option (b): tops along the run, faces only where the south is open, ends at face ends, hill faces),
  `tone.gd` (ENV1 ground cap, winter desaturation and snow, drought, Lab shift, wall-top tone);
  `scripts/world/colony/ground_layer.gd` (lazy LRU chunk cache, reduced-resolution textures below 1×, incremental
  space rebake, doors as standing sprites, ford stones) and `shaders/ground_chunk.gdshader` (water under the chunk
  alpha with drift).
- Part 4: people as feet-anchored nodes in the y-sorted `ColonyView/World` (route I frame plan, E/W by flip, anchors
  from the manifest); `shaders/person_variant.gdshader` (the art line's Lab shift per masked pixel, elders' grey hair,
  ink protected, selection/drafted outline); `scripts/world/colony/lod_markers.gd` (below 1×: MultiMesh discs in the
  top colour with an ink ring, activity glyphs at ½×); fixed skin/hair masks (`tools/v8/art_masks.py`, 340 RGBA masks
  in `assets/v8art/people/masks/`, `skin_regions.json`); trees, structures, workshops, hearth states, items by count
  bucket, carcasses, resource nodes, zones, designation marks, site ghosts (`scripts/world/art/site_ghost.gd`),
  animals, visitors and rooms drawn from the bindings.
- Night by tone: one `CanvasModulate` (value × 0.55 with the blue shift) and an additive `PointLight2D` per lit
  hearth restoring value within 5 tiles; people away from a fire get a pale 1-px halo at night
  (`people.night_halo_*`, MART2_DECISIONS D17).
- Part 5 (UI): the inspector's 128-px portrait of the person's look and face variant and their look in words
  (`LOOK_TOP_*`, `LOOK_HAIR_*`, `UI_INSPECT_LOOK_FMT`); the HUD zoom indicator (`UI_ZOOM`); 32-px item icons from the
  bindings (`scripts/ui/item_icons.gd`) in the trade dialog and on workshop recipe buttons; order-bar icons and build
  previews/site ghosts at 64 px.
- Tests and gate steps: `tools/v8/mart2_ground_test.gd` (bake determinism and recorded hash, dithered edges that fail
  with blending off, tone caps, banks, a dig rebakes one chunk, data-only wall by fixture), `mart2_people_test.gd`
  (appearance = bridge, anchors in four facings, LOD switch, params reload, deterministic tint),
  `mart2_ui_test.gd` (windowed, 42 checks), `test_art_import.py`, `test_art_masks.py`,
  `test_mart2_extensibility.py` (no content literal and no 16-px tile size in the renderer, with planted failures),
  `resolver_parity.py/.gd` (39 cases equal to the art line's `resolve.py`); gate steps 31 `art_manifest`,
  32 `resolver_parity`, 33 `extensibility_grep`, 34 `mart2_render`, and appearance agreement inside step 23.
- Tooling: `capture.gd --mart2-set` (`mart2_shots.gd`, 14 owner shots, each also saving its world),
  `mart2_old_shots.gd` (the base renderer on the same saves), `mart2_fps.gd/.sh` (FPS, process and draw times,
  texture memory; release library at the debug path, replaced not overwritten); `docs/images/mart2_contact_sheet.png`
  and `docs/images/mart2_compare_sheet.png`, `docs/v8/m_art2/screens/SCREENS.md`.

### Changed
- `docs/v8/snapshot_schema.md` schema version 7. The bridge `#[func]` list is unchanged (97 items,
  `docs/v8/bridge_api_m5_5.txt`).
- `View.TILE` 16 → 64 with the base point (tile_left + 32, tile_top + 43); `scenes/main.tscn`: `GroundLayer` replaces
  `TerrainLayer`, a y-sorted `ColonyView/World` holds walls, doors, trees, structures, animals and people.
- Camera zoom ladder ¼×, ½×, 1×, 2× (default 1×) from the params, was 1–4× integer at 16 px.
- `renderer_agreement` compares looks and variants by AgentId besides tiles (settles on `activity`).
- Review fixes (MART2_DECISIONS D18): an F12 reload or a season/drought change re-applies the built space before
  rebaking (walls no longer vanish, hill caps follow the tone); a space change rebakes all eight neighbour chunks; hill
  tops darker by `ground.value_by_ground`; dug floors drawn as packed earth; drafted outline 2 px.
- Performance (MART2_DECISIONS D4 update; windowed, vsync off, release library): seed 0 day 20 at 1× 328.6 FPS, ½× 238.2,
  ¼× 120.65; the 1,000-person world at ½× 186.8, ¼× 173.5; texture memory ≤ 265 MB; chunk rebake max 3.7 ms. The
  simulation tick is unchanged (no Rust behaviour change; identity byte-identical).
- The M1–M5 UI tests and `smoke.gd` use `View.TILE`.

### Removed
- `scripts/world/colony/terrain_layer.gd` (the 16-px terrain drawing).
- The M1 tile sheet path: `tools/v8/gen_tiles.py`, `tools/v8/test_gen_tiles.py`, `assets/v8/tiles.png`,
  `assets/v8/tiles.json`, `economy_text.gd` `ITEM_SPRITES`, and `porter_presentation.gd`'s 16-px pack icon and route
  drawing (nothing called them).

## M5.5 — 2026-10-24

Neighbours and the M5 corrections (`docs/v8/m5_5/M55_GOAL.md`): two neighbours off the map send migrant waves who bring
their knowledge and seasonal caravans whose goods are clues to technologies the colony lacks and who buy its surplus
blades; the undrafted flee from wolves, pressures no longer stack, the hunter carries the meat home, a wrap takes one
hide and a knife four uses, mood and quarrels are tuned to be felt and every quarrel's cause is a record that can be
checked; ADR 0016 is amended for the memory instrument. Report: `docs/v8/m5_5/M55_REPORT.md`.

### Added
- ADR 0031 (neighbours and migrants), ADR 0032 (traders, barter, eureka); amendments to ADR 0016 (memory instrument),
  0027 (no stacked pressure), 0028 (flight, the hunter's haul), 0029 (one hide a wrap, four uses a knife), 0030 (mood
  tuned, causes as records).
- `ColonyRule::M5_5` (`WorldRules::colony` uses it): `StoryRule::M5_5`, `WildlifeRule::M5_5`, `MoodRule::M5_5`,
  `NeighbourRule::M5_5`.
- Systems: `FleeSystem` (123, every 3), `NeighbourSystem` (174, daily), `VisitorSystem` (175, every 3, offset 1).
- Neighbours (`ColonyState::neighbours`): two per world from the seed (`STREAM_NEIGHBOURS`); migrant waves on days
  8–12 and 20–26 and a seasonal roll after (cap 40 people), accepted or declined by the player; migrants join with
  reserved ids, their neighbour's knowledge (source `Migrant`, floored as apprenticed) and a wrap half the time.
- Caravans one a season (`STREAM_TRADE` goods, never in a major or before day 6), barter at 80 % / 120 % of the value
  table `sim-core/data/colony/values.ron`, `JobKind::Trade` hauling owed items to the caravan, the ledger terms
  `traded_in` / `traded_out`, attitude +3 a trade and +1 per 10 of a gift; eureka: an artifact no colonist can make
  triples the discovery draw of its producing nodes and meets their stockpile conditions.
- Commands `AcceptMigrants`, `DeclineMigrants`, `Trade` (reasons `NoVisitor`, `Unbalanced`), the probe and test order
  `DebugGive`; chronicle kinds 38–44 (`MigrantsArrived`, `MigrantsJoined`, `MigrantsDeclined`, `TraderArrived`,
  `Traded`, `TraderLeft`, `Eureka`); the chronicle's need samples (`NeedSample`, `CauseRef::Sample`).
- Bridge (`ffi/neighbours.rs`): `get_neighbours`, `get_wave`, `get_caravan`, `cmd_accept_migrants`,
  `cmd_decline_migrants`, `cmd_trade`; the agent snapshot's `fleeing`; `get_agent_m5`'s `fleeing`;
  `get_year_summary`'s `migrants_joined`, `trades`, `eurekas` (`docs/v8/bridge_api_m5_5.txt`, schema 6).
- Benchmark: the RSS outer bound (5 build-only repeats; ceilings `rss_per_agent_le_5120`, `rss_per_tile_le_128`).
- Gate step 30 `neighbours` (two worlds × 48 days: waves accepted, a trade, ledger exact).
- Probe: the `m55` block, `--neighbours on|off`; `tools/v8/m55_u_script.json`, `m55_u_nodraft_script.json`;
  `docs/v8/m5_5/m55_score.py`.
- UI: the migrant dialog (pauses the clock at 1×), the trade dialog with the balance bar, visitors drawn on the map,
  the N neighbours panel, the visitor banner, the tech map's rumours and eureka star, "!" over fleeing people and the
  inspector's flight line, chronicle lines for kinds 38–44 and the year line; 96 locale keys
  (`docs/v8/m5_5/M55_LOCALE.md`); `tools/v8/m55_ui_test.gd` (35 checks); `capture.gd --m55-set`.
- `MoodRule::cause_records` (M5.5 true): the need-sample causes; the M5 rule keeps M5's references.

### Changed
- The storyteller holds an illness back during or 2 days after a major and a major while 2 or more are sick.
- Undrafted people near a hunting wolf flee to a roofed room or the hearth they reach first (the decision seam skips
  them; `decision/system.rs` +0) and strike back at half damage; wolves run two tiles a step when they chase.
- A kill turns the hunt into a haul of the meat to the nearest stockpile cell; a carcass's leftovers are hauled first.
- `make_hide_wrap` takes 1 cured hide (was 2); a knife lasts 4 uses (was 8).
- Mood (calibrated on seeds 0–7, DECISIONS D15): pressure weight −80 (was −40), sick −160 (was −80), breakdown at 105
  (was 100); quarrel base 1 ‰ (was 2), relation divisor 200 (was 100), mood divisor 40 (was 25).
- A quarrel's cause is a concrete record (a need sample, a death, a pressure, an earlier quarrel), checked by
  `mood::check_cause`.
- Save format 6.
- Content lives in data (owner directive 2026-10-24, M5.5 DECISIONS D28): `sim-core/data/colony/neighbours.ron` (the
  neighbour rule, name keys, the goods table with `lacked` / `staple` tags, the guaranteed node, the migrants' top),
  `story.ron`, `wildlife.ron`, `mood.ron` (the M5.5 tunables), `values.ron` schema 2 (`made_by`, `clue_nodes`,
  `tags`); `ColonyRule::m5_5()` replaces the `M5_5` constants; `get_neighbours`' `name_keys` are locale key strings
  and `get_wave` adds `tops`. The files are read strictly (schema version, unknown fields; `rules::data`), every name
  in them must resolve (a test), and a broken file leaves its feature off. Behaviour unchanged (held-out evaluation
  compared equal, five runs × 32 worlds). M-EXT debt listed in M5.5 DECISIONS D29.
- Review fixes (M5.5 DECISIONS D25): items given to a caravan stay owed until a hauler picks them up and cannot be
  given twice; owed entries are matched by kind; eureka acts only under the neighbour rule and is counted only when
  the clue decided the discovery; a wave accepted on its way joins at the hearth; visitors with no meeting tile still
  wait and leave; `mood::check_cause` requires a record that fits the cause.

### Removed
- `docs/images/m5_contact_sheet.png` — replaced by `docs/images/m55_contact_sheet.png`.

## M5 — 2026-10-23

Pressure and story (`docs/v8/m5/M5_GOAL.md`): a storyteller sends cold snaps, droughts, wolf packs and illness at
times it chooses; people hunt deer, draft spears against wolves, scrape hides into wraps that keep the least
cold-tolerant warm first, and have moods that sour into quarrels and breakdowns, each with a "→ 왜?" chain in the
chronicle. Evaluation: `docs/v8/m5/M5_EVALUATION.md`; report: `docs/v8/m5/M5_REPORT.md`.

### Added
- ADR 0027 (storyteller and seasonal pressure), ADR 0028 (animals, hunting, drafting), ADR 0029 (hides, apparel,
  knife wear), ADR 0030 (mood, quarrels, chronicle causes).
- Rules `StoryRule::M5`, `WildlifeRule::M5`, `MoodRule::M5` in `ColonyRule::M5` (`WorldRules::colony` uses it).
- Systems: `DraftSystem` (121), `StorytellerSystem` (170, daily), `AnimalSystem` (171, every 3), `MoodSystem` (172,
  every 60 at minute 7), `QuarrelSystem` (173, every 30 ticks in five slices of initiators, one every 6; the nearest
  8 partners within 2 tiles, D18); person–animal fights in `ColonyState::fights`, resolved by
  `CombatSystem`.
- Pressure effects where the behaviour lives: cold snap (burn ×2, exposure ×2 outside a room, roofed sleepers warm only
  by a lit hearth, outdoor work ×1,300 ‰), drought (forage ×400 ‰, thirst ×1,200 ‰), illness (`Sick`, keyed spread in a
  bedroom, immunity for the rest of the pressure), beasts (a pack of 2–4 wolves at the map edge).
- Deer as a herd near the camp, hunting (`WorkType::Hunt`, `JobKind::Hunt`, the `Hunting` skill, gated by `tracking`),
  hunt marks and zones; meat to the larder, spoiling after 6 days; spears (`haft_spear`, 30 attacks); the knife (a
  flint blade on the drying rack's shelf, 8 uses; butchering with a held blade); `scrape_hide`, `make_hide_wrap`,
  `make_fur_cloak`; `Apparel` and the hourly dressing pass (`JobKind::Equip`, the "모두 가죽 옷" order); a worn top
  spares cold hours at its ‰ (keyed, `STREAM_APPAREL`).
- Items Meat, CuredHide, HideWrap, FurCloak, Spear, WolfHide (codes 11–16); components `Apparel`, `Sick`, `Drafted`,
  `Mood`; the chronicle's cause side table and kinds 29–37; streams `STREAM_STORY`, `STREAM_WILDLIFE`,
  `STREAM_QUARREL`, `STREAM_APPAREL`.
- Commands `SetDrafted`, `DraftMove`, `DraftAttack`, `DraftAttackPerson`, `DesignateHunt`, `AddHuntZone`,
  `CancelHunt`, `SetDressOrder` (reject reason `NotDrafted`).
- Bridge (`ffi/story.rs`): `get_story`, `get_animals`, `get_agent_m5`, `get_drafted`, `get_chronicle_why`,
  `get_year_summary`, `get_teach_suggestion` (the M4 owner decision: the teach dialog's suggested learner), the
  orders `cmd_draft`, `cmd_undraft_all`, `cmd_draft_move`, `cmd_draft_attack`, `cmd_draft_attack_person`,
  `cmd_designate_hunt`, `cmd_add_hunt_zone`, `cmd_cancel_hunt`, `cmd_set_dress_order`; the agent snapshot's `tops`,
  `mood_bands`, `drafted`, `sick`; the chronicle rows' `index`, `link`, `link_entry`, `link_code`.
- UI (Part 5): see `docs/v8/m5/M5_LOCALE.md` and the report — D draft, the drafted list, banners, the M mood overlay,
  the inspector's mood and apparel lines, animals drawn, F7-3 / F7-4 hunt orders, the chronicle's "→ 왜?" chains and
  the 이야기 tab; `tools/v8/m5_ui_test.gd`; `capture.gd --m5-set`.
- Measurement: the probe's `m5` block (`probe/m5.rs`) and `--story on|off|no-beasts`; `tools/v8/m5_u_script.json`,
  `tools/v8/m5_u_nodraft_script.json`; `docs/v8/m5/m5_score.py` (F1–F10, `--story` for the gate fixture); the
  allocator byte counter (`sim_test::alloc::Counting`, `worldsim_perf` only) and the bench's `m5_us_per_tick`.
- Tests: `colony_story.rs`, `colony_wildlife.rs`, `colony_hides.rs`, `colony_mood.rs`, `engine_story_ffi.rs`.
- Gate step 29 `story` (two worlds × 48 days with the storyteller: F1's schedule, ledger and reservations exact).
- ARCHITECTURE §12 "Story, animals and mood"; skills: architecture rules and procedures N (pressure kind), O (animal),
  P (wearable), Q (mood modifiers), testing procedure I (pressure and control runs), lessons in all three.

### Changed
- Work order: craft, build, **hunt**, quarry, mine, chop, split, haul. Save `FORMAT_VERSION` 5. Gate: 29 steps; step 13
  checks `docs/v8/bridge_api_m5.txt`; the soak runs `--story no-beasts`.
- The ledger rule's second fix (Part 0, D3): `bench_ledger.py check --pass` never compares a pass with itself;
  `append` needs a passing gate log or `--re-measure`; the ledger gains the `alloc/agent (B)` column; M3 and M4 were
  re-measured in one quiet interleaved session ("base M3", "M4 re-measure": M5's comparison base).
- Art record (Part 0, Part 7; ADR 0018): ART-PROD1's route I accepted 13/18 adults; ART-PROD2 ended not adopted (S1
  26/36); ART-PROD3 adopted route I at 34/36 under the owner's waiver. ROADMAP's next step is M-ART2.
- Code review fixes (D17): a tool pick-up leaves another worker's reserved stack and takes only its kinds; illness
  immunity for the rest of a pressure; a missed attack keeps the hunt job; a person's blow uses the weapon held at
  the hit; a drafted person holding a non-weapon arms; the pack's map edge is found once; knife wear resets with the
  blade.

- Benchmark against "M4 re-measure" (`docs/perf/PERF_LEDGER.md`; the quiet interleaved session of `53be405d`,
  15:39–15:43, 1-minute load 5.8–7.6, `$DATA/bench5`): tick mean ×0.997–×1.082 and p99 ×0.972–×1.065 on n200, n1000,
  n2000 and n200_script; M5 systems 11 / 47 / 87 µs per tick at N = 200 / 1,000 / 2,000 (budget 120 at N = 1,000);
  alloc/agent 1,871 → 1,871 B. **Justified: n200_side64 is above +10 % (mean 241.1 → 266.5 µs ×1.105, p99 490 → 540 µs
  ×1.102) because 200 people on 64² are 9× denser than on 192², so the 2-tile quarrel neighbourhood costs more only
  there.** That scene's p99 tick (540 µs, round 3) by system: AgentDecisionSystem 208.5, AgentMovementSystem 89.7,
  JobAssignSystem 79.7, QuarrelSystem 74.9, SettlementSystem 23.6, StockpileConsumeSystem 19.0, MemorySystem 13.3,
  AnimalSystem 7.5 µs; the mean of its 29 tail ticks (at or above p99): AgentMovementSystem 256.0,
  AgentDecisionSystem 199.7, JobAssignSystem 70.3, QuarrelSystem 55.2, SettlementSystem 24.3, MemorySystem 15.2,
  AnimalSystem 7.4 µs (rounds 1 and 2: QuarrelSystem 0 in the p99 tick itself, 86 and 59 µs in the tail mean). The
  gate's bench step takes this quote for that scene only (`BENCH_JUSTIFIED`, `BENCH_JUSTIFIED_SCENES=n200_side64`;
  `bench_ledger.py check --justified-scenes`, so it cannot excuse any other scene).

- The C3 memory ceilings (`bytes_per_agent_le_4096`, `bytes_per_tile_le_96`) judge the allocator counter's slopes
  when the run has them, RSS otherwise (D19: RSS per tile read 83–118 B for one binary across sessions).

### Removed
- `docs/images/m4_contact_sheet.png` — replaced by `docs/images/m5_contact_sheet.png`.

## M4 — 2026-10-23

Knowledge and technology (`docs/v8/m4/M4_GOAL.md`): skills are owned by people and die with them; knowledge spreads by talk at the evening fire, by watching and by teaching, fades when unused and is sometimes discovered; a 24-node stone-age map; the settlement's era is observed from what its people practise; ground stone and pottery can be discovered and made. Plus the M3 follow-ups: the benchmark ledger rule, river fords, tool wear. **The colony's behaviour changes**; the `baseline` world is bit-identical (identity PASS at every Part). Evaluation `docs/v8/m4/M4_EVALUATION.md` — held-out seeds 700–731: F1–F7, F9, F11 PASS, F8 (skill growth) FAIL (the economy saturates, D20), F10 8/8 after the gating fix (D22; 7/8 before), F12 partial (knowledge systems 3.3 µs per tick at N = 1,000, C3 ceilings, identity and replay PASS; the +10 % rule fails on the N = 200 scenes, justified below, on n1000 p99 and on RSS per agent). Report `docs/v8/m4/M4_REPORT.md`. Gate 28/28 green at `941410fc` (`v8/main`).

### Added
- ADR 0024 (knowledge data, component and gating), ADR 0025 (channels, forgetting, discovery), ADR 0026 (the technology aggregate and the era).
- Knowledge data `rust/crates/sim-core/data/colony/knowledge.ron` (24 nodes: lane, era, threshold, prerequisites, difficulty, discovery conditions, gates, marker weight, seeding) and `sim_core::colony::knowledge` (`defs()`, `gates()`, `Knowledge` with 6-byte entries and the cached practitioner bitset, `TechAggregate`, `TeachOrder`, `QUAL_CAP`, `era_label`); `KnowledgeRule` (`rules/knowledge.rs`), `ColonyRule::M4`, `EconomyRule::M4`; `STREAM_KNOWLEDGE`, `STREAM_CLAY`.
- Founders seeded by the table at worldgen (prereq-aware); gating of every recipe, blueprint and designation (bills, sites and marks without a practitioner wait; the universal work list is DECISIONS D11); the quality cap from proficiency; use stamps and +2 ‰ per gated job; `SkillKind::Pottery`.
- Systems: `OralTransmissionSystem` (160, daily at 20:30), `ObservationSystem` (161), `KnowledgeDecaySystem` (162), `DiscoverySystem` (163), `TechAggregateSystem` (164); apprenticeship as paired `Teach`/`Learn` jobs (`runtime/jobs/teach.rs`); chronicle kinds `ToolBroke` 24, `KnowledgeLearned` 25, `KnowledgeDiscovered` 26, `KnowledgeAtRisk` 27, `KnowledgeLost` 28.
- Chains: clay banks (`NodeKind::ClayBank`), `Designation::ClayPit`, `JobKind::DigClay`; items Clay, RawPot, ClayPot, GroundAxe; recipes `knap_fine_blade`, `grind_axe`, `form_pot`, `fire_pot`; blueprints `grinding_stone`, `pottery_bench` and the hearth's `hearth_fire` workshop; ground axes (120 chops, faster).
- Commands `DesignateClay`, `OrderTeach`, `CancelTeach`, `DebugKill` (probe and tests); reject reasons `Unreachable`, `NoPractitioner`, `TooYoung`.
- Bridge (`ffi/knowledge.rs`): `cmd_order_teach`, `cmd_cancel_teach`, `cmd_designate_clay`, `get_tech`, `get_tech_node`, `get_agent_knowledge`, `get_teach_orders`, `get_knowledge_waits`; `get_space`'s `ford_xs`, `ford_ys` (`docs/v8/bridge_api_m4.txt`, 75 items; snapshot schema version 4).
- UI: the HUD era line and the ⚠ 기술 위험 badge with the at-risk line and the loss toast; the T tech map; the K teach dialog; the inspector's 지식 tab; the pottery column; the build menu's pottery bench and grinding stone; F7 then 2 clay pits; clay banks and fords drawn; chronicle and "기다리는 중" lines; 147 locale keys (`docs/v8/m4/M4_LOCALE.md`); `tools/v8/m4_ui_test.gd`.
- M3 follow-ups (Part 0): fords (the tile grid's `ford` column, cost 30, on the hearth's shortest way to the largest cut-off forest within 40 tiles; D5) and the "닿을 수 없음: 강 건너" refusal; tool wear (stone axes 40 chops, then a stone; `EconomyRule::tools_break`); the ledger rule in `tools/v8/bench_ledger.py` (contended rows are never a base) and the quiet M2/M3 re-measure.
- Measurement: the probe's `m4` block (`probe/knowledge.rs`), resolvers `knows:`, `single_holder`, `clay_banks_near`, `holders_of`; `tools/v8/m4_u_script.json`, `tools/v8/m4_f10_script.json`; `docs/v8/m4/m4_score.py` (with `--f10`); the bench's `knowledge_us_per_tick` and `job_assign_us_per_tick`.
- Tests: `colony_knowledge.rs` (15), knowledge unit tests in sim-core and sim-systems, `engine_*` collector tests for the knowledge reads.
- Gate step 28 `knowledge` (the knowledge tests and the F10 loss fixture, 8/8); the soak asserts 0 `KnowledgeLost` in 20 days.
- ARCHITECTURE §11 "Knowledge and technology"; skills: architecture rules and procedures L (knowledge node) and M (gate), testing procedure H (knowledge fixtures, `debug_kill`) and the 28-step table, lessons in architecture and pitfalls.

### Changed
- `WorldRules::colony` uses `ColonyRule::M4`. Save `FORMAT_VERSION` 4 (`Knowledge` registered). Gate: 28 steps; step 13 checks `docs/v8/bridge_api_m4.txt`.
- The V7 decision system's site snapshot leaves out knowledge-gated colony sites, so passers-by no longer build them (D22; `decision/system.rs` +4 −1 in M4).
- Colony founders spawn with an empty `Knowledge` and seeding fills a flat table and boxes once (RSS per agent; D23).
- Code review fixes (D24): an apprenticeship sends its partners only when both may craft and reach the meeting tile (a learner with Craft priority 0 kept the teacher walking to lessons forever), and not when one is hungry, thirsty, fighting or under the unreachable cooldown; a lesson's wait counts from arrival; the evening telling no longer spends a listener's lesson on a node held at 350 ‰ or more; a load rebuilds the practitioner bitset from the entries; the M2 wear branch consumes the tool's own kind; the knowledge systems' intervals are tested against the rule.
- The soak script is `tools/v8/soak_script.json` (was `m3_soak_script.json`), with `Maintain 2` stone axes after the firewood bill (D6).
- Benchmark (`docs/perf/PERF_LEDGER.md` blocks "base M3" and "M4", one quiet interleaved session, load 4.3–7.1): knowledge systems 0.7 / 3.3 / 7.4 µs per tick at N = 200 / 1,000 / 2,000; `JobAssignSystem` +4.2 µs at N = 1,000; tick mean ×1.246 (n200), ×1.061 (n1000), ×1.059 (n2000), ×1.196 (n200_script), ×1.071 (n200_side64); C3 ceilings 4/4 PASS. Justification (bench): the N = 200 scenes cost +20–25 % because Part 0's fords make the bench world's forest across the river reachable and the V7 forage selectors run more; a no-ford build reads ×0.981 of M3, and knowledge adds under 1 µs at N = 200 (M4 DECISIONS D23). Not within +10 % and not explained by the fords: n1000 p99 ×1.106, and RSS per agent (the ledger's metric ×1.09 over five rounds, ×1.14 in the session; noisy at this scale, D23) — over the memory plan.
- M3's ledger rows from the contended session are relabelled "contended, not a base"; the quiet re-measure is the M3 pass row (M2 → M3 tick mean ×0.873 / ×1.053 / ×1.024 / ×0.889 / ×1.156).

### Removed
- `docs/images/m3_contact_sheet.png` — replaced by `docs/images/m4_contact_sheet.png`.

## M3 — 2026-10-22

Space (`docs/v8/m3/M3_GOAL.md`): pathfinding, walls, doors, floors, bedrolls, digging into hills, and rooms whose role changes how people sleep, store and work. **The colony's behaviour changes** (people walk paths round walls and hills; undug hill is impassable); the `baseline` world is bit-identical (identity PASS at every Part). Evaluation `docs/v8/m3/M3_EVALUATION.md` — of record (seeds 400–431 at `71c896b6`): F2, F3, F8 PASS; F1, F4, F5, F7, F9 FAIL; after the D17 fixes, a second held-out set (seeds 600–631 at `3d73712d`): every bar PASS except F7 (skill growth; the script's knapping work ends in the first days). Report `docs/v8/m3/M3_REPORT.md`.

### Added
- ADR 0021 (pathfinding: cost map, regions, A* with a memo), ADR 0022 (walls, doors, floors, bedrolls, digging), ADR 0023 (rooms and roles).
- `sim_core::nav`: `CostMap` (0 impassable; 10 plain, 12 door, diagonal 14/10), lazy regions per `nav.version`, integer A* (octile heuristic, ties `(f, h, y, x)`, no corner cutting, goals on impassable tiles reached from a neighbour), a 4,096-entry `(from, to)` memo; `NavState` in `SimResources.nav` (paths and version saved, the rest rebuilt). `runtime::nav::{tile_cost, build, ensure, refresh}`.
- Colony movement on paths (`runtime/agent/movement.rs`): seeks and haul-home follow stored paths, idle and play steps refuse impassable tiles, decision targets out of reach move to the nearest reachable tile of their kind; `CancelReason::Unreachable` with a one-day cooldown per person and target; the job assignment offers only targets reachable from the worker's region.
- Built space (`ColonyRule::space`, `SpaceRule`): `BlueprintKind` LogWall (log 2), StoneWall (stone 3), Door (log 1), PackedFloor, Bedroll (log 1) as 1×1 sites; commands `PlaceLine` (Bresenham), `PlaceRect { hollow }`, `DesignateDig`, `DesignateDeconstruct`, `SetRoomRole`; per-tile refusals (`OutOfMap`, `Water`, `Hill`, `Built`, `Blocked`, `Person`, `Edge`); `JobKind` Clear (items off a site), Deconstruct (half the materials back), Dig (`WorkType::Mine`, `SkillKind::Mining`, 150 ticks, 3 stone, boulder removed); `TileGrid.door`, `TileGrid.dug`.
- Rooms (`sim_core::rooms`, `RoomSystem` 152): 4-connected detection bounded by walls, doors, undug hill, water and mountain; 2–120 tiles, off the edge, made by the colony; stable ids (≥ 50 % overlap); roles Workshop > Hall > Storehouse > Bedroom > Unassigned with overrides; chronicle `RoomFormed`.
- Room effects: bedrolls are beds (a roofed bedroom first, never an unreachable bed); no night cold under a roof; rest ×800 ‰ in a roofed bedroom; hauls prefer and restock a roofed storehouse; `Maintain` bills count covered stock when a storehouse exists; a roofed workshop room crafts at 900 ‰ ticks; the evening idle stays in the hall.
- Bridge (`ffi/space.rs`): `cmd_place_line`, `cmd_place_rect`, `cmd_designate_dig`, `cmd_designate_deconstruct`, `cmd_set_room_role`, `get_place_preview`, `get_space`, `get_rooms`, `get_room_detail`; `get_colony_versions` `rooms_version`; `get_colony_overlay` `item_covered`; `get_agent_economy` `bed`, `bed_room` (`docs/v8/bridge_api_m3.txt`, 67 items; snapshot schema version 3).
- M2 follow-ups (Part 0): skill tie-break by rounds of (priority level, work type) with the most skilled first (D3); quality words by band (`QUALITY_BAND_0..4`, `UI_QUALITY_FMT`); the economy soak fixture `tools/v8/soak.sh` + `tools/v8/m3_soak_script.json` (gate step 26).
- Measurement: `worldsim_perf nav-bench` (gate step 27, report only), the probe's `m3` block (`probe/space.rs`), script entries with `"every_days"` and `"after": "pocket_dug"`, resolvers for houses, storehouses and hill pockets, `tools/v8/m3_u_script.json`, `docs/v8/m3/m3_score.py`.
- Tests: `colony_nav.rs`, `colony_space.rs`, `colony_rooms.rs`, `engine_space_ffi.rs`, `colony_world.rs::colony_camp_lies_on_open_ground`, the skill tie-break test in `colony_skills.rs`, nav and rooms unit tests.
- Tooling: the colony probe's `--save-at TICK --save-out FILE` (one seed; a save the game can load), `tools/v8/capture.gd --m3-set --load FILE` (the M3 screen set), contact sheet `docs/images/m3_contact_sheet.png` (`docs/v8/m3/contact_sheet_m3.json`, 10 shots of seed 606).
- ARCHITECTURE §10 "Space, paths and rooms"; skills: architecture rules for paths and built space, procedures J (blueprint kind) and K (room role); testing procedure G (the soak) and the 27-step table; lessons in architecture, testing and pitfalls.

### Changed
- Colony worldgen moves founders off impassable ground (D9) and opens the fewest hill tiles out of a closed camp basin (D17, `colony.tallies.camp_pass_tiles`); the nav map exists from tick 0.
- The job layer gives no new job to someone at its hunger or thirst seek threshold (D16; with built space only).
- Stockpiles, items and spills never land on impassable tiles or walls; quarry stone drops at the worker; puts are region-aware (D10).
- Save `FORMAT_VERSION` 3. Gate: 27 steps (`soak`, `nav_bench`); step 13 checks `docs/v8/bridge_api_m3.txt`.
- `decision/system.rs` is unchanged in M3 (0 lines).
- Benchmark (`docs/perf/PERF_LEDGER.md` blocks "base M2" and "M3", one interleaved but CONTENDED session, load 19–25): pathfinding and region checks cost 24 % on the 64² N = 200 scene and 5 % at N = 1,000 and 2,000 on purpose (movement 23 → 96 µs, `JobAssignSystem` 64 → 123 µs per tick at N = 1,000); C3 ceilings 4/4 PASS.
- Code review fixes (D19): a load rebuilds the nav map before any command; a spent path that has not arrived is planned again; a split room's id stays with the larger part; no building over a finished bedroll; an off-map `PlaceLine` is refused; dig refreshes the map before spilling; room detection stops collecting regions that cannot be rooms.
- The priority table's levels follow `work_types` order (`ffi::levels_in_work_order`; mining's column showed chop's level).
- README's "지금 화면" points at the M3 sheet.

### Removed
- `docs/images/m1art_contact_sheet.png` — replaced by `docs/images/m3_contact_sheet.png` (the M1-ART sheet stays in history at `v8/main` before M3).

## M2 — 2026-10-22

Things and making (`docs/v8/m2/M2_GOAL.md`): stone and flint as items, workshops, bills, work priorities, skills and quality, stone axes as tools, and firewood through the job layer — the first piece taken out of the decision tick. **The colony's behaviour changes**; the `baseline` world is bit-identical (identity PASS at every Part). Evaluation `docs/v8/m2/M2_EVALUATION.md` (seeds 300–331: E1, E3, E5, E6, E9, E10 PASS; E2, E4, E7, E8 FAIL), report `docs/v8/m2/M2_REPORT.md`. Benchmark ledger `docs/perf/PERF_LEDGER.md` blocks "base M1.5" and "M2" (N = 1,000: 1.71 ms; ceilings 4/4 PASS; the decision system 82.7 % → 80.0 % of the tick). Gate 25/25 green at `c0af2eb7` (`v8/main`).

### Added
- ADR 0018 (art direction: illustrated 2D top-down at 64-px tiles, concept 05 ink-and-tone, cut-out people, generated environment); VISION §6 rewritten for it; ROADMAP rows ART-TRIAL, ART-CONCEPT, ART-TRIAL2, M-ART2, M-PERF; HISTORY and `docs/archive/INDEX.md` list the art branches.
- ADR 0019 (items, bills and the economic loop), ADR 0020 (skills and quality tables).
- Items with material and quality: `ItemKind` Log, Firewood, Stone, Flint, FlintBlade, StoneAxe, Hide; `ItemSpec { kind, material, quality }`; stacks merge per (kind, material, quality / 10); per-kind stack maxima and carry loads.
- The colony's material table (`sim_core::colony::materials`): granite, limestone, flint, chert and oak embedded from `data/material/**` and integerized once into `MaterialStats` (‰); `material::parse_ron_str`.
- Resource nodes (`ResourceNode`, `NodeKind`): boulders on 25 % of hills and 2 % of plains, flint outcrops 1 per 40 river-bank tiles (`STREAM_BOULDER`, `STREAM_OUTCROP`); `Designation::Quarry`, `Command::DesignateQuarry`, `JobKind::Quarry` (batches of 4).
- Per-kind item ledger (`jobs::invariants::ledger_of`: created = ground + carried + held + delivered + shelved + consumed) with craft transforms (`craft_start`/`craft_end`, `crafted`, `craft_inputs`) and `burned`.
- Workshops (`BlueprintKind` KnappingSpot 1×1 Stone 4, WoodBench 2×1 Log 6 + Stone 2, DryingRack 2×1 Log 4; `MaterialNeeds` with two lines; `Workshop` with work tile, shelf and bills), recipes (`data/colony/recipes.ron`: knap blade, haft axe, split firewood), bills (`Make(n)`/`Maintain(n)`, suspend, order), `BillSystem` (123, hourly), `JobKind::Supply` and `JobKind::Craft`; commands `AddBill`, `RemoveBill`, `SetBillMode`, `MoveBill`, `SetBillSuspended` (logged and replayed).
- Work priorities (`WorkPriorities`, `Command::SetWorkPriority`; 0 never … 4; default 3, elders' quarrying 0); `WorkType` Craft > Build > Quarry > Chop > Split > Haul; assignment in passes by priority level.
- Skills (`Skills`, `SkillKind` knap, woodwork, chop, quarry, build), `XP_TABLE`, `SPEED_PERMILLE`, `QUALITY_BONUS_TABLE` (`STREAM_QUALITY`), material and temperament terms; stone axes as `Tool` (picked up within 24 tiles, `AXE_PERMILLE`, worn out after 200 chops into a stone).
- Firewood through jobs: `JobKind::Gather` (deadwood → firewood items, `WorkType::Split`), `HearthFeedSystem` (146, hourly: tonight's burn from firewood items into the settlement's wood), the wood bench's auto firewood bill.
- Bridge (`ffi/economy.rs`): `cmd_designate_quarry`, `cmd_add_bill`, `cmd_remove_bill`, `cmd_set_bill_mode`, `cmd_move_bill`, `cmd_set_bill_suspended`, `cmd_set_work_priority`, `get_workshops`, `get_work_priorities`, `get_recipes`, `get_agent_economy`; `get_colony_overlay` gains `designation_kinds`, `node_xs/ys/kinds/left`, `item_qualities` (`docs/v8/bridge_api_m2.txt`, 58 items; snapshot schema version 2).
- Tests: `colony_items.rs`, `colony_workshops.rs`, `colony_skills.rs`, `colony_firewood.rs`, `engine_economy_ffi.rs`; the M2 command log replays byte-identically (`probe::colony` test).
- Probe: the `m2` block (timeline, firewood by day, priority agents, skills), `nearest_nodes`, `blueprint_spot`, script entries that wait for a workshop (`"after"`); `tools/v8/m2_u_script.json`; `docs/v8/m2/m2_score.py`.
- ARCHITECTURE §9 "Items and jobs"; skills: architecture procedures G–I (item kind, recipe, work type), the per-kind ledger pattern, lessons.

### Changed
- The decision system's firewood arms are off in the M2 colony (`jobs::hearth::decision_firewood`; `decision/system.rs` +2 −1); the baseline keeps them.
- A job holder at work on a craft yields only to a critical need (calibration, DECISIONS D13).
- Save `FORMAT_VERSION` 2.
- Gate step `bench`: a C3 ceiling miss now fails (`tools/v8/bench_ledger.py check`), no justification excuses it; `tools/v8/bench.sh` waits up to 45 minutes for a 1-minute load below 8 and labels the run quiet or CONTENDED (DECISIONS D23).
- Gate step 13 and `tools/v8/test_bridge_api.py` read `docs/v8/bridge_api_m2.txt`.
- The colony rule is `ColonyRule::M2` (`ColonyRule::economy`).
- Pause moved from P to Space (P opens the priority table); F3 opens a build menu; README updated.
- Code-review fixes (DECISIONS D21): a player's firewood bill takes over the auto-bill's craft; cancelled sites return their materials with their material (`NeedLine::material`); the decision's food "loaded" check reads the firewood rule itself again; workshops and priorities are refused without the economy (`NotYet`); unfinished workshops' work tiles are protected (`ColonyState::site_work_tiles`); resource nodes block blueprints.
- A finished workshop is not a V7 building: no `building_registry` entry and no `BuildingPlaced` (it read as a hearth; D22).
- The firewood shortfall counts only firewood a hearth can use (D19: stray loads had stopped gathering and three evaluation colonies froze in year 3).

## M1.5 — 2026-10-22

The colony's own calendar and demographics, and the simulation contract (ADR 0016) that every later pass is held to (`docs/v8/m1_5/M1_5_GOAL.md`). **The colony's behaviour changes** (calendar, ages, births); the `baseline` world is bit-identical (identity PASS). The colony fixtures are re-captured at each behaviour-changing commit (`/Users/rexxa/work/m1_5-data/{p1,p4,p6}/fixtures/`). Evaluation `docs/v8/m1_5/M1_5_EVALUATION.md`, report `docs/v8/m1_5/M1_5_REPORT.md`; benchmark ledger `docs/perf/PERF_LEDGER.md` (N = 1,000: 1.79 ms; ceilings 4/4 PASS). Gate 25/25 green at `cdd4a775` (`v8/main`).

### Added
- ADR 0016 (the simulation contract C1–C5 and its gate steps), ADR 0017 (calendar and demographics); `AGENTS.md` points at ADR 0016.
- `CalendarRule` (`WorldRules.calendar`): baseline 7-day seasons (unchanged), colony 6-day seasons and a 24-day year; every derived length is a method.
- `BirthRule::Fertility` and `FertilitySystem` (priority 150, daily at 12:00): conception 33 ‰ a day for fertile (16–44), paired, fed women; `Pregnant { conceived_tick, due_tick, father }`, 18 days of gestation, 48 days after a birth; births through the settlement's birth path (`SimResources.due_births`). `RuntimeSystem::tick_offset` (default 0).
- Colony ages in years: elders at 50, lifespans 62 ± 8 years clamped to 40–85 (`AgingRule.lifespan_bounds_ticks`), founders 16–40, childhood until 15, infants until 3 (`LifeStageRule.infant_ticks`, `Child::is_infant`).
- Bridge reads: `get_time_snapshot` `year_index`, `season_index`, `day_of_year`, `days_per_year`; `get_world_info` `ticks_per_year`; `get_agent_snapshot` columns `ages_years`, `infants`, `pregnant_days`.
- UI: the top bar reads `1년 차 · 봄 1일째`; the inspector shows ages in years (`INSPECTOR_AGE_FMT` "%d세"), the infant stage (`INSPECTOR_STAGE_INFANT`) and a pregnancy (`UI_INSPECT_PREGNANT_FMT`); deaths read "{age}세에 세상을 떠남"; `UI_TIME_YEAR_FMT`.
- Measurement: `worldsim_perf bench` / `bench-one` (`sim_test::bench`, `WorldGenConfig::colony_stress`, `tools/v8/bench_script.json`), `tools/v8/bench_ledger.py` (+ tests); the colony probe's `--chronicle-out`, `churn.json` (the decision seam counts job releases by need, kind, stage and need value in `ColonyState::release_counts`, measurement only) and a `demography` block (births per woman-year, population per year, old-age deaths, coming of age); colony runs up to 480 days.
- Spatial index `sim_core::spatial` (`ChunkIndex`, 16 × 16 chunks, ring queries, `nearest_where` with the job layer's `(distance, y, x)` order); `SimResources.spatial`; `JobAssignSystem` finds every candidate through it (colony fixtures byte-identical before and after).
- `docs/perf/PERF_LEDGER.md`, `tools/v8/bench.sh` (the gate step `bench`), `worldsim_perf bench-summarise`.
- Text renderer `worldsim_probe --ascii` (`sim_test::probe::ascii`, from the bridge's collectors), `docs/v8/snapshot_schema.md` (31 getters, schema version 1) with `check_docs_helpers.py schema` (check 10), `tools/v8/renderer_agreement.sh` + `.gd` (text renderer = Godot agent layer, seed 100, tick 900), `engine_ascii.rs`, `test_schema_docs.py`.
- Job churn remedies (`ColonyRule::M1_5`: `yield_margin_permille` 150, `finish_leg_tiles` 12; `jobs::seam::keeps_job`): a job yields only to an urgent hunger, thirst or fatigue and never to foraging, firewood or social; a near load is delivered first. M1 fixtures: finished / taken 0.21 → 0.98.
- Review fixes: a mother does not conceive on her due day, and the postpartum wait counts calendar days (48); the probe reports conceptions per at-risk woman-day; `nearest_where` visits only non-empty chunks by distance, `JobAssignSystem` skips searches found empty earlier in the tick (`JobAssignSystem` 18 → 6 µs per tick in the scripted N = 200 benchmark scene); the agents' index is built on demand (`SpatialIndex::agents_at`; `SpatialIndexSystem` removed).
- Save and load (C1): `sim_systems::save` (bincode, `FORMAT_VERSION` 1, sorted hash collections, exact hecs rebuild with the allocator's free list, system state via `RuntimeSystem::save_state`/`load_state`); bridge `save_world`, `load_world` (`docs/v8/bridge_api_m1_5.txt`, 47 items); F5 save / F9 load with toasts (`UI_SAVE_DONE`, `UI_LOAD_DONE`, `UI_SAVE_FAILED`, `UI_LOAD_FAILED`); `tools/v8/save_roundtrip.sh`, `tools/v8/save_load_check.gd`, `save_load.rs`.
- Code-review fixes (DECISIONS D18): a job holder that may not yield skips the decision for the tick (`jobs::skips_decision`, `JobHolders`; no more undone choices with per-tick side effects); a critical need releases even a near load; a due birth falls back to the mother's current settlement or waits; save test through a pregnancy and a queued birth; the engine clock is asserted equal to the calendar.
- Gate steps 22 `schema_docs`, 23 `renderer_agreement`, 24 `save_roundtrip`, 25 `bench` (`tools/v8/gate.sh`); AGENTS.md and the skills (`worldsim-architecture`: the contract rules, save registry; `worldsim-testing`: benchmark, ledger, renderer agreement, the 25-step table; lessons in all three); ARCHITECTURE §8 "Contract and benchmark"; `tools/v8/save_load_check.gd --shots`.
- Tests: `colony_demography.rs` (`calendar_derivations`, `ages_in_years`, `fertility_rate_matches_rule`, `no_births_without_partner_or_food`, `pregnancy_to_birth_household`).

### Changed
- The cancel order moved from F5 to F6 (F5 is save).
- Season readers take the day count from the calendar (`WorldRules::season_days`); the year of a tick is the calendar's year.
- Colony: `FirewoodRule.winter_prep_days` = one colony winter (calibration, DECISIONS D9); births by fertility, not by the provisioned cooldown (10 days no longer double the colony: 0 births in 10 days, 11–15 people after 3 years on the calibration seeds).
- The baseline rules dumps gain the off-valued fields `infant_ticks: None`, `lifespan_bounds_ticks: None` and the baseline calendar.

## M1-ART — 2026-10-21

The colony view drawn like the mock-up: real ground, a canopy that reads as forest, buildings and log piles you can read, people you can find (`docs/v8/m1art/ART_GOAL.md`, report `docs/v8/m1art/ART_REPORT.md`). No simulation change (`rust/` untouched; identity, colony determinism and replay pass).

### Added
- `tools/v8/gen_tiles.py` → `assets/v8/tiles.png` + `tiles.json`: one code-painted sheet (ground families, forest floor, worn earth with dither edges, hill, rock tops and cliffs, deep/shallow water with 15 bank masks and 4 inner corners, stockpile floor parts, 3 species × 3 sizes of 24×24 crowns and their shadow, stump, log piles, hut with walls/bedrolls/hearth, blueprint ghosts, lean-to, two hearth frames, layered people with stand/stride/sleep frames and halo, carried logs, tools, axe chop glyph, hover frame, order-bar icons, people palettes); `tools/v8/test_gen_tiles.py` (23 tests).
- Terrain: value-noise grass clusters on the world seed, forest floor around trees, an eroded camp clearing, the water autotile (`terrain_layer.gd`).
- Canopy chunks with y-ordered overlapping crowns, shadows (not at 1×) and stumps for a game day (`tree_layer.gd`); ground-level overlay pass for stockpile floors, log piles and blueprint ghosts with delivered piles; backed blueprint label and a 3-px bar (`overlay_layer.gd`); two-frame hearth fire, lean-to shelter (`building_layer.gd`).
- People: outline and halo layers, walking frames, west flip, logs across the shoulders, sleepers on the hut's bedrolls, warm light near a fire at night (`agent_layer.gd`).
- Order bar icons, gold active mode, macOS hint `UI_ORDER_HINT_IDLE_MAC` (en/ko); `tools/v8/capture.gd --m1-set` dumps on-screen positions per shot and adds `m1_10_morning_2x.png`; `tools/v8/m1_gui_test.gd --no-vsync`; `tools/v8/contact_sheet.py --columns` and blank cells.
- `docs/images/m1art_contact_sheet.png`; ADR 0015; `docs/v8/m1art/` (goal, checklist, decisions, report).

### Changed
- `chronicle_panel.gd` shows HutBuilt (kind 22); `UI_CAUSAL_PANEL_PLACEHOLDER` lost its dev marker "(γ-2-β)".
- `daylight_controller.gd`: the hearth glow is centred on the hearth (it sat half a tile off); the night curve is shared (`tint_at`, `night_factor_at`).
- `worldsim-godot` (craft rules, procedures 11–12, lessons), `worldsim-pitfalls` (lessons), `rendering-m1.md`, ARCHITECTURE §7, inventory rules.

### Removed
- `tools/v8/gen_temp_tiles.py` (540 lines) and `test_gen_temp_tiles.py` (renamed and rewritten as `gen_tiles.py` / `test_gen_tiles.py`); `assets/v8/temp/` (the placeholder sheet); `docs/images/m1_contact_sheet.png` (replaced).

## V8-PLAY — 2026-10-21

Screenshots of the current game for the owner and a one-command way to play any version (`docs/v8/play/PLAY_GOAL.md`, report `docs/v8/play/PLAY_REPORT.md`). No simulation or game code changed.

### Added
- `tools/play.sh [version] [--seed N] [--speed 1-4] [--no-build] [--headless-check]`: resolves Godot, plays `main`/`wip`/`m1`/`v8-0`/`v7`/any ref from its own worktree under `/Users/rexxa/work/new-world-play/`, builds and imports only when stale, logs to `/Users/rexxa/work/play-data/logs/`.
- `tools/play/WorldSim.command`, `tools/play/WorldSim-v7.command`: double-click launchers (Desktop symlinks).
- `tools/v8/test_play.sh` and gate step 21 `play_check` (exit codes 3/2/4; headless check of main, m1, v7).
- `tools/v8/capture.gd --m1-set` (the owner shot set P1–P9) and `tools/v8/contact_sheet.py` (+ `test_contact_sheet.py`).
- `docs/images/m1_contact_sheet.png` and five M1 shots; `docs/v8/play/` (goal, decisions, screen report, contact-sheet manifest, report).
- Skill lessons (`worldsim-godot`: chronicle `NOTABLE` gap, the editor binary loads the debug library, scan-then-reset captures; `worldsim-pitfalls`: bash 3.2 and Hangul after `$var`).

### Changed
- README "빌드와 실행": the desktop launcher first, then `tools/play.sh`, the manual commands last; a "지금 화면" line.
- `tools/v8/check_docs.sh`: requires a `docs/images/*_contact_sheet.png` linked from README.
- End-of-pass checklist (AGENTS.md, `worldsim-docs-upkeep`): item 7, the play check and the contact sheet.
- `worldsim-godot` procedure 4 (capture and contact sheet) and new procedure 10 (play a version); the gate has 21 steps.

## M1 — 2026-10-20

The first colony the player commands (`docs/v8/m1/M1_GOAL.md`, report `docs/v8/m1/M1_REPORT.md`). The game now runs the **colony** world (192 × 192, 10 founders); the frozen **baseline** world stays the V7 game and still passes identity (ADR 0014). Orders are recorded commands (ADR 0012); people carry them out as jobs that give way to every survival need (ADR 0013).

### Added
- Simulation (all gated by `rules.colony`, `None` in baseline):
  - `sim-core/src/colony/`: items (`ItemKind::Log`, `ItemStack`, `Carry`, the `ItemLedger`), trees, chop designations, stockpile zones, hut blueprints (`ColonySite`, `MaterialNeeds`), reservations, `Command` / `CommandResult` / `CommandRecord`, `Job` / `JobKind` / `JobStage`; `ColonyRule` and `WorldRules::colony`; `SimResources::colony`.
  - `sim-systems/src/commands.rs` (`apply_command`, `submit`) and `runtime/jobs/`: `JobAssignSystem` (124), `JobExecuteSystem` (127), the decision seam, cancel and release, merge and spill, invariants.
  - `BuildingKind::Hut`, `TargetKind::Job`, chronicle kind `HutBuilt` (22).
  - Colony worldgen (`WorldGenConfig::colony`, `worldgen/colony.rs`): area-scaled bushes and deadwood, 18 wild regions asked, about 10,000 trees, the founder adult check. New keyed streams `STREAM_TREE_LOGS`, `STREAM_COLONY_BUSH`, `STREAM_COLONY_WOOD`, `STREAM_COLONY_FOUNDER_FIX`.
- Bridge methods: `cmd_designate_chop`, `cmd_designate_chop_tiles`, `cmd_cancel_area`, `cmd_add_stockpile`, `cmd_remove_zone_area`, `cmd_place_blueprint`, `can_place_blueprint`, `get_trees`, `get_colony_overlay`, `get_colony_versions`. The agent snapshot gains the `jobs`, `carry_kinds` and `carry_counts` columns. API list `docs/v8/bridge_api_m1.txt`.
- GDScript:
  - the colony view `scripts/world/colony/`: terrain, trees, buildings, order overlay, people, order tool;
  - `scripts/ui/hud/order_bar.gd`;
  - `Locale.trf`;
  - 24 localization keys plus `BUILDING_HUT`.
- Tooling:
  - `worldsim_probe --scene colony [--commands FILE] [--commands-out DIR]`, `worldsim_perf natural --scene colony [--commands FILE]`, `tools/v8/u_script.json`;
  - `tools/v8/verify_v8_0.gd`, `gen_temp_tiles.py` → `assets/v8/temp/tiles.{png,json}`, `m1_gui_test.gd`, `test_locale_trf.gd`, `compare_chronicles.py`;
  - gate steps 17–20 (`m1_tests`, `colony_determinism`, `replay`, `uid_check`).
- Tests: `colony_commands.rs`, `colony_jobs.rs`, `colony_world.rs`, `engine_colony_ffi.rs`, probe and unit tests; `test_gen_temp_tiles.py`, `test_compare_chronicles.py`.
- Docs: ADRs 0012–0014; `docs/v8/m1/` (DECISIONS, base numbers, V8-0 screen check, evaluation, report); the target image `docs/images/v8_target_view_b.png`.

### Changed
- The live game: `build_game_engine` builds the colony world. The bridge feeds 12 ticks per second at 1× (a day in 120 s), at most 8 per frame. Keys 1–4 set 1×–4× (12–48 ticks/s), F1–F5 choose the order mode (ADR 0004 gains the tick definition).
- `decision/system.rs`: +26 −1 lines (the job seam; the memory bias-only Construction arm is off in the colony, D20).
- `ConstructionSystem`: colony sites wait for their logs; finished huts are registered through `register_dwelling`, the path planned shelters use. `BedAssignmentSystem` uses per-dwelling capacity (huts sleep 4). `despawn_agent` drops a worker's load.
- `camp::regions` checks "within `region_water_max` of water" with a precomputed grid (same predicate).
- Identity compares chronicle files with `compare_chronicles.py`: the kinds vocabulary may grow at its end.
- `.uid` files are committed (check 8 of `check_docs.sh`). `.gitignore` ignores evidence images under `docs/` except `docs/images/`.
- Baseline dumps gained `colony: None` (rules and worldgen).
- Part 6 review fixes:
  - in the colony, `ConstructionSystem` frees a `Seeking { ConstructionSite }` agent whose site is gone (cancelled or completed); before, it froze until it died;
  - a finished builder whose state already moved on ends its job with `jobs::cancel::finish_in_place`;
  - `put_items` debug-asserts that no item is left over.
- Part 6 view fixes:
  - the top bar counts huts as shelters and blueprints as sites, adds the log count, and renames 식량 → 비축 식량 and 열매 → 야생 열매;
  - the carried log is a light bundle above the head, tunics are brighter, the child's eyes sit above a skin row, elder hair is white;
  - blueprint progress bars sit under a "통나무 d/n · 작업 p%" label, and order toasts name what was ordered;
  - the clock shows 저녁 from 17:00 to 21:00;
  - `Home`/`H` centres the camera on the camp;
  - deadwood is quieter.

### Removed
- V7 renderers and helpers (21 scripts: terrain, nature, building, agent and world renderers and their helpers), `scripts/world/cold_audit.json`, `shaders/settlement_outline.gdshader`.
- Bridge methods `art_declump`, `art_walker_offsets` (`ffi/art_kernels.rs`).
- The influence overlay cycled with Space (part of the deleted `world_renderer.gd`).

## V8-0 — 2026-10-20

The clean slate for the V8 settlement sim. The simulation is unchanged
(32 worlds × 120 days: probe summaries, raw samples and chronicles identical
to `v7-final-art`); the only intended behaviour changes are that the god-hand
panel and the V7 overlays are gone from the game and the intervention methods
are gone from the bridge.

### Added
- `WorldRules::baseline(seed)` and `WorldGenConfig::baseline(seed)` (`rust/crates/sim-core/src/rules/baseline.rs`, `rust/crates/sim-systems/src/worldgen/mod.rs`): the live game's rules as one flat literal equal to V7's `game_v26`; `sim_test::baseline_engine(seed)`; probe scene `baseline` (alias `game_v26`).
- Tests: `sim-core/tests/baseline_matches_v7_final.rs` and `sim-systems/tests/baseline_worldgen_matches_v7_final.rs` (the baseline against the V7 dumps, seeds 0, 1, 7, 42); `sim-test/tests/determinism.rs` baseline tick-for-tick test; `tools/v8/test_bridge_api.py`, `tools/v8/test_gd_reach.py`.
- Tooling `tools/v8/`: `gate.sh` (16 steps), `identity.sh` + `compare_summaries.py` (32 worlds × 120 days), `smoke.sh`/`smoke.gd`, `capture.gd`, `perf.sh` + `perf_summary.py`, `bridge_api.py`, `gd_reach.py`, `inventory.py`, `locale_keys.py`, `locale_prune.py`, `system_table.py`, `check_docs.sh`, `worldsim_systems` binary (the live system list).
- Docs: `README.md`, `docs/VISION.md`, `docs/ROADMAP.md`, `docs/HISTORY.md`, `docs/ARCHITECTURE.md` (generated system table), ADRs `docs/decisions/0001`–`0011`, `docs/archive/INDEX.md`, this file; `AGENTS.md` rewritten (78 lines), `CLAUDE.md` = `@AGENTS.md` + 8 lines.
- Skills `.claude/skills/`: `worldsim-architecture`, `worldsim-godot`, `worldsim-testing`, `worldsim-pitfalls`, `worldsim-docs-upkeep` (with sourced lesson tables), plus `systematic-debugging` and `verification-before-completion` moved from `.agents/skills/`; `.agents/skills/<name>` are symlinks to them.

### Changed
- The `game_v8 … game_v26` rule chain and its scenes became the one baseline (`rules.rs` → `rules/`; `rules/mod.rs` 1,821 → 819 lines); the perf `quick` world runs under the baseline rules (`quick_stress_baseline_s15100_n500_side64_fed.json`, same fingerprint as V7 `stress --rules game_v26`).
- Seven dead rule fields removed (`capacity_weighted`, two `winter_prep`, `rain_wet_burn`, `reset_on_split`, `avoid_gather`, `exchange_first`; DECISIONS D25).
- Names: pass and version suffixes removed from Rust and GDScript identifiers and files (probe `pass*` modules renamed by content; `draw_v18` → `draw`; `*_p10…_p13b.gd` renamed; D24).
- Structure: `sim-bridge/src/ffi/world_node.rs` (4,364 lines) split into `node.rs`, `engine_build.rs`, `snapshot.rs`, `reads_agent.rs`, `reads_settlement.rs`, `causal.rs`; `sim-systems/.../decision/agent_decision.rs` (4,337) into `system.rs`, `targets.rs`, `needs.rs`, `forage.rs`, `memory_bias.rs`, `wood.rs`; GDScript laid out as `scripts/core`, `scripts/world`, `scripts/ui/hud`, `scripts/ui/panels`.
- Tests: 108 `sim-test/tests/harness_*.rs` files became 68 domain files (`agents_*`, `settlement_*`, `family_*`, `relations_*`, `chronicle_*`, `engine_*`, `determinism.rs`); tests of version deltas and frozen worlds deleted, the rest ported to the baseline.
- Localization source switched from Fluent to the category JSONs (`localization/<lang>/<category>.json`), pruned to the 156 keys the kept UI uses.
- Every `src/**/*.rs` has a `//!` header (systems: priority, interval, reads, writes, events); every `.gd` a purpose + bridge-methods comment block.
- `.claude/settings.json` committed as the neutral `{}` (the V7 harness hooks pointed at deleted scripts).

### Removed
- The god hand: GDScript panel and scene, bridge methods `apply_intervention` and `get_intervention_state`, `sim-engine/src/intervention.rs`, `sim-systems/src/runtime/intervention.rs` and intervention-only fields (ADR 0010).
- V7 overlays and panels outside the kept UI (activity badges and tooltips, village activity summary, settlement relation lines, seek/death/need-bar/activity-trail overlays, restless meter, founding-group renderer, feed ledger, status panel, zoom LOD controller): `scripts/ui` 53 → 8 files (plus 31 moved to `scripts/core`, `scripts/world`, `scripts/ui/hud`); `scripts/test` 222 files (33,947 lines) deleted.
- `docs/`: 17,280 files (2.36 GiB of pass records, evidence and boards) → 27 files (the new docs and the V8-0 records); the index of what was deleted and where it lives is `docs/archive/INDEX.md`.
- `tools/`: 895 → 25 files (V7 harness, revitalize, art pipeline, world-model tooling).
- `sim-test`: 202 → 110 files (world-model recorder, ablation scenes, pass scaffolding, version-delta tests); `sim-bridge` test fixtures of 135 MB (art kernels).
- Assets: 888 → 198 files (15.0 → 12.9 MiB); shaders 11 → 3; scenes 3 → 1; localization 47 → 8 files and 5,287 → 156 keys (the Fluent sources and the key-owner policy).
- Whole tree: 20,299 files / 2,533 MiB → 714 files / 18.5 MiB (at the gate commit `672fffef`). Everything removed is at tag `v7-final-art`.

### MUX Stage C records (2026-10-25)
- Added complete311-row issue history and25 linked lessons; historical gate/report and art adoption boundaries remain distinct.
- Changed seven named issue statuses after published B proof;105 unresolved rows await GitHub mirrors. C cleanup safety passed at93a99ce16.
- Added verified GitHub mirrors for105 OPEN rows (#513–#617), protected existing#59, and ISS312/lesson26 for safe read-after-write recovery. Registry now312:175fixed/105open/30deferred/2won't fix.
- Added C full gate1 proof (36/36 at8ea4baa49), preserving natural tail-latency increase as ISS313 OPEN; registry313 with106 OPEN.
- Added GitHub#618 for ISS313; all106 OPEN mappings verified without altering the original105 issue bodies or existing#59.

- Recorded C gate2 FAIL35/36 atbcea734a (standing n200/side64 p99), fixed-schedule six-run diagnosis, ISS314 OPEN and lesson27. No product/threshold/ledger change; final clean documentation head requires a new full gate. Registry314:175fixed/107open/30deferred/2won't fix.

- Added GitHub#619 for ISS314; all107 OPEN mappings and unchanged original106/#59 verified after preserving the initial list delay. Final gate3 remains a separate publication prerequisite.

Owner-decision measurement checkpoint: valid N100/half164.882764487796 and N200/half119.291035278699; valid N200/full225.75111993954 and quarter35.1016343917384 complete the four measurements; quarter is report-only. Thirteen scoped registry rows are approved fixed;332total197fixed103open30deferred2wontfix. No GitHub closure or publication yet.

## M-CORE P-7 conditional performance acceptance — 2026-10-28

### Changed
- P-7 side64 justification: n200_side64 tick mean and p99 regression is accepted for this M-CORE pass only when every other standing scene remains within 1.10, all C3 ceilings pass, and the fresh full gate satisfies the owner rules; track the unresolved density cost in ISS-342/#648 for M7 node consolidation.
- This is a conditional exception, not a raw performance bar pass. Original side64 FAIL, prior interrupted gate and all contended timings remain preserved. Runtime/policy stay frozen; any other standing or C3 failure stops this pass without optimization. The renderer-only P-4 waiver remains conditional and has not been applied.
