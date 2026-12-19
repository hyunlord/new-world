# M2-MIN shared will evaluation

## Context

The three player order families need one deterministic explanation and remedy
calculator. Existing temperament, sleep, mood and skill components remain the
sources of individual inputs. Assignment, command replay and save migration
must be integrated together; this first slice does not enable player orders.

## Decision

Keep a pure `sim_core::colony::obedience` model, loaded fallibly from
`rust/crates/sim-core/data/colony/obedience.ron`. Inputs are bounded permille;
will and signed contributions are milli-points. Integer risk multiplication
rounds toward zero only after applying both danger and fear. Band thresholds
are continuous (64.999 remains delay, 65.000 accepts). Accepted speed grows
linearly to the authored cap score; delay spans 300 to 60 ticks across its band.
All balance values, fallbacks and remedy deltas are authored data.

An assignment-local cache retains accepted decisions for 100 ticks. Changed
inputs recompute after the hold, and real threat/critical-need interruptions
bypass it. Unchanged inputs never require recalculation. A delay retains its
first deadline while changed inputs remain in the same band. Leaving the band
or a genuine interruption starts a new decision. Callers can schedule the exposed hold deadline after a deferred input change.
Cache reuse across different
orders or changed model data is forbidden.

Remedies use the same evaluation function. Rank beneficial single-action
predictions by score improvement, then stable action/candidate ID, returning
at most two. Select the best eligible alternate with an ID tie break. Display
predictions are conditional on unchanged other inputs. Extra ration is an
idempotent entitlement, and escort proposals require explicit unused-pair
availability with no escort remedy already assigned: escorts must physically
arrive, ration entitlement must be granted, and sleep must actually lower
fatigue. The calculator never mutates needs, drafts people or grants food.

## Alternatives considered

- A second mood/trait subsystem would duplicate authoritative resident data.
- Float scores would lose exact, inspectable boundary and replay semantics.
- Restarting delay whenever fatigue changes would prevent workers ever starting.
- Applying a prediction to live inputs immediately would fabricate a fulfilled
  remedy, especially sleep and physical escorts.

## Consequences

This slice is a tested library seam, not a playable milestone. Runtime input
adapters, admission states, order commands, task assignment, work progression,
public-refusal witnesses, authoritative model/state hashing, format32 migration,
bridge/UI localization, real-world remedy fulfillment and videos remain open.
The serializable decision cache is not yet part of a save body. Preserve the
real format31 fixture when adding that body. No landing or Step2 review marker
is justified by calculator tests alone.

## Date

2026-12-18

## Source

- `/Users/rexxa/work/art-img-data/v5m2/BRIEF_M2MIN.md`, sections 2.3–2.4.
- `/Users/rexxa/work/art-img-data/v5m2/REUSE-MAP.md`.
- `rust/crates/sim-core/src/colony/obedience/`.

## UI checkpoint — 2026-12-19

Following PLANNER D-M2-1, expose the existing recorded commands and held
assignment decisions before extending remedy lifecycles. The order panel reuses
template placement and resource rectangle selection; the resident view reads
stored milli-point scores and signed terms from the bridge. Missing decisions
mean not yet evaluated, never inferred refusal. Preserve exact fractional scores
at band edges. Remedy predictions remain explicitly non-executable previews;
no button changes fatigue, grants rations or fabricates physical escorts.
No new save layout, dependency or periodic simulation system is required.

## New-colony mode selection — 2026-12-19

Expose the missing new-game choice from Settings rather than interrupting every
startup with a modal. New colonies default to chieftain mode; players may choose
the autonomous alternative before confirming replacement. Opening, changing the
selection and cancelling must not reset or mutate the existing simulation.
Confirmation uses the existing SimReads reset and records a mode command only
when the fresh authoritative mode differs from the selection. Setting an already
matching mode is rejected by the existing command API, so a default-on start must
not treat that no-op as failure. Save migration and replay ownership stay in Rust. This UI slice does not complete
physical remedies, expedition returns or the owner-facing acceptance video.

### Rest-first executable remedy — 2026-12-19

`OrderRestFirst` excuses an eligible delayed/petitioned/refused person from ordinary
work until existing sleep actually reduces fatigue to the authored threshold.
Critical needs and ordinary bed/sleep decisions retain authority; applying the
command never edits fatigue or copies a forecast into the held decision. Recovery
invalidates the old observation so the next feasible offer evaluates actual inputs.
Optional named ECS state preserves the already-published format32 tail; the codec
is absent from worlds that never used rest, retaining baseline identities.
The bridge exposes runtime eligibility and pending recovery; the existing person
card sends the recorded command and shows forecasts conditional on other inputs.
Escorts, rations and alternative assignment remain separate unfinished work.

Rest checkpoint verification: 289 targeted Rust tests, workspace/all-target Clippy,
configured game-profile bridge, strict GDScript/FFI, locale/smoke and the windowed
Korean/English rest flow passed. The controlled scene displayed W67.500 forecast
and W66.150 at resumed work; exact forecast-to-later-W acceptance is still open.
Retained evidence: `/Users/rexxa/work/v5m2-data/rest-finish-20261219/`.

## Current holds versus historical will (2026-12-19)

Project actual needs and existing commitments from live components separately
from the held will decision. A currently excused person is not newly refusing;
the UI leads with the current hold, labels W as historical and suppresses its
delay countdown while held. The read path never changes the decision or creates
an assignment. No save field, system or dependency is added. An empty hold is
not proof of task feasibility. This checkpoint covers existing decision rows;
people never considered for an offer and impossible-task causes still need
separate admission evidence. Verification artifacts live in
`/Users/rexxa/work/v5m2-data/onhold-20261219/`.

## REVIEW-2 evidence and forecast acceptance (2026-12-19)

PLANNER D-M2-2 clarifies that predicted and actual **bands** must match;
legitimate input changes may move W within that band. This supersedes the
open exact-W requirement recorded in the rest checkpoint above. Retain both
values and assert the observed resumed band in Rust and the live UI.

A controlled 30-resident generated colony isolates temperament differences
under one dangerous zone order. Export actual JobAssignSystem held decisions
and load that saved state through the ordinary bridge for the review clip.
The fixture explicitly documents controlled inputs; it is not evidence that
a natural owner-play session or the unfinished escort remedy is accepted.
No production simulation policy, save schema, dependency or locale key is added.
Evidence directory: `/Users/rexxa/work/v5m2-data/review2-20261219/`.

## Idle admission holds and interrupted expedition cleanup (2026-12-19)

Expose the existing assignment need predicate as a target-valued read and let
its boolean admission wrapper use the same result. The bridge builds one local
food-choice index per snapshot and reuses it for idle/leisure held-decision rows.
Food requires available edible stock; thirst and personal sleep retain their
existing admission semantics. Never generate W for a person not yet offered work.
Expedition retirement compares the current state with the executor's expected
job state: cancel owned work, otherwise release the job while preserving the
survival state and target. This is interruption safety, not completed return travel.
No saved state, dependencies or locale keys change. Evidence:
`/Users/rexxa/work/v5m2-data/prefilters-20261219/`.

## Active expedition workers return home (2026-12-19)

Retirement releases real jobs through existing cancellation, then records an
optional `OrderReturn` destination: reachable home settlement, then hearth,
with deterministic ties. Existing A* movement and tile cadence own travel.
Needs, draft/flight and combat retain authority; new work, teaching and leisure
wait for arrival. Missing or lost reachability releases the hold. The named
codec follows OrderRest: omit it in untouched worlds, retain historical empty
archetypes after removal, preserve the format32 tail. No new target/job kind,
system, dependency or locale key.

Only actual Job holders at retirement are recalled. Earlier completed or
interrupted workers without Job have no retained expedition membership;
historical W is not evidence of participation. Evidence and verification:
`/Users/rexxa/work/v5m2-data/return-20261219/`.

## Physical extra ration (2026-12-19)

A grant pays one additional edible piece per person per order through the existing
meal lifecycle, including ledger, freshness, origin and meal history. Only own
carry or food at the current tile is eligible: remote instant debit was rejected.
An optional `OrderRation` named ECS codec records paid order ids without changing
the existing format32 tail; untouched worlds omit it, historical empty archetypes
retain it. The existing W reward input reads this entitlement on actual admission.
The bridge exposes authoritative eligibility and the person card reuses remedy
buttons with en/ko cost and receipt text. Predictions retain the D-M2-2 band rule.
This bounded action is not remote food delivery or the final owner demonstration.
Evidence: `/Users/rexxa/work/v5m2-data/ration-20261219/`.


## Completed expedition participation (2026-12-19)

Record order IDs only after actual Job assignment in an optional per-person
component. Held will decisions are not evidence of participation: petitioners
and delayed candidates may never work. At retirement, merge these IDs with
active-job ownership, queue the existing physical return, and remove retired
IDs. Preserve unrelated ongoing work and survival destinations; return waits
behind those commitments. The named optional codec also feeds state hashing
and retains used empty archetypes for exact save continuation. Existing saves
without this component still load; completed historical participation cannot
be inferred safely. Rejected: deriving membership from held W or retaining
finished Jobs, which fabricates participation or reservations respectively.
Evidence: `/Users/rexxa/work/v5m2-data/return-history-20261219/` (verification
receipts recorded separately). No final playable or performance acceptance.

D-M2-3 card presentation: round milli-point values only at display time, never
reclassify the stored band from rounded W. The Reason line selects current work
before newer retained decisions, labels inactive decisions as held, then summarizes its hold or band and largest
displayed negative contribution. Preserve the ordinary mind reason only when
no order decision exists; disabled non-link reasons reuse the bone foreground.
No localization keys or simulation arithmetic changed. Map icons/bubbles,
order summary remain separate work. The log-only safe diagnostic uses the same
30 rested seed100 founders and nearby recorded order, with predators removed
(risk 0 rather than 0.1). Each candidate is isolated in a cloned world to avoid
reservation censoring: 30 actual jobs, Accept30, W72.5 each, no negative term.
This is controlled admission evidence, not natural cohort gameplay.


### Map feedback and staffing summary (2026-12-19, planner D-M2-3)
Reuse `labels3d.gd` and the cached `get_chieftain_orders` snapshot; join decisions by AgentId and draw at the existing rendered body. Select an active assignment before a newer candidate decision, then suppress completed acceptance; never revive an older refusal by filtering before selection. Holds override the stored band. Refusal speech is a presentation-time transition hint, not a new simulation event. Bubbles expire while paused and reset with the world.
Order summaries distinguish requested/minimum/maximum staffing and actual Jobs from retained decisions; hold counts replace the stored band and refusal terms summarize the largest negatives. No new read API or simulation state. Controlled saved fixtures and windowed evidence do not replace natural-session or performance acceptance. Evidence: `/Users/rexxa/work/v5m2-data/map-feedback-20261219/`.


### Reachable expedition return fallback (2026-12-19)
A lost route retries the existing `order_return::begin` destination selection;
arrival releases the hold directly. Include all real hearth buildings alongside
settlement homes so an unreachable first hearth does not hide another reachable
camp. Member settlement preference and stable distance/tile ordering remain.
Navigation already invalidates a blocked path and plans a detour; reuse it.
Do not clear a survival SeekTarget or cancel an unrelated commitment while
retargeting. No reachable home still releases the hold to avoid permanent work
exclusion. No new persisted state or dependency. Verification receipts live in
`/Users/rexxa/work/v5m2-data/return-repath-20261219/`; final acceptance is separate.


### Visible expedition returns (2026-12-19)
Read existing `OrderReturn` components into a separate AgentId-sorted `returns`
array on the cached chieftain snapshot. Expired order records are already removed;
do not retain fictional orders, fabricate a will decision, or add saved UI state.
Show the saved destination in the order panel and person card, with a return map
arrow or current hold marker. Survival and commitment holds remain distinct from
historical W. Arrival or loss of all destinations clears the existing component
and therefore the display. Controlled fixtures and physical expiry/arrival tests
are separate from natural-session acceptance. Evidence:
`/Users/rexxa/work/v5m2-data/return-ui-20261219/`.


### Threat holds on retained decisions (2026-12-19)
Read `Fleeing` and `Drafted` ahead of queued rest, as return rows already do.
Flight uses wildlife state rather than the person combat-pair set, so a generic
Job target loses the actual reason. Reuse combat/commitment reason keys without
changing W, simulation admission or saves. Regression checks preserve held
decisions and read-only save bytes, including rest coexisting with flight/draft.
Evidence: `/Users/rexxa/work/v5m2-data/hold-threat-20261219/`. No-decision
feasibility, escorts/reassignment and natural-session acceptance remain pending.

### Terminal remedy eligibility (2026-12-19)
Rest admission checked only an expedition's deadline, while ration admission separately
checked physical stock. Before assignment retired a stock-complete order, the UI could
still enable rest and record an unnecessary work exemption. Share the existing stock
and deadline predicate with retirement; remove the ration-only duplicate. A regression
first reproduced the enabled rest action, then verifies rejection, unchanged fatigue/W,
read-only bridge eligibility and byte-identical command replay after save/load. No new
saved state, UI text or simulation system; other unfinished M2 remedies remain pending.

### Physical expedition escorts (2026-12-19)
Append `OrderEscorts` to the recorded command enum and an optional `OrderEscort`
component on each of two existing defenders. Reuse draft movement and combat;
select idle armed adults by AgentId, preserving needs and commitments. Defenders
rendezvous at the actual owned resource target before any risk reduction; this
avoids deadlocking a distant petitioner. Retarget after completed/reserved work.
Only two present, live, armed defenders enable the authored 500-permille discount
within four tiles. Hunt/attack predators at the post receive ordinary attacks.
Manual draft commands detach ownership so pair cleanup never undrafts a new
manual assignment. Lost coverage interrupts accepted work without deleting the
prior refusal/delay history. Save registration preserves empty archetypes and
omits the codec for untouched worlds. UI makes the work-zone/armed-idle scope
explicit; one active guard pair per work-zone order, with other order families
and replacement still outside this slice. No dependency or new runtime system.
Evidence and limitations live in
`/Users/rexxa/work/v5m2-data/escort-resume-20261219/` (original interrupted evidence remains in `escorts-20261219`).

D-M2-4 resume: compare the effective risk after real guard coverage, so a new
predator threat interrupts the accepted hold even while both guards remain.
When guards resume their post, drop their outgoing fights using the existing
combat helper; retain incoming fights. Both defects have focused regression
cases. Keep Cargo-capable documentation commands under the same mux2 lock and
pass-local Cargo/TMP environment as builds.

Full workspace fixtures exposed a diagnostic coupled to the current save version.
Keep the life-clock boundary at its historical format 31 for both rejection and
its message; a later format bump must not relabel that migration milestone.
The genuine legacy fixtures and an always-run exact-message assertion cover it.
The policy round-trip test now checks the current save version instead of a stale
format-31 literal; the chieftain command test still explicitly requires format 32.
Its format-29 colony rejection and baseline compatibility assertions are retained.

### Screen-space order badge groups (D-M2-5, 2026-12-19)
Cluster visible projected order badges by their real label rectangles, including
transitive overlap and the wider count labels. Sort by AgentId for deterministic
membership, preserve each person's bits/state, and rebuild from individual
positions each frame so separated people recover their individual glyphs.
Reuse the existing state icons and refusal timer; display one refusal bubble per
group. Suppress redundant population counts when everyone at a spot has an order
badge; keep useful mixed/unmarked totals clear of the order rectangles. No sim,
bridge, saved state, localization, or dependency change. Actual paused 30-person
zoom checks and co-located renderer regressions preserve native snapshots.
Isolated clustering timings are diagnostic only, not frame/tick acceptance.


### Named work-zone replacement (2026-12-19)
A replacement must represent a feasible physical task, not just a higher W.
Share the existing task input constructor and assignment eligibility, choose one
real work-zone target, then rank eligible residents by W and AgentId. Append a
recorded command carrying source/order/replacement identities; stale previews
reject instead of silently borrowing a different person. Persist only optional
source-owned intent and order-specific exemption, leaving HeldDecision and the
format-32 base layout unchanged. Ordinary assignment owns will delays, reservations,
worker caps, needs and actual movement; no receipt fabricates acceptance.
The bridge exposes the exact identity and predicted band. Replaced source rows
remain historical but leave current response totals/map badges. Reuse the existing
card and shared evaluator; no new service, system, dependency or parallel scheduler.
This slice is work-zone only; build/food replacement and broad impossible-reason
projection remain separate. Evidence is external under `reassign-20261219`.
A pending alternate cannot itself delegate another task: reject the chain before
creating source exemption, preserving the first promised assignment. Regression
was observed red before this guard. Native pending/fulfilled saves preserve bridge
views and replay bytes; the minimal four-system job fixture is not a native loader
fixture. Window evidence is controlled, not final natural-play acceptance.


### Resident holds before assignment (2026-12-19)
Expose a separate sorted resident-holds projection only while the shared runtime
order-liveness predicate finds a live order. Reuse the existing food-choice and
need/commitment checks; exclude non-apprentice children and residents already
represented by a retained decision or physical return. This is a resident's
current hold, not membership in any order, a feasibility proof, or a will score.
Keep rows limited to AgentId and reason. The existing order panel and person
card render localized holds and select the real resident, with no remedy buttons
or fabricated refusal. No new saved state, command, system or dependency.
Tests cover actual pre-decision states, physical food availability, sleep guards,
terminal expedition liveness, child filtering, clearing, and native save/read
invariance. Window fixtures are controlled, not natural owner-session evidence.
Broader path/material/tool/tech reasons require scheduler offer explanations;
do not infer those from bridge placement previews. External evidence belongs to
`/Users/rexxa/work/v5m2-data/preassignment-20261219/`.


### Expedition prerequisites before will (2026-12-19)
Project path and practitioner-knowledge blockers per resident and live work-zone
order, using scheduler-owned target prerequisites. Emit a reason only when every
live target still owned by that order fails these prerequisites; an alternative
that passes suppresses the explanation. Reservations, staffing caps and optional
axes are not impossibility. Exclude current holds and retained order decisions.
Render selectable localized rows and person-card reasons separately from W and
public refusal. No new saved state, command, runtime system or dependency.
Build/material/tool-specific prerequisites are not inferred from placement
previews and remain outstanding, as do build/food reassignment and final natural
owner play. Evidence: `/Users/rexxa/work/v5m2-data/impossible-20261219/`.
