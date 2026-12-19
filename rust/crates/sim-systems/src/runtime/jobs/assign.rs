//! JobAssignSystem: gives available colonists a job — by work type: Craft > Build (deliver, then build) > Quarry > Chop > Split > Haul.
//!
//! Priority: 124 (`JOB_ASSIGN_PRIORITY`). Interval: 1 tick. Gate: `WorldRules.colony`.
//! Reads: `Agent`, `Position`, `AgentState`, `Job`, `Child`, `PorterTrip`, `Hunger`, `Thirst`, `Sleep`, `Temperament`, `OrderReturn`, `OrderExpedition`, `OrderReassignment`; `SimResources.colony` (trees, designations, ground items, zones, reservations, footprints), `combat_pairs`, `rules.colony`; colony sites (`ColonySite`, `MaterialNeeds`, `ConstructionSite`); `SimResources.chieftain` (player orders and held will)
//! Writes: `Job`, `OrderReturn` (physical expedition return), `OrderExpedition` (actual participants), `OrderReassignment` (pending fulfillment/terminal cleanup), `SeekTarget`, `AgentState` (`Seeking { Job }`); `SimResources.colony.reservations`, `colony.designations` (standing food demand), `colony.tallies`, `spatial.colony` (rebuilt when the overlay changed); `chieftain` (terminal orders and held decisions); `Mood` (public refusal witnesses), `chronicle`
//! Events: chronicle `OrderRefused` on entry into public refusal
//!
//! An agent is available when it is an adult or elder (no `Child`), not on a
//! porter trip, holds no `Job`, is not in a combat pair, and is `Idle` or at
//! leisure (`Seeking`/`Consuming { Activity }`): jobs replace leisure and idle
//! time, never survival work (ADR 0013). Under the economy the assignment runs
//! in rounds of (priority level, work type) — level 1 first, work types in the
//! M2 goal 3.6 order — serving in each round the people with that level for it,
//! highest skill for it first, then ascending `AgentId` (M3 goal 3.4); without
//! it (M1 rules) each person in `AgentId` order takes the first work type with a
//! target. Economy rounds first recover loose fuel at the worker's hauling
//! priority, so equal-priority production cannot leave usable fuel stranded.
//! An existing active fuel bill also precedes equal-priority construction when
//! physical night fuel is short, regardless of who planned it or steward mode.
//! Targets lie within
//! `job_scan_radius` (Chebyshev), nearest first, ties by `(y, x)` (goal 7.2),
//! found through the spatial index (`SimResources.spatial`, M1.5 goal 6.2).
//! Reservations are written at once, so a later agent this tick sees them.
//! M4 (ADR 0024): under `ColonyRule::knowledge` a craft, a build, a quarry, a
//! dig or a clay pit is offered only to a practitioner of its gate
//! (`knowledge::gates()`, the person's cached bitset); apprenticeship sessions
//! are given first (`teach::assign`), after open orders are tidied.
//! A worker leaving leisure keeps its `Activity` component for one tick:
//! the routine's own cleanup at 125 records it as interrupted.
//! SIMFIX1 (ADR 0082): a job is admitted only when its estimate ([`admission_estimate`]) ends before the
//! person's bedtime − slack ([`admission_horizon`]) when there is somewhere to sleep and,
//! for a long job, keeps hunger and thirst below their seek thresholds (`data/colony/daylife.ron`).
use hecs::{Entity, World};
use sim_core::colony::knowledge::KnowledgeMask;
use sim_core::colony::{
    BillMode, ItemKind, ItemSpec, Job, JobKind, JobStage, ReserveKey, SkillKind, Skills, Tool,
    WorkPriorities, WorkType,
};
use sim_core::components::{
    Agent, AgentId, AgentState, Child, Elder, PorterTrip, Position, SeekTarget, TargetKind,
};
use sim_core::rules::ColonyRule;
use sim_core::spatial::ChunkIndex;
use sim_engine::{RuntimeSystem, SimResources};
use std::collections::BTreeMap;

use super::bills::{bill_count, maintain_count, selected_tool};
use super::cancel::reserve;
use super::food_transfers::haul_room as room_on;
use super::items::{chebyshev, colony_sites, SiteView};
use sim_core::colony::knowledge::{gates, Knowledge};

mod reassign_offer;
use reassign_offer::{available_for_work, designated_target, designation_known, task_fetch};
pub(super) use reassign_offer::{replacement_offer, replacement_target_exists};
pub use reassign_offer::{work_zone_prefilter, work_zone_targets, WorkZoneTargets};

/// Priority of [`JobAssignSystem`].
pub const JOB_ASSIGN_PRIORITY: u32 = 124;

/// See the module header.
#[derive(Debug, Default)]
pub struct JobAssignSystem {
    harvest: super::harvest::HarvestIndex,
    food: crate::runtime::food::choice::FoodChoiceIndex,
}

impl JobAssignSystem {
    /// A fresh system.
    pub fn new() -> Self {
        Self::default()
    }
}

fn conservative_night_rate_at(resources: &SimResources, night: u64) -> Option<u32> {
    let firewood = resources.rules.society.firewood?;
    use crate::runtime::settlement::firewood::{severity_level_at, winter_burn_per_hour};
    let base = u32::from(winter_burn_per_hour(resources, &firewood, night));
    // Cover the authored possible increase without reading a future nightly draw.
    let step = if severity_level_at(resources, &firewood, night).is_some()
        && firewood
            .winter_night_burn_permille
            .is_some_and(|weights| weights[2] > 0)
    {
        u32::from(firewood.winter_night_burn_step)
    } else {
        0
    };
    Some(base + step)
}

fn conservative_tonight_need(resources: &SimResources) -> Option<u32> {
    let firewood = resources.rules.society.firewood?;
    let night = crate::runtime::settlement::firewood::night_tick_at(
        resources,
        &firewood,
        resources.current_tick,
    );
    let rate = conservative_night_rate_at(resources, night)?;
    Some(
        crate::runtime::settlement::fire::effective_burn_per_hour(resources, rate)
            * crate::runtime::settlement::firewood::burn_hours(&firewood),
    )
}

// Authored possibility, not a prediction of this year's keyed draw or mercy/history.
pub(super) fn possible_winter_cold_factor<'a>(
    rule: &sim_core::rules::StoryRule,
    schedule: &sim_core::colony::content::PressureSchedule,
    definitions: impl Iterator<Item = &'a sim_core::colony::content::PressureDef>,
) -> u32 {
    use sim_core::colony::content::PressureMechanic;
    definitions
        .filter(|def| def.mechanic == PressureMechanic::Cold && def.enabled(rule))
        .filter(|def| {
            let code = def.identity.code;
            let mut previous = 0;
            let drawn = schedule.seasons.get(&3).is_some_and(|rows| {
                rows.iter().any(|row| {
                    let positive = row.upper_exclusive > previous;
                    previous = row.upper_exclusive;
                    positive && row.kind.is_some_and(|kind| kind.code() == code)
                })
            });
            drawn
                || (def.due_days.is_some()
                    && def.due_seasons.contains(&3)
                    && schedule.due_order.iter().any(|kind| kind.code() == code))
                || (schedule.minor.is_some_and(|kind| kind.code() == code)
                    && schedule.minor_seasons.contains(&3))
        })
        .map(|def| def.resolve_rule(rule).snap_burn_permille)
        .max()
        .unwrap_or(1000)
}

fn prospective_fuel_need(resources: &SimResources) -> Option<u32> {
    let current = conservative_tonight_need(resources)?;
    if crate::runtime::resource_regen::season_at(resources).is_none_or(|(season, _)| season != 3) {
        return Some(current);
    }
    let Some(rule) = crate::runtime::story::rule(resources) else {
        return Some(current);
    };
    let catalog = sim_core::colony::content::installed_or_bundled();
    let factor =
        possible_winter_cold_factor(&rule, catalog.pressure_schedule(), catalog.pressures());
    let per_hour = (u64::from(conservative_night_rate_at(
        resources,
        resources.current_tick,
    )?) * u64::from(factor))
    .div_ceil(1000);
    let hours =
        crate::runtime::settlement::firewood::burn_hours(&resources.rules.society.firewood?);
    Some(current.max(u32::try_from(per_hour.saturating_mul(u64::from(hours))).unwrap_or(u32::MAX)))
}

/// CONTENT1: the steward's food-security horizon is short (`FoodPlan::horizon_permille`).
fn food_horizon_short(world: &World, resources: &SimResources) -> bool {
    if !resources.steward.enabled {
        return false;
    }
    let Ok(data) = sim_core::colony::steward::rules() else {
        return false;
    };
    data.rules
        .iter()
        .filter(|rule| {
            resources.steward.scope.permits(rule.scope)
                && (!rule.extended || resources.steward.extended)
        })
        .find_map(|rule| match &rule.action {
            sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
            _ => None,
        })
        .is_some_and(|policy| {
            // D-CONTENT1-6: food before crafts only for the lean season (preparation window or
            // winter). Outside it the immediate shortfall rule governs, as in BASE; a horizon kept
            // short by a scene without enough wild food otherwise starves every craft (c2_chain_bronze).
            (policy.lean.is_none() || crate::runtime::steward::food::winter_near(resources))
                && crate::runtime::steward::food::horizon_short(world, resources, policy, 0)
        })
}

fn immediate_food_shortfall(world: &World, resources: &SimResources) -> bool {
    if !resources.steward.enabled {
        return false;
    }
    let Ok(data) = sim_core::colony::steward::rules() else {
        return false;
    };
    data.rules
        .iter()
        .filter(|rule| {
            resources.steward.scope.permits(rule.scope)
                && (!rule.extended || resources.steward.extended)
        })
        .find_map(|rule| match &rule.action {
            sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
            _ => None,
        })
        .is_some_and(|policy| {
            let food = crate::runtime::steward::food::summary(world, resources, policy);
            food.usable_units
                < food
                    .daily_milli
                    .saturating_mul(u64::from(policy.reserve_days))
                    .div_ceil(1000)
        })
}

#[derive(Clone, Copy)]
enum Admission {
    Normal,
    LooseFuel,
    UrgentFuel,
    Edible,
    /// Fill the player's minimum food staffing before ordinary discretionary work.
    FoodMinimum,
    /// An explicit recorded replacement precedes discretionary work.
    Reassign,
    /// PLAY0d option A (D-PLAY0-43): the last round of the tick: an idle person (hauling enabled)
    /// takes an open unclaimed harvest order, with no food-shortfall test.
    OpenHarvest,
}

/// PLAY0a (brief §2.2): inside one priority pass, rounds run by their work domain's player level
/// (1 first), then the domain's policy.ron weight; ties keep the authored order (stable sort), so
/// every domain at the default level reproduces it exactly. Rounds outside every domain sit at the
/// default level. The edible-haul round is Food.
fn domain_order(
    rounds: &mut [(u8, Option<WorkType>, Admission)],
    policy: &sim_core::colony::policy::PlayerPolicy,
) {
    use sim_core::colony::policy::{data, Domain, DEFAULT_LEVEL};
    if policy.domains == [DEFAULT_LEVEL; 5] {
        return;
    }
    let data = data();
    rounds.sort_by_key(|&(pass, work, admission)| {
        let domain = match admission {
            Admission::Edible | Admission::OpenHarvest | Admission::FoodMinimum => {
                Some(Domain::Food)
            }
            Admission::LooseFuel | Admission::Reassign => None,
            Admission::Normal | Admission::UrgentFuel => work.and_then(|w| data.domain_of(w)),
        };
        let (level, weight) =
            domain.map_or((DEFAULT_LEVEL, 0), |d| (policy.level(d), data.weight(d)));
        (pass, level, weight)
    });
}

fn urgent_fuel_bill(resources: &SimResources) -> bool {
    let Some(tonight) = prospective_fuel_need(resources) else {
        return false;
    };
    // Planning permission does not suspend existing bills. The urgent round
    // still requires an active fuel bill and cannot admit gather fallback.
    super::hearth::night_fuel_shortfall(resources, tonight)
}

/// Whether reserve gathering can yield to an admitted urgent food harvest.
pub(super) fn reserve_gather_food_urgent(world: &World, resources: &SimResources) -> bool {
    let Some(tonight) = conservative_tonight_need(resources) else {
        return false;
    };
    // Stored fuel covers every hearth; promises and shared loose
    // piles cannot make an unfed hearth safe for this exception.
    if resources.settlements.is_empty()
        || resources.settlements.values().any(|s| {
            s.stockpile
                .get(&sim_core::components::ResourceKind::Wood)
                .copied()
                .unwrap_or(0)
                < tonight
        })
    {
        return false;
    }
    let Ok(data) = sim_core::colony::steward::rules() else {
        return false;
    };
    data.rules
        .iter()
        .find_map(|r| {
            if !resources.steward.scope.permits(r.scope)
                || (r.extended && !resources.steward.extended)
            {
                return None;
            }
            match &r.action {
                sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
                _ => None,
            }
        })
        .is_some_and(|policy| {
            let food = crate::runtime::steward::food::summary(world, resources, policy);
            food.usable_units < food.daily_milli.div_ceil(1000)
        })
}

/// Items on their way to each site, by `(site centre, kind)` (sum of `Deliver` jobs' amounts).
pub fn in_transit(world: &World) -> BTreeMap<((u32, u32), ItemKind), u16> {
    let mut out = BTreeMap::new();
    for (_, job) in world.query::<&Job>().iter() {
        if let JobKind::Deliver { site, .. } = job.kind {
            *out.entry((site, job.item)).or_insert(0) += job.amount;
        }
    }
    out
}

/// Firewood units the colony still lacks (M2 goal 3.8): the larger of the
/// hearth's need (`hearth::hearth_need`) and every firewood `Maintain` target,
/// minus the settlements' wood, the firewood a hearth can use (stockpiles and
/// hearth piles, loads in haulers' hands, crafts under way) and a carry per
/// gather job under way.
pub fn gather_shortfall(world: &World, res: &SimResources) -> u32 {
    let mut want = super::hearth::hearth_need(res);
    for shop in res.colony.workshops.values() {
        for bill in &shop.bills {
            let firewood = bill
                .recipe
                .recipe()
                .is_some_and(|r| r.output.0.definition().fuel_units == Some(1));
            if let (BillMode::Maintain(n), true, false) = (bill.mode, firewood, bill.suspended) {
                want = want.max(u32::from(n));
            }
        }
    }
    let carry = res.rules.colony.map_or(10, |r| {
        u32::from(r.carry(ItemKind::role("deadwood_output")))
    });
    let gathering = world
        .query::<&Job>()
        .iter()
        .filter(|(_, j)| matches!(j.kind, JobKind::Gather { .. }))
        .count() as u32;
    // Only firewood a hearth can use counts (DECISIONS D19): stacks lying
    // elsewhere (a released gatherer's load) are not fed and must not stop gathering.
    let (ground, total) = ItemKind::all()
        .filter(|kind| kind.definition().fuel_units == Some(1))
        .fold((0u32, 0u32), |(ground, total), kind| {
            (
                ground + res.colony.ground_total(kind) as u32,
                total + maintain_count(world, res, kind),
            )
        });
    let usable = total.saturating_sub(ground.saturating_sub(super::hearth::feedable_firewood(res)));
    let held = super::hearth::settlement_wood(res) + usable + gathering * carry;
    want.saturating_sub(held)
}

/// Items on their way to each workshop shelf, by `(workshop, kind)` (`Supply` jobs),
/// and the crafts in progress per bill (`Craft` jobs).
pub fn shelf_transit(world: &World) -> (BTreeMap<(u32, ItemKind), u16>, BTreeMap<u32, u32>) {
    let mut supply = BTreeMap::new();
    let mut crafting = BTreeMap::new();
    for (_, job) in world.query::<&Job>().iter() {
        match job.kind {
            JobKind::Supply { workshop, .. } => {
                *supply.entry((workshop, job.item)).or_insert(0) += job.amount;
            }
            JobKind::Craft { bill, .. } => *crafting.entry(bill).or_insert(0) += 1,
            _ => {}
        }
    }
    (supply, crafting)
}

/// Most crafts' inputs one supply trip brings (M3, DECISIONS D13).
pub const SUPPLY_CRAFTS: u32 = 5;

/// Which search a memo belongs to (see [`Memo`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Search {
    ShortSite,
    Stocked(ItemKind),
    AnyStack(ItemKind),
    SupplyStocked(ItemKind),
    SupplyStack(ItemKind),
    PotStock(ItemKind),
    ReadySite,
    MarkedTree,
    QuarryNode,
    Deadwood,
    Loose,
    LooseFuel,
    OpenCell(ItemSpec),
    ClearStack,
    DigMark,
    DeconMark,
    Restock,
    ClayMark,
    MineMark,
}

/// Searches that found no candidate anywhere on the map this tick. Within one
/// `JobAssignSystem` tick the candidates only shrink (each assignment adds
/// reservations and items in transit), so an empty search stays empty for
/// every later agent of the tick and is skipped (M1.5 DECISIONS D15). Fixed
/// fields and sparse per-kind maps: the memo is looked up for every agent.
#[derive(Debug, Default, Clone)]
struct Exhausted {
    short_site: Memo,
    ready_site: Memo,
    marked_tree: Memo,
    quarry_node: Memo,
    deadwood: Memo,
    loose: Memo,
    loose_fuel: Memo,
    clear: Memo,
    dig: Memo,
    decon: Memo,
    restock: Memo,
    clay: Memo,
    mine: Memo,
    stocked: BTreeMap<ItemKind, Memo>,
    any_stack: BTreeMap<ItemKind, Memo>,
    supply_stocked: BTreeMap<ItemKind, Memo>,
    supply_stack: BTreeMap<ItemKind, Memo>,
    pot_stock: BTreeMap<ItemKind, Memo>,
    open_cell: BTreeMap<ItemSpec, Memo>,
    /// M6a harvest designations, per (nav region, practitioner bits): both change what passes
    /// `harvest::pick`'s predicate, so neither may share another key's "empty" (R2-3).
    harvest: BTreeMap<(u32, KnowledgeMask), Memo>,
}

impl Exhausted {
    fn memo(&mut self, search: Search) -> &mut Memo {
        match search {
            Search::ShortSite => &mut self.short_site,
            Search::ReadySite => &mut self.ready_site,
            Search::MarkedTree => &mut self.marked_tree,
            Search::QuarryNode => &mut self.quarry_node,
            Search::Deadwood => &mut self.deadwood,
            Search::Loose => &mut self.loose,
            Search::LooseFuel => &mut self.loose_fuel,
            Search::ClearStack => &mut self.clear,
            Search::DigMark => &mut self.dig,
            Search::DeconMark => &mut self.decon,
            Search::Restock => &mut self.restock,
            Search::ClayMark => &mut self.clay,
            Search::MineMark => &mut self.mine,
            Search::Stocked(kind) => self.stocked.entry(kind).or_default(),
            Search::AnyStack(kind) => self.any_stack.entry(kind).or_default(),
            Search::SupplyStocked(kind) => self.supply_stocked.entry(kind).or_default(),
            Search::SupplyStack(kind) => self.supply_stack.entry(kind).or_default(),
            Search::PotStock(kind) => self.pot_stock.entry(kind).or_default(),
            Search::OpenCell(spec) => self.open_cell.entry(spec).or_default(),
        }
    }
}

/// What this tick has learned about one search: `empty` = nothing passes its
/// predicate anywhere on the map; `seen` = something did (a map-wide check
/// need not run again: if that candidate is taken later, the only cost is a
/// later miss that is not memoised — never a wrong answer).
#[derive(Debug, Default, Clone, Copy)]
struct Memo {
    empty: bool,
    seen: bool,
}

/// `index.nearest_where(pos, radius, pred)`, unless `memo` says nothing passes
/// `pred` anywhere; a miss runs one map-wide check per search and tick.
fn search<T: Copy + Ord>(
    index: &ChunkIndex<T>,
    pos: (u32, u32),
    radius: u32,
    memo: &mut Memo,
    mut pred: impl FnMut((u32, u32), &T) -> bool,
) -> Option<((u32, u32), T)> {
    if memo.empty {
        return None;
    }
    let found = index.nearest_where(pos, radius, &mut pred);
    if found.is_some() {
        memo.seen = true;
    } else if !memo.seen {
        if radius == u32::MAX || index.nearest_where(pos, u32::MAX, &mut pred).is_none() {
            memo.empty = true;
        } else {
            memo.seen = true;
        }
    }
    found
}

/// What one tick's assignment reads, besides the resources.
struct Ctx<'a> {
    rule: &'a ColonyRule,
    sites: &'a BTreeMap<(u32, u32), SiteView>,
    site_index: &'a ChunkIndex<()>,
    transit: &'a BTreeMap<((u32, u32), ItemKind), u16>,
    supply: &'a BTreeMap<(u32, ItemKind), u16>,
    crafting: &'a BTreeMap<u32, u32>,
    made: &'a BTreeMap<ItemKind, u32>,
    /// Deadwood spots with wood (M2), built on first use in a tick: most ticks
    /// need none (the colony is rarely short of firewood).
    deadwood: &'a std::cell::OnceCell<ChunkIndex<()>>,
    /// Pot positions are indexed once on first ingredient lookup in this pass.
    pot_sources: &'a std::cell::OnceCell<ChunkIndex<u32>>,
    /// The world (for the lazily computed firewood shortfall).
    world: &'a World,
    /// Whether firewood goes through jobs (M2 goal 3.8).
    by_jobs: bool,
    /// Firewood units still to gather this tick: computed on first use, then
    /// lowered by a carry per gather job taken (`None` = not computed yet).
    gather_short: &'a std::cell::Cell<Option<u32>>,
    /// The hearths (the gather fallback's drop when no cell has room), on first use.
    hearth: &'a std::cell::OnceCell<Vec<(u32, u32)>>,
    /// The agent's nav region (M3, ADR 0021): only targets reachable from it are offered.
    region: u32,
    agent: AgentId,
    entity: Entity,
    /// The agent's practitioner bitset (M4; all bits without the knowledge rule).
    practice: KnowledgeMask,
    order_counts: &'a BTreeMap<u64, usize>,
}

/// A picked job: kind, amount, item.
type Pick = (JobKind, u16, ItemKind);

/// The first job of work type `work` for an agent at `pos`, or `None`.
///
/// M1.5 (goal 6.2): every candidate search goes through the spatial index —
/// `ChunkIndex::nearest_where` returns the same tile the M1 linear
/// `min_by_key((Chebyshev distance, y, x))` over the filtered candidates
/// returned (ties `(y, x)`).
fn pick_work(
    res: &SimResources,
    ctx: &Ctx,
    work: WorkType,
    pos: (u32, u32),
    ex: &mut Exhausted,
    harvest: &mut super::harvest::HarvestIndex,
    fuel_bill_only: bool,
) -> Option<Pick> {
    if work == WorkType::Build
        && res.chieftain.orders.values().any(|order| match order.kind {
            sim_core::colony::chieftain::OrderKind::Build { site, .. } => {
                res.colony.buildings.sites.get(&site).is_some_and(|site| {
                    site.status == sim_core::colony::building_site::BuildingStatus::Building
                })
            }
            _ => false,
        })
    {
        for priority in 1..=4 {
            // Priority-specific misses cannot poison another priority's search memo.
            if let Some(pick) = pick_work_priority(
                res,
                ctx,
                work,
                pos,
                &mut Exhausted::default(),
                harvest,
                (fuel_bill_only, Some(priority)),
            ) {
                return Some(pick);
            }
        }
        return None;
    }
    pick_work_priority(res, ctx, work, pos, ex, harvest, (fuel_bill_only, None))
}

fn pick_work_priority(
    res: &SimResources,
    ctx: &Ctx,
    work: WorkType,
    pos: (u32, u32),
    ex: &mut Exhausted,
    harvest: &mut super::harvest::HarvestIndex,
    selection: (bool, Option<u8>),
) -> Option<Pick> {
    let (fuel_bill_only, build_priority) = selection;
    let colony = &res.colony;
    let index = &res.spatial.colony;
    let rule = ctx.rule;
    let radius = rule.job_scan_radius;
    let free_stack =
        |tile: &(u32, u32)| !colony.reservations.contains_key(&ReserveKey::Stack(*tile));
    // A stack of `kind` (any kind with `None`) someone may take (`zoned` = in a stockpile zone).
    let stack_of = |tile: (u32, u32), kind: Option<ItemKind>, zoned: Option<bool>| {
        colony.ground_items.get(&tile).is_some_and(|stack| {
            kind.is_none_or(|k| stack.kind == k)
                && stack.count > 0
                && free_stack(&tile)
                && zoned.is_none_or(|z| colony.zone_of_tile.contains_key(&tile) == z)
        })
    };
    let count = |tile: (u32, u32)| colony.ground_items.get(&tile).map_or(0, |s| s.count);
    // M3: a target the agent cannot walk to is not a candidate.
    let reach = |tile: (u32, u32)| res.nav.reaches(ctx.region, tile);
    let stack_of = |tile: (u32, u32), kind: Option<ItemKind>, zoned: Option<bool>| {
        stack_of(tile, kind, zoned) && reach(tile)
    };
    let permitted = |kind| {
        super::player_orders::has_room(res, ctx.order_counts, kind)
            && super::order_reassign::permits(ctx.world, res, ctx.entity, kind)
            && build_priority
                .is_none_or(|priority| super::player_orders::build_priority(res, kind) == priority)
    };
    match work {
        WorkType::Craft | WorkType::Split => {
            let supply_stack = |tile, kind, zoned| {
                stack_of(tile, kind, zoned)
                    && colony.ground_items.get(&tile).is_some_and(|stack| {
                        crate::runtime::food::storage::portable(
                            res,
                            sim_core::colony::food::FoodOwner::Ground(tile),
                            *stack,
                        )
                    })
            };
            // Workshops whose active bill is of this work type, nearest work tile
            // first (ties `(y, x)`, then id); workshops are few, so a sorted list
            // stands in for an index.
            let mut shops: Vec<(u32, u32, u32, u32)> = colony
                .workshops
                .values()
                .filter_map(|shop| {
                    // D-CONTENT1-7: a parked craft's bill is resumed before the active bill.
                    let bill =
                        shop.bill(super::processing::parked_bill(res, shop.id).or(shop.active)?)?;
                    let recipe = bill.recipe.recipe()?;
                    let tile = shop.work_tile();
                    // D-CONTENT1-10: a crafter's own interrupted work comes first, wherever it waits.
                    let d = if super::processing::owns_parked(res, shop.id, ctx.agent) {
                        0
                    } else {
                        chebyshev(pos, tile)
                    };
                    (recipe.work == work
                        && d <= radius
                        && reach(tile)
                        && (!fuel_bill_only || recipe.output.0.definition().fuel_units == Some(1)))
                    .then_some((d, tile.1, tile.0, shop.id))
                })
                .collect();
            shops.sort_unstable();
            for (_, _, _, id) in shops {
                let Some(shop) = colony.workshops.get(&id) else {
                    continue;
                };
                let Some(bill) = super::processing::parked_bill(res, id)
                    .or(shop.active)
                    .and_then(|b| shop.bill(b))
                else {
                    continue;
                };
                let Some(recipe) = bill.recipe.recipe() else {
                    continue;
                };
                if super::processing::parked(res, id, bill.id) {
                    // The consumed inputs wait in the workshop: a practitioner resumes the craft.
                    let to = shop.work_tile();
                    let allowed = !bill.suspended
                        && gates().recipe(recipe.id) & !ctx.practice == 0
                        && super::craft_food::permitted(res, shop, recipe, ctx.practice)
                        && super::processing::may_resume(ctx.world, res, id, bill.id, ctx.agent)
                            .is_some();
                    if allowed && !colony.reservations.contains_key(&ReserveKey::Bench(to)) {
                        return Some((
                            JobKind::Craft {
                                workshop: id,
                                bill: bill.id,
                                at: to,
                            },
                            0,
                            recipe.output.0,
                        ));
                    }
                    continue;
                }
                let in_progress = ctx.crafting.get(&bill.id).copied().unwrap_or(0);
                if bill.remaining().is_some_and(|left| left <= in_progress) {
                    continue; // every remaining craft is already being made
                }
                if let BillMode::Maintain(n) = bill.mode {
                    let made = ctx.made.get(&recipe.output.0).copied().unwrap_or(0);
                    if made >= u32::from(n) {
                        continue; // the stock (with crafts under way) is full
                    }
                }
                let to = shop.work_tile();
                // Supply: the first input short of one craft, from the nearest stack.
                // M3 (DECISIONS D13): a trip brings inputs for up to `SUPPLY_CRAFTS`
                // of the bill's remaining crafts (one craft's under M2 rules).
                let crafts = if rule.space.is_some() {
                    let left = match bill.mode {
                        BillMode::Make(_) => bill.remaining().unwrap_or(1),
                        BillMode::Maintain(n) => {
                            let made = ctx.made.get(&recipe.output.0).copied().unwrap_or(0);
                            u32::from(n)
                                .saturating_sub(made)
                                .div_ceil(u32::from(recipe.output.1.max(1)))
                        }
                    };
                    left.saturating_sub(in_progress).clamp(1, SUPPLY_CRAFTS) as u16
                } else {
                    1
                };
                // Bill ids are globally unique; this count comes from committed Craft jobs.
                // Urgent fuel may overlap a bounded refill with that bill's active craft.
                let prefetch =
                    (fuel_bill_only && in_progress > 0 && rule.space.is_some()).then(|| {
                        let remaining = match bill.mode {
                            BillMode::Make(_) => {
                                bill.remaining().unwrap_or(0).saturating_sub(in_progress)
                            }
                            BillMode::Maintain(n) => u32::from(n)
                                .saturating_sub(
                                    ctx.made.get(&recipe.output.0).copied().unwrap_or(0),
                                )
                                .div_ceil(u32::from(recipe.output.1.max(1))),
                        };
                        remaining.min(SUPPLY_CRAFTS) as u16
                    });
                let selected = selected_tool(res, shop, recipe);
                let mut needs = recipe.needs_with_tool(selected);
                let pot = super::craft_food::pot_need(res, shop, recipe, ctx.practice);
                if let Some(pot) = pot {
                    needs.push((pot, 1));
                }
                for &(kind, n) in &needs {
                    // M5: the knife is one blade, whatever the trip's crafts.
                    let knife = (recipe.tool.as_ref().is_some_and(|t| t.reusable)
                        && Some(kind) == selected)
                        || Some(kind) == pot;
                    let coming = ctx.supply.get(&(id, kind)).copied().unwrap_or(0);
                    let have = shop.shelved(kind) + coming;
                    let refill = if knife { None } else { prefetch };
                    let threshold = refill.map_or(n, |count| n.saturating_mul(count));
                    if have >= threshold {
                        continue;
                    }
                    let n = if knife {
                        n
                    } else {
                        n.saturating_mul(refill.unwrap_or(crafts))
                    };
                    let stocked = search(
                        &index.ground,
                        pos,
                        radius,
                        ex.memo(Search::SupplyStocked(kind)),
                        |t, _| supply_stack(t, Some(kind), Some(true)),
                    );
                    let source = stocked.or_else(|| {
                        search(
                            &index.ground,
                            pos,
                            radius,
                            ex.memo(Search::SupplyStack(kind)),
                            |t, _| supply_stack(t, Some(kind), None),
                        )
                    });
                    let source = source.or_else(|| {
                        kind.definition().food.as_ref()?;
                        let pots = ctx.pot_sources.get_or_init(|| {
                            ChunkIndex::from_entries(
                                res.food.pots.iter().map(|(&id, pot)| (pot.tile, id)),
                            )
                        });
                        search(
                            pots,
                            pos,
                            radius,
                            ex.memo(Search::PotStock(kind)),
                            |tile, &id| {
                                !colony.reservations.contains_key(&ReserveKey::Stack(tile))
                                    && res.nav.reaches(ctx.region, tile)
                                    && super::pot_supply::in_pot(res, id, kind).is_some()
                            },
                        )
                        .map(|(tile, _)| (tile, ()))
                    });
                    let mut source_kind = kind;
                    let source = source.or_else(|| {
                        if !knife {
                            return None;
                        }
                        for alternative in ItemKind::all()
                            .filter(|other| *other != kind && recipe.tool_matches(*other))
                        {
                            let stocked = search(
                                &index.ground,
                                pos,
                                radius,
                                ex.memo(Search::SupplyStocked(alternative)),
                                |t, _| supply_stack(t, Some(alternative), Some(true)),
                            );
                            let found = stocked.or_else(|| {
                                search(
                                    &index.ground,
                                    pos,
                                    radius,
                                    ex.memo(Search::SupplyStack(alternative)),
                                    |t, _| supply_stack(t, Some(alternative), None),
                                )
                            });
                            if found.is_some() {
                                source_kind = alternative;
                                return found;
                            }
                        }
                        None
                    });
                    if let Some((from, ())) = source {
                        let available = super::pot_supply::source(res, from, source_kind)
                            .map_or(0, |(_, stack)| stack.count);
                        let amount = rule.carry(source_kind).min(available).min(n - have);
                        return Some((
                            JobKind::Supply {
                                from,
                                workshop: id,
                                to,
                            },
                            amount,
                            source_kind,
                        ));
                    }
                }
                // Craft: every input on the shelf and the bench free.
                let ready = needs.iter().all(|&(kind, n)| shop.shelved(kind) >= n);
                // M4: only a practitioner of the recipe's gate crafts it.
                let allowed = gates().recipe(recipe.id) & !ctx.practice == 0
                    && super::craft_food::permitted(res, shop, recipe, ctx.practice);
                if ready && allowed && !colony.reservations.contains_key(&ReserveKey::Bench(to)) {
                    return Some((
                        JobKind::Craft {
                            workshop: id,
                            bill: bill.id,
                            at: to,
                        },
                        0,
                        recipe.output.0,
                    ));
                }
            }
            if work == WorkType::Split && !fuel_bill_only {
                return gather_pick(res, ctx, pos, ex);
            }
            None
        }
        WorkType::Build => {
            // M3: first carry the items off a space site's tile (it cannot be
            // built while they lie there; ADR 0022's haul-away).
            let on_space_site = |t: (u32, u32)| colony.space_sites.contains_key(&t);
            if let Some((from, ())) = search(
                &index.ground,
                pos,
                radius,
                ex.memo(Search::ClearStack),
                |t, _| {
                    on_space_site(t)
                        && stack_of(t, None, None)
                        && permitted(JobKind::Clear { from: t, to: t })
                },
            ) {
                if let Some(stack) = colony.ground_items.get(&from) {
                    let spec = stack.spec();
                    if let Some(to) = clear_destination(res, ctx, from, spec) {
                        let amount = rule
                            .carry(spec.kind)
                            .min(stack.count)
                            .min(room_on(res, to, spec));
                        if amount > 0 {
                            return Some((JobKind::Clear { from, to }, amount, spec.kind));
                        }
                    }
                }
            }
            // First half: deliver a material to the nearest site still short of one.
            let missing = |centre: &(u32, u32), kind: ItemKind| {
                ctx.sites.get(centre).and_then(|view| {
                    let coming = ctx.transit.get(&(*centre, kind)).copied().unwrap_or(0);
                    let short = view.needs.missing(kind).saturating_sub(coming);
                    (short > 0).then_some(short)
                })
            };
            let short_kinds = |centre: &(u32, u32)| -> Vec<ItemKind> {
                ctx.sites.get(centre).map_or(Vec::new(), |view| {
                    view.needs
                        .used()
                        .map(|line| line.kind)
                        .filter(|kind| missing(centre, *kind).is_some())
                        .collect()
                })
            };
            let short = search(
                ctx.site_index,
                pos,
                radius,
                ex.memo(Search::ShortSite),
                |c, _| {
                    reach(c) && !short_kinds(&c).is_empty() && permitted(JobKind::Build { site: c })
                },
            );
            if let Some((site, ())) = short {
                for kind in short_kinds(&site) {
                    let need = missing(&site, kind).unwrap_or(0);
                    let stocked = search(
                        &index.ground,
                        pos,
                        radius,
                        ex.memo(Search::Stocked(kind)),
                        |t, _| stack_of(t, Some(kind), Some(true)),
                    );
                    let source = stocked.or_else(|| {
                        search(
                            &index.ground,
                            pos,
                            radius,
                            ex.memo(Search::AnyStack(kind)),
                            |t, _| stack_of(t, Some(kind), None),
                        )
                    });
                    if let Some((from, ())) = source {
                        let amount = rule.carry(kind).min(count(from)).min(need);
                        return Some((JobKind::Deliver { from, site }, amount, kind));
                    }
                }
            }
            // Second half: build a site whose materials are all there (M3: a
            // space site also needs its tile clear of items).
            let ready = |centre: (u32, u32)| {
                ctx.sites.get(&centre).is_some_and(|view| {
                    permitted(JobKind::Build { site: centre })
                        && view.needs.complete()
                        && view.progress < view.required
                        && !colony.reservations.contains_key(&ReserveKey::Site(centre))
                        && !(on_space_site(centre) && colony.ground_items.contains_key(&centre))
                })
            };
            // M4: a site whose blueprint is gated is built only by its practitioners;
            // the memoised search stays person-independent, and a gated nearest site
            // falls back to an unmemoised search with the gate.
            let allowed = |c: (u32, u32)| {
                ctx.sites
                    .get(&c)
                    .is_none_or(|v| gates().build(v.site.kind) & !ctx.practice == 0)
            };
            if let Some((site, ())) = search(
                ctx.site_index,
                pos,
                radius,
                ex.memo(Search::ReadySite),
                |c, _| reach(c) && ready(c),
            ) {
                if allowed(site) {
                    return Some((
                        JobKind::Build { site },
                        0,
                        ItemKind::role("default_placeholder"),
                    ));
                }
                if let Some((site, ())) = ctx
                    .site_index
                    .nearest_where(pos, radius, |c, _| reach(c) && ready(c) && allowed(c))
                {
                    return Some((
                        JobKind::Build { site },
                        0,
                        ItemKind::role("default_placeholder"),
                    ));
                }
            }
            // M3: take apart what is marked for deconstruction.
            let open = |t: (u32, u32)| {
                colony.designations.get(&t) == Some(&sim_core::colony::Designation::Deconstruct)
                    && !colony.reservations.contains_key(&ReserveKey::Work(t))
                    && permitted(JobKind::Deconstruct { tile: t })
                    && super::space::built_at(res, t).is_some()
                    && reach(t)
            };
            search(
                &index.deconstruct,
                pos,
                radius,
                ex.memo(Search::DeconMark),
                |t, _| open(t),
            )
            .map(|(tile, ())| {
                (
                    JobKind::Deconstruct { tile },
                    0,
                    ItemKind::role("default_placeholder"),
                )
            })
        }
        WorkType::Mine => {
            // M3: the nearest marked hill tile someone can stand beside.
            let open = |t: (u32, u32)| {
                colony.designations.get(&t) == Some(&sim_core::colony::Designation::Dig)
                    && !colony.reservations.contains_key(&ReserveKey::Work(t))
                    && super::space::diggable(res, t)
                    && reach(t)
            };
            let may = |d: sim_core::colony::Designation| designation_known(d, ctx.practice);
            let dig = if may(sim_core::colony::Designation::Dig) {
                search(&index.dig, pos, radius, ex.memo(Search::DigMark), |t, _| {
                    open(t)
                })
                .map(|(tile, ())| (JobKind::Dig { tile }, 0, ItemKind::role("excavated_stone")))
            } else {
                None
            };
            if dig.is_some() {
                return dig;
            }
            // C2-b: then the nearest marked, still-yielding ore deposit no one has taken.
            if may(sim_core::colony::Designation::Mine) {
                let ore = |t: (u32, u32)| {
                    designated_target(res, JobKind::Mine { node: t }, ctx.region)
                        && permitted(JobKind::Mine { node: t })
                };
                let found = search(
                    &index.mine,
                    pos,
                    radius,
                    ex.memo(Search::MineMark),
                    |t, _| ore(t),
                )
                .map(|(node, ())| {
                    (
                        JobKind::Mine { node },
                        0,
                        ItemKind::role("default_placeholder"),
                    )
                });
                if found.is_some() {
                    return found;
                }
            }
            if !may(sim_core::colony::Designation::ClayPit) {
                return None;
            }
            // M4: then the nearest marked clay bank no one has taken.
            let clay = |t: (u32, u32)| {
                designated_target(res, JobKind::DigClay { node: t }, ctx.region)
                    && permitted(JobKind::DigClay { node: t })
            };
            search(
                &index.clay,
                pos,
                radius,
                ex.memo(Search::ClayMark),
                |t, _| clay(t),
            )
            .map(|(node, ())| (JobKind::DigClay { node }, 0, ItemKind::role("clay_output")))
        }
        WorkType::Quarry
            if !designation_known(sim_core::colony::Designation::Quarry, ctx.practice) =>
        {
            None
        }
        WorkType::Quarry => {
            let quarriable = |tile: (u32, u32)| {
                designated_target(res, JobKind::Quarry { node: tile }, ctx.region)
                    && permitted(JobKind::Quarry { node: tile })
            };
            search(
                &index.quarry,
                pos,
                radius,
                ex.memo(Search::QuarryNode),
                |t, _| quarriable(t),
            )
            .map(|(node, ())| {
                (
                    JobKind::Quarry { node },
                    0,
                    ItemKind::role("default_placeholder"),
                )
            })
        }
        // M5 (ADR 0028): the nearest huntable deer (a tracking practitioner only).
        WorkType::Hunt => {
            if let Some(o) =
                super::livestock::pick_slaughter(res, ctx.practice, ctx.region, pos, radius)
            {
                return Some((
                    JobKind::Slaughter {
                        animal: o.animal,
                        at: o.gate,
                    },
                    0,
                    ItemKind::role("default_placeholder"),
                ));
            }
            if let Some(o) =
                super::livestock::pick_capture(res, ctx.practice, ctx.region, pos, radius)
            {
                return Some((
                    JobKind::Capture {
                        animal: o.wild,
                        pen: o.pen,
                    },
                    0,
                    ItemKind::role("default_placeholder"),
                ));
            }
            super::hunt::pick(res, ctx.practice, ctx.region, pos, radius)
                .map(|(animal, _)| (JobKind::Hunt { animal }, 0, ItemKind::role("grazer_meat")))
        }
        WorkType::Chop => {
            // The nearest marked tree no one has taken.
            let choppable = |tile: (u32, u32)| {
                designated_target(res, JobKind::Chop { tree: tile }, ctx.region)
                    && permitted(JobKind::Chop { tree: tile })
            };
            search(
                &index.marked,
                pos,
                radius,
                ex.memo(Search::MarkedTree),
                |t, _| choppable(t),
            )
            .map(|(tree, ())| {
                (
                    JobKind::Chop { tree },
                    0,
                    ItemKind::role("default_placeholder"),
                )
            })
        }
        WorkType::Haul => {
            if let Some(o) = super::livestock::pick_milk(res, ctx.practice, ctx.region, pos, radius)
            {
                return Some((
                    JobKind::Milk {
                        animal: o.animal,
                        at: o.gate,
                    },
                    0,
                    ItemKind::role("default_placeholder"),
                ));
            }
            if let Some(job) =
                super::field::pick(res, ctx.agent, ctx.practice, ctx.region, pos, radius, true)
            {
                return Some(job);
            }
            // M5.5 (ADR 0032): items owed to a trading caravan first, carried to its spot.
            if let Some(c) = colony.neighbours.trading_caravan() {
                let spot = c.spot.unwrap_or(c.pos);
                // An entry whose stack now holds another kind is skipped, so it cannot hide a later entry on that tile.
                let owed = c
                    .owed
                    .iter()
                    .filter(|(t, kind, n)| {
                        *n > 0
                            && chebyshev(pos, *t) <= radius
                            && stack_of(*t, None, Some(true))
                            && colony.ground_items.get(t).is_some_and(|s| s.kind == *kind)
                    })
                    .min_by_key(|(t, ..)| (chebyshev(pos, *t), t.1, t.0));
                if let Some(&(from, kind, n)) = owed {
                    let amount = rule.carry(kind).min(n).min(count(from));
                    if amount > 0 {
                        return Some((JobKind::Trade { from, to: spot }, amount, kind));
                    }
                }
            }
            // M5.5 (ADR 0028 amendment): a kill's leftovers first — the hide, meat the hunter could not carry.
            let carcass = colony
                .wildlife
                .carcasses
                .iter()
                .copied()
                .filter(|t| chebyshev(pos, *t) <= radius && stack_of(*t, None, Some(false)))
                .min_by_key(|t| (chebyshev(pos, *t), t.1, t.0));
            if let Some(from) = carcass {
                if let Some(spec) = colony.ground_items.get(&from).map(|s| s.spec()) {
                    let open = |cell: (u32, u32)| {
                        room_on(res, cell, spec) > 0
                            && !colony.reservations.contains_key(&ReserveKey::Cell(cell))
                            && reach(cell)
                    };
                    let clean = super::food_storage::clean_from(res, ctx.region, from, spec, false);
                    let cell = clean.map(|(tile, _)| tile).or_else(|| {
                        index
                            .cells
                            .nearest_where(from, u32::MAX, |c, _| open(c))
                            .map(|(to, ())| prefer_covered(res, ctx, from, to, &open))
                    });
                    if let Some(to) = cell {
                        let amount = rule
                            .carry(spec.kind)
                            .min(count(from))
                            .min(clean.map_or_else(|| room_on(res, to, spec), |(_, room)| room));
                        if amount > 0 {
                            return Some((JobKind::Haul { from, to }, amount, spec.kind));
                        }
                    }
                }
            }
            if let Some(job) =
                super::field::pick(res, ctx.agent, ctx.practice, ctx.region, pos, radius, false)
            {
                return Some(job);
            }
            let query = super::harvest::HarvestQuery {
                practice: ctx.practice,
                region: ctx.region,
                pos,
                radius,
            };
            let memo = ex.harvest.entry((ctx.region, ctx.practice)).or_default();
            if !memo.empty {
                // R2-3: same contract as `search` — a map-wide miss is memoised for the tick.
                if let Some(job) =
                    super::harvest::pick_permitted(res, harvest, query, false, |plant| {
                        permitted(JobKind::Harvest { plant })
                    })
                {
                    memo.seen = true;
                    return Some((job.kind, job.amount, job.item));
                }
                if !memo.seen {
                    let wide = super::harvest::HarvestQuery {
                        radius: u32::MAX,
                        ..query
                    };
                    if radius == u32::MAX
                        || super::harvest::pick_permitted(res, harvest, wide, false, |plant| {
                            permitted(JobKind::Harvest { plant })
                        })
                        .is_none()
                    {
                        memo.empty = true;
                    } else {
                        memo.seen = true;
                    }
                }
            }
            loose_haul(res, ctx, pos, ex, false).or_else(|| restock(res, ctx, pos, ex))
        }
    }
}

/// The nearest loose stack with a reachable compatible destination. Fuel
/// recovery has its own source memo so a fuel miss cannot hide other items.
fn loose_haul(
    res: &SimResources,
    ctx: &Ctx,
    pos: (u32, u32),
    ex: &mut Exhausted,
    fuel_only: bool,
) -> Option<Pick> {
    let colony = &res.colony;
    let index = &res.spatial.colony;
    loop {
        let blocked: Vec<ItemSpec> = ex
            .open_cell
            .iter()
            .filter(|(_, memo)| memo.empty)
            .map(|(spec, _)| *spec)
            .collect();
        let source = if fuel_only {
            Search::LooseFuel
        } else {
            Search::Loose
        };
        let (from, ()) = search(
            &index.ground,
            pos,
            ctx.rule.job_scan_radius,
            ex.memo(source),
            |tile, _| {
                !colony.zone_of_tile.contains_key(&tile)
                    && !super::food_storage::hearth_store(res, tile)
                    && !colony.reservations.contains_key(&ReserveKey::Stack(tile))
                    && res.nav.reaches(ctx.region, tile)
                    && colony.ground_items.get(&tile).is_some_and(|stack| {
                        stack.count > 0
                            && (!fuel_only || stack.kind.definition().fuel_units == Some(1))
                            && !blocked.contains(&stack.spec())
                    })
            },
        )?;
        let stack = colony.ground_items.get(&from)?;
        let spec = stack.spec();
        let open = |cell: (u32, u32)| {
            room_on(res, cell, spec) > 0
                && !colony.reservations.contains_key(&ReserveKey::Cell(cell))
                && res.nav.reaches(ctx.region, cell)
        };
        let clean = super::food_storage::clean_from(res, ctx.region, from, spec, false);
        let cell = clean.map(|(tile, _)| tile).or_else(|| {
            search(
                &index.cells,
                from,
                u32::MAX,
                ex.memo(Search::OpenCell(spec)),
                |cell, _| open(cell),
            )
            .map(|(to, ())| prefer_covered(res, ctx, from, to, &open))
        });
        if let Some(to) = cell {
            let amount = ctx
                .rule
                .carry(spec.kind)
                .min(stack.count)
                .min(clean.map_or_else(|| room_on(res, to, spec), |(_, room)| room));
            return Some((JobKind::Haul { from, to }, amount, spec.kind));
        }
        // A full-map miss remains valid as this tick only adds reservations.
        ex.memo(Search::OpenCell(spec)).empty = true;
        // Both source predicates now exclude this spec; their earlier sightings
        // cannot prevent a new global absence proof. Existing empty flags hold.
        ex.loose.seen = false;
        ex.loose_fuel.seen = false;
    }
}

/// The Split fallback (M2 goal 3.8): while the colony is short of firewood
/// and no firewood bill can run, gather the nearest deadwood spot no one has
/// taken, for the stockpile cell nearest it that takes firewood, or the hearth
/// pile when none has room.
fn gather_pick(res: &SimResources, ctx: &Ctx, pos: (u32, u32), ex: &mut Exhausted) -> Option<Pick> {
    if !ctx.by_jobs {
        return None;
    }
    let short = ctx.gather_short.get().unwrap_or_else(|| {
        let v = gather_shortfall(ctx.world, res);
        ctx.gather_short.set(Some(v));
        v
    });
    if short == 0 {
        return None;
    }
    let colony = &res.colony;
    let free = |tile: (u32, u32)| {
        res.wood_tiles.get(&tile).is_some_and(|units| *units > 0)
            && !colony.reservations.contains_key(&ReserveKey::Wood(tile))
            && res.nav.reaches(ctx.region, tile)
    };
    let deadwood = ctx.deadwood.get_or_init(|| {
        let mut index = ChunkIndex::new();
        for (tile, units) in &res.wood_tiles {
            if *units > 0 {
                index.insert(*tile, ());
            }
        }
        index
    });
    let (spot, ()) = search(
        deadwood,
        pos,
        ctx.rule.job_scan_radius,
        ex.memo(Search::Deadwood),
        |t, _| free(t),
    )?;
    let spec = ItemSpec::raw(
        ItemKind::role("deadwood_output"),
        Some(sim_core::colony::materials::OAK),
    );
    let open = |cell: (u32, u32)| {
        room_on(res, cell, spec) > 0
            && !colony.reservations.contains_key(&ReserveKey::Cell(cell))
            && res.nav.reaches(ctx.region, cell)
    };
    let cell = res
        .spatial
        .colony
        .cells
        .nearest_where(spot, u32::MAX, |c, _| open(c))
        .map(|(c, ())| c);
    // The settlement's hearth (the feed reads its pile), nearest the spot when several.
    let near = ctx
        .hearth
        .get_or_init(|| super::hearth::hearth_tiles(res))
        .iter()
        .copied()
        .min_by_key(|t| (chebyshev(spot, *t), t.1, t.0));
    let to = cell.or(near)?;
    Some((
        JobKind::Gather { spot, to },
        0,
        ItemKind::role("deadwood_output"),
    ))
}

/// The best unreserved axe stack on a stockpile cell within `reach` of `pos`
/// that the agent can walk to: the fastest (M4: a ground-stone axe before a
/// stone axe, by `axe_permille`), then the highest quality, then the nearest
/// `(distance, y, x)` (M2 goal 3.7).
/// `faster_than`: an upgrade search for a worker who already holds an axe of that speed;
/// only `tool`-tagged (cast metal) axes strictly faster than it qualify.
fn best_axe(
    res: &SimResources,
    pos: (u32, u32),
    reach: u32,
    faster_than: Option<u32>,
) -> Option<(u32, u32)> {
    let region = res.nav.region_of(pos);
    let colony = &res.colony;
    let index = &res.spatial.colony.ground;
    let chunks = reach / sim_core::spatial::CHUNK + 1;
    let mut best: Option<(u32, std::cmp::Reverse<u8>, u32, u32, u32)> = None;
    for r in 0..=chunks {
        for &(tile, ()) in index.ring(pos, r) {
            let d = chebyshev(pos, tile);
            let Some(stack) = colony.ground_items.get(&tile) else {
                continue;
            };
            let Some(speed) = sim_core::colony::skills::axe_permille(
                stack.kind,
                sim_core::colony::quality_bucket(stack.quality),
            ) else {
                continue;
            };
            if faster_than.is_some_and(|held| {
                speed >= held || !stack.kind.definition().tags.iter().any(|t| t == "tool")
            }) {
                continue;
            }
            if d > reach
                || !colony.zone_of_tile.contains_key(&tile)
                || colony.reservations.contains_key(&ReserveKey::Stack(tile))
                || !res.nav.reaches(region, tile)
            {
                continue;
            }
            let key = (speed, std::cmp::Reverse(stack.quality), d, tile.1, tile.0);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        }
    }
    best.map(|(_, _, _, y, x)| (x, y))
}

/// A person's skill level for work type `work` (M3 goal 3.4 tie-break):
/// crafting counts the best of `crafts` (the skills of the crafts on offer;
/// knapping and woodworking when none is), splitting woodworking, hauling none.
pub fn skill_for(skills: &Skills, work: WorkType, crafts: &[SkillKind]) -> u8 {
    match work {
        WorkType::Craft if !crafts.is_empty() => {
            crafts.iter().map(|k| skills.level(*k)).max().unwrap_or(0)
        }
        WorkType::Craft => skills
            .level(SkillKind::Knap)
            .max(skills.level(SkillKind::Woodwork)),
        WorkType::Build => skills.level(SkillKind::Build),
        WorkType::Quarry => skills.level(SkillKind::Quarry),
        WorkType::Chop => skills.level(SkillKind::Chop),
        WorkType::Split => skills.level(SkillKind::Woodwork),
        WorkType::Haul => 0,
        WorkType::Mine => skills.level(SkillKind::Mining),
        WorkType::Hunt => skills.level(SkillKind::Hunting),
    }
}

/// M3 (ADR 0023): with no loose stack left, carry stock lying on an open-air
/// stockpile cell into a roofed storehouse cell that takes it (the nearest
/// such stack, then the covered cell nearest it).
fn restock(res: &SimResources, ctx: &Ctx, pos: (u32, u32), ex: &mut Exhausted) -> Option<Pick> {
    if ctx.rule.space.is_none() || !crate::runtime::rooms::storehouse_exists(res) {
        return None;
    }
    let colony = &res.colony;
    let outdoor = |t: (u32, u32)| {
        colony.zone_of_tile.contains_key(&t)
            && !crate::runtime::rooms::covered(res, t)
            && colony.ground_items.get(&t).is_some_and(|s| s.count > 0)
            && !colony.reservations.contains_key(&ReserveKey::Stack(t))
            && res.nav.reaches(ctx.region, t)
    };
    let (from, ()) = search(
        &res.spatial.colony.ground,
        pos,
        ctx.rule.job_scan_radius,
        ex.memo(Search::Restock),
        |t, _| outdoor(t),
    )?;
    let stack = colony.ground_items.get(&from)?;
    let spec = stack.spec();
    let clean = super::food_storage::clean_from(res, ctx.region, from, spec, true);
    let (to, ()) = clean.map(|(tile, _)| (tile, ())).or_else(|| {
        res.spatial
            .colony
            .cells
            .nearest_where(from, u32::MAX, |c, _| {
                crate::runtime::rooms::covered(res, c)
                    && room_on(res, c, spec) > 0
                    && !colony.reservations.contains_key(&ReserveKey::Cell(c))
                    && res.nav.reaches(ctx.region, c)
            })
    })?;
    let amount = ctx
        .rule
        .carry(spec.kind)
        .min(stack.count)
        .min(clean.map_or_else(|| room_on(res, to, spec), |(_, room)| room));
    (amount > 0).then_some((JobKind::Haul { from, to }, amount, spec.kind))
}

/// M3 (ADR 0023): with a roofed storehouse, a hauled stack goes to the nearest
/// open cell under its roof unless that is more than
/// `SpaceRule::storehouse_bonus_tiles` farther than the nearest open cell
/// `nearest` (the bonus is worth that many tiles of distance).
fn prefer_covered(
    res: &SimResources,
    ctx: &Ctx,
    from: (u32, u32),
    nearest: (u32, u32),
    open: &dyn Fn((u32, u32)) -> bool,
) -> (u32, u32) {
    let Some(bonus) = ctx.rule.space.map(|s| s.storehouse_bonus_tiles) else {
        return nearest;
    };
    if crate::runtime::rooms::covered(res, nearest)
        || !crate::runtime::rooms::storehouse_exists(res)
    {
        return nearest;
    }
    let reach = chebyshev(from, nearest).saturating_add(bonus);
    res.spatial
        .colony
        .cells
        .nearest_where(from, reach, |c, _| {
            crate::runtime::rooms::covered(res, c) && open(c)
        })
        .map_or(nearest, |(c, ())| c)
}

/// Where the items cleared off a space site go (M3): the nearest open
/// stockpile cell that takes them, else the nearest tile within 12 that can
/// hold them, is not a site and is not reserved; both reachable.
fn clear_destination(
    res: &SimResources,
    ctx: &Ctx,
    from: (u32, u32),
    spec: ItemSpec,
) -> Option<(u32, u32)> {
    let colony = &res.colony;
    let free = |c: (u32, u32)| {
        room_on(res, c, spec) > 0
            && !colony.reservations.contains_key(&ReserveKey::Cell(c))
            && res.nav.reaches(ctx.region, c)
    };
    if let Some((cell, ())) = res
        .spatial
        .colony
        .cells
        .nearest_where(from, u32::MAX, |c, _| free(c))
    {
        return Some(cell);
    }
    let (w, h) = (res.tile_grid.width, res.tile_grid.height);
    for r in 1..=12u32 {
        let (cx, cy) = (i64::from(from.0), i64::from(from.1));
        let r = i64::from(r);
        for y in (cy - r)..=(cy + r) {
            for x in (cx - r)..=(cx + r) {
                if (x - cx).abs().max((y - cy).abs()) != r || x < 0 || y < 0 {
                    continue;
                }
                let t = (x as u32, y as u32);
                if t.0 < w && t.1 < h && free(t) {
                    return Some(t);
                }
            }
        }
    }
    None
}

/// The first job for an agent at `pos` in work-type order, or `None`.
fn pick(
    res: &SimResources,
    ctx: &Ctx,
    priorities: &WorkPriorities,
    pass: u8,
    pos: (u32, u32),
    ex: &mut Exhausted,
    harvest: &mut super::harvest::HarvestIndex,
) -> Option<Pick> {
    WorkType::ALL
        .into_iter()
        .filter(|w| pass == 0 || priorities.level(*w) == pass)
        .find_map(|work| pick_work(res, ctx, work, pos, ex, harvest, false))
}

impl RuntimeSystem for JobAssignSystem {
    fn name(&self) -> &str {
        "JobAssignSystem"
    }

    fn priority(&self) -> u32 {
        JOB_ASSIGN_PRIORITY
    }

    fn tick_interval(&self) -> u64 {
        1
    }

    fn tick(&mut self, world: &mut World, resources: &mut SimResources) {
        let Some(rule) = resources.rules.colony else {
            return;
        };
        super::player_orders::retire_zones(world, resources);
        super::order_rest::refresh(world, resources);
        super::order_reassign::refresh(world, resources);
        crate::runtime::nav::ensure(resources);
        super::order_return::refresh(world, resources);
        crate::runtime::cultivation::update(resources);
        let tick = resources.current_tick;
        if tick.is_multiple_of(60) {
            super::food_transfers::retry_stranded(world, resources);
        }
        // M4: open apprenticeship orders whose people are gone or done are closed first.
        if rule.knowledge.is_some() && !resources.colony.teach_orders.is_empty() {
            super::teach::tidy(world, resources);
        }
        crate::runtime::nav::ensure(resources);
        // (id, entity, tile, work priorities, holds a tool, skills, practitioner bits)
        type Row = (
            AgentId,
            Entity,
            (u32, u32),
            WorkPriorities,
            bool,
            Skills,
            KnowledgeMask,
        );
        let knowledge_rule = rule.knowledge;
        let gating = knowledge_rule.is_some();
        // A person already due for food, water or an available bed must not
        // claim a reservation that the decision pass will immediately release.
        self.food.refresh(resources);
        super::obedience::refresh_active(world, resources, &self.food);
        let mut available: Vec<Row> = world
            .query::<(
                &Agent,
                &Position,
                &AgentState,
                Option<&WorkPriorities>,
                Option<&Elder>,
                Option<&Tool>,
                Option<&Skills>,
                Option<&Knowledge>,
            )>()
            .without::<&Job>()
            .without::<&sim_core::colony::Carry>()
            .without::<&PorterTrip>()
            .iter()
            .filter(|(entity, _)| available_for_work(world, resources, *entity, &self.food))
            .map(
                |(entity, (agent, pos, _, priorities, elder, tool, skills, knowledge))| {
                    let mut p = priorities
                        .copied()
                        .unwrap_or(WorkPriorities::defaults(elder.is_some()));
                    // v5 M1b: apprentices do not hunt (no combat).
                    if crate::runtime::agent::aging::apprentice(world, resources, entity) {
                        p.levels[WorkType::Hunt.code() as usize] = 0;
                    }
                    let skills = skills.copied().unwrap_or_default();
                    let practice = if gating {
                        knowledge.map_or(KnowledgeMask::ZERO, |k| k.work_mask())
                    } else {
                        KnowledgeMask::MAX
                    };
                    (
                        agent.id,
                        entity,
                        (pos.x, pos.y),
                        p,
                        tool.is_some(),
                        skills,
                        practice,
                    )
                },
            )
            .collect();
        if available.is_empty() && resources.colony.teach_orders.is_empty() {
            return;
        }
        available.sort_by_key(|row| row.0);
        let food_available: Vec<_> = if super::player_orders::food_order(resources).is_some() {
            available
                .iter()
                .filter(|row| row.3.level(WorkType::Haul) > 0)
                .map(|row| row.2)
                .collect()
        } else {
            Vec::new()
        };
        let (food_short, food_minimum) =
            super::player_orders::prepare_food(world, resources, &food_available);
        let mut food_workers = if food_short {
            world
                .query::<&Job>()
                .iter()
                .filter(|(_, job)| super::player_orders::edible_harvest(resources, job.kind))
                .count()
        } else {
            0
        };
        resources.spatial.colony.refresh(&resources.colony);
        resources
            .colony
            .unreachable
            .retain(|_, until| *until > tick);
        let sites = colony_sites(world);
        let mut site_index = ChunkIndex::new();
        for centre in sites.keys() {
            site_index.insert(*centre, ());
        }
        let mut transit = in_transit(world);
        let (mut supply, mut crafting) = shelf_transit(world);
        // `Maintain` counts of every output kind (BillSystem's count), updated
        // as crafts are taken this tick.
        let mut made: BTreeMap<ItemKind, u32> = BTreeMap::new();
        for shop in resources.colony.workshops.values() {
            for bill in &shop.bills {
                if let (BillMode::Maintain(_), Some(r)) = (bill.mode, bill.recipe.recipe()) {
                    made.entry(r.output.0)
                        .or_insert_with(|| bill_count(world, resources, r.output.0));
                }
            }
        }
        // M2 goal 3.8: the gather fallback's inputs.
        let by_jobs = super::hearth::firewood_by_jobs(resources);
        let deadwood = std::cell::OnceCell::new();
        let pot_sources = std::cell::OnceCell::new();
        let gather_short = std::cell::Cell::new(None);
        let hearth = std::cell::OnceCell::new();
        let urgent_food = std::cell::OnceCell::new();
        let immediate_food = std::cell::OnceCell::new();
        let mut order_counts = super::player_orders::counts(world, resources);
        let mut taken: Vec<(Entity, Job, (u32, u32))> = Vec::new();
        // M3: the "found nothing" memos hold per nav region (the searches filter by it).
        let mut exhausted: BTreeMap<u32, Exhausted> = BTreeMap::new();
        // M2 (goal 3.6, DECISIONS D14): passes by priority level — level 1
        // first, then 2, … 4, so a person with priority 1 gets first pick of
        // that work. M3 (goal 3.4, M3 DECISIONS D3): within a level, one round
        // per work type (tie-break order), and in it the people with that level
        // for it ordered by their skill for it, highest first, then `AgentId`.
        // Recover loose fuel before competing work at the same hauling priority.
        // Higher priorities still run first; disabled hauling never enters this
        // round. Without the economy keep the original per-person M1 pass.
        let rounds: Vec<(u8, Option<WorkType>, Admission)> = if rule.economy.is_some() {
            (1..=sim_core::colony::skills::LOWEST_PRIORITY)
                .flat_map(|pass| {
                    // CONTENT1: the edible-harvest round comes before the craft round when food is
                    // short (immediate need, or the steward's food-security horizon), so food work
                    // outranks crafts and trade at the same priority level.
                    std::iter::once((pass, Some(WorkType::Haul), Admission::LooseFuel)).chain(
                        WorkType::ALL.into_iter().flat_map(move |work| {
                            (work == WorkType::Craft)
                                .then_some((pass, Some(WorkType::Haul), Admission::Edible))
                                .into_iter()
                                .chain(std::iter::once((pass, Some(work), Admission::Normal)))
                                .chain((work == WorkType::Craft).then_some((
                                    pass,
                                    Some(WorkType::Split),
                                    Admission::UrgentFuel,
                                )))
                        }),
                    )
                })
                .chain(std::iter::once((u8::MAX, None, Admission::OpenHarvest)))
                .collect()
        } else {
            vec![(0, None, Admission::Normal)]
        };
        let mut rounds = rounds;
        domain_order(&mut rounds, &resources.policy);
        if food_short && food_minimum > food_workers {
            rounds.insert(0, (0, None, Admission::FoodMinimum));
        }
        if world
            .query::<&sim_core::colony::chieftain::OrderReassignment>()
            .iter()
            .next()
            .is_some()
        {
            rounds.insert(0, (0, None, Admission::Reassign));
        }
        let pending: std::collections::BTreeSet<_> = available
            .iter()
            .filter_map(|row| super::order_reassign::pending(world, row.0).map(|_| row.0))
            .collect();
        // Lessons and dressing cannot borrow someone promised by a recorded replacement.
        let mut assigned = pending.clone();
        // M4: today's apprenticeship sessions first (both partners must be free).
        if let Some(k) = knowledge_rule {
            super::teach::assign(world, resources, &k, &mut assigned, &mut taken, &self.food);
        }
        // M5 (ADR 0029): the dressing pass, hourly while "everyone in hides" is on.
        if rule.wildlife.is_some() && !resources.colony.dress_off && tick.is_multiple_of(60) {
            let free: Vec<(AgentId, Entity, (u32, u32))> =
                available.iter().map(|row| (row.0, row.1, row.2)).collect();
            super::hunt::dress(world, resources, &free, &mut assigned, &mut taken);
        }
        assigned.retain(|id| !pending.contains(id));
        // The skills of the crafts on offer (active bills of work type Craft), for the craft round's order.
        let mut craft_skills: Vec<SkillKind> = resources
            .colony
            .workshops
            .values()
            .filter_map(|shop| shop.bill(shop.active?)?.recipe.recipe())
            .filter(|r| r.work == WorkType::Craft)
            .map(|r| r.skill)
            .collect();
        craft_skills.sort_unstable();
        craft_skills.dedup();
        // (Option B below: people who fall through every round.)
        for (pass, work, admission) in rounds {
            let mut order: Vec<&Row> = available
                .iter()
                .filter(|row| {
                    !assigned.contains(&row.0)
                        && pending.contains(&row.0) == matches!(admission, Admission::Reassign)
                        && work.is_none_or(|w| row.3.level(w) == pass)
                        && (!matches!(admission, Admission::OpenHarvest | Admission::FoodMinimum)
                            || row.3.level(WorkType::Haul) > 0)
                })
                .collect();
            if order.is_empty() {
                continue;
            }
            // Ground reservations can change between rounds; physical food stock cannot.
            if matches!(admission, Admission::UrgentFuel) && !urgent_fuel_bill(resources) {
                continue;
            }
            if matches!(admission, Admission::Edible)
                && (!*immediate_food.get_or_init(|| {
                    food_short
                        || immediate_food_shortfall(world, resources)
                        || food_horizon_short(world, resources)
                }) || conservative_tonight_need(resources)
                    .is_some_and(|night| super::hearth::night_fuel_shortfall(resources, night)))
            {
                continue;
            }
            if let Some(w) = work {
                order.sort_by_key(|row| {
                    (
                        std::cmp::Reverse(skill_for(&row.5, w, &craft_skills)),
                        row.0,
                    )
                });
            }
            'person: for &&(id, entity, pos, priorities, _has_tool, _, practice) in &order {
                if matches!(admission, Admission::FoodMinimum) && food_workers >= food_minimum {
                    break;
                }
                let ctx = Ctx {
                    rule: &rule,
                    sites: &sites,
                    site_index: &site_index,
                    transit: &transit,
                    supply: &supply,
                    crafting: &crafting,
                    made: &made,
                    deadwood: &deadwood,
                    pot_sources: &pot_sources,
                    world,
                    by_jobs,
                    gather_short: &gather_short,
                    hearth: &hearth,
                    region: resources.nav.region_of(pos),
                    practice,
                    agent: id,
                    entity,
                    order_counts: &order_counts,
                };
                // FRAME1 F0: the PLAY0d bedtime re-offer was removed (it broke c2_chain_bronze); one offer per round.
                let (kind, amount, item, fetch, target) = 'offer: {
                    // Exemptions differ by resident, so their search misses cannot be shared.
                    let mut local_exhausted = Exhausted::default();
                    let ex = if world
                        .get::<&sim_core::colony::chieftain::OrderReassignment>(entity)
                        .is_ok()
                    {
                        &mut local_exhausted
                    } else {
                        exhausted.entry(ctx.region).or_default()
                    };
                    let found = if matches!(admission, Admission::Reassign) {
                        super::order_reassign::pending(world, id).and_then(|(order, kind)| {
                            replacement_offer(
                                world,
                                resources,
                                entity,
                                order,
                                kind.source(),
                                &order_counts,
                                &self.food,
                            )
                            .filter(|(actual, _, _)| *actual == kind)
                        })
                    } else if matches!(admission, Admission::LooseFuel) {
                        loose_haul(resources, &ctx, pos, ex, true)
                    } else if matches!(
                        admission,
                        Admission::Edible | Admission::OpenHarvest | Admission::FoodMinimum
                    ) {
                        super::harvest::pick_permitted(
                            resources,
                            &mut self.harvest,
                            super::harvest::HarvestQuery {
                                practice,
                                region: ctx.region,
                                pos,
                                radius: rule.job_scan_radius,
                            },
                            true,
                            |plant| {
                                super::order_reassign::permits(
                                    world,
                                    resources,
                                    entity,
                                    JobKind::Harvest { plant },
                                ) && super::player_orders::has_room(
                                    resources,
                                    &order_counts,
                                    JobKind::Harvest { plant },
                                )
                            },
                        )
                        .map(|job| (job.kind, job.amount, job.item))
                    } else {
                        match work {
                            Some(w) => pick_work(
                                resources,
                                &ctx,
                                w,
                                pos,
                                ex,
                                &mut self.harvest,
                                matches!(admission, Admission::UrgentFuel),
                            ),
                            None => pick(
                                resources,
                                &ctx,
                                &priorities,
                                pass,
                                pos,
                                ex,
                                &mut self.harvest,
                            ),
                        }
                    };
                    let found = if matches!(found, Some((JobKind::Gather { .. }, ..)))
                        && resources.steward.enabled
                        && priorities.level(WorkType::Haul) > 0
                        && priorities.level(WorkType::Haul) <= priorities.level(WorkType::Split)
                        && *urgent_food.get_or_init(|| reserve_gather_food_urgent(world, resources))
                    {
                        // Replace only automatic reserve gathering, preserving explicit
                        // work priorities and the ordinary reservation/commit path.
                        super::harvest::pick_permitted(
                            resources,
                            &mut self.harvest,
                            super::harvest::HarvestQuery {
                                practice,
                                region: ctx.region,
                                pos,
                                radius: rule.job_scan_radius,
                            },
                            true,
                            |plant| {
                                super::order_reassign::permits(
                                    world,
                                    resources,
                                    entity,
                                    JobKind::Harvest { plant },
                                ) && super::player_orders::has_room(
                                    resources,
                                    &order_counts,
                                    JobKind::Harvest { plant },
                                )
                            },
                        )
                        .map(|job| (job.kind, job.amount, job.item))
                        .or(found)
                    } else {
                        found
                    };
                    let Some((kind, amount, item)) = found else {
                        continue 'person;
                    };
                    // Livestock uses the shared revalidating admission used by mind callers.
                    let livestock_offer = match kind {
                        JobKind::Capture { .. } => super::livestock::pick_capture(
                            resources,
                            practice,
                            resources.nav.region_of(pos),
                            pos,
                            rule.job_scan_radius,
                        )
                        .map(super::livestock::Offer::Capture),
                        JobKind::Milk { .. } => super::livestock::pick_milk(
                            resources,
                            practice,
                            resources.nav.region_of(pos),
                            pos,
                            rule.job_scan_radius,
                        )
                        .map(super::livestock::Offer::Milk),
                        JobKind::Slaughter { .. } => super::livestock::pick_slaughter(
                            resources,
                            practice,
                            resources.nav.region_of(pos),
                            pos,
                            rule.job_scan_radius,
                        )
                        .map(super::livestock::Offer::Slaughter),
                        _ => None,
                    };
                    if matches!(
                        kind,
                        JobKind::Capture { .. } | JobKind::Milk { .. } | JobKind::Slaughter { .. }
                    ) {
                        if livestock_offer.is_some_and(|offer| {
                            super::livestock::start(world, resources, entity, offer)
                        }) {
                            assigned.insert(id);
                        }
                        continue 'person;
                    }
                    // M3: a target this person found unreachable lately is skipped.
                    if resources
                        .colony
                        .unreachable
                        .get(&(id, kind.source()))
                        .is_some_and(|until| *until > tick)
                    {
                        continue 'person;
                    }
                    // A chopper without a tool stops for the best axe in a stockpile on the way;
                    // M5: a hunter without one for a spear (else a knife).
                    let fetch = task_fetch(world, resources, entity, pos, kind);
                    // M5: a hunt walks to the deer's tile (its `source` is not a tile).
                    let target = match kind {
                        JobKind::Hunt { animal } => resources
                            .colony
                            .wildlife
                            .animals
                            .get(&animal)
                            .map_or(pos, |a| a.pos),
                        _ => kind.source(),
                    };
                    // SIMFIX1 (F4) / WORK1: no new job that cannot end before bedtime or would outlast a need.
                    if !admits(
                        world,
                        resources,
                        &self.food,
                        (entity, id, pos),
                        fetch,
                        target,
                        kind,
                    ) {
                        continue 'person;
                    }
                    if !super::player_orders::has_room(resources, &order_counts, kind) {
                        continue 'person;
                    }
                    if let Some(order) = super::player_orders::order_for(resources, kind) {
                        if !super::obedience::admit(world, resources, entity, order, kind, target) {
                            continue 'person;
                        }
                    }
                    break 'offer (kind, amount, item, fetch, target);
                };
                let job = Job {
                    kind,
                    stage: JobStage::ToSource,
                    taken_at: tick,
                    amount,
                    item,
                    material: None,
                    fetch,
                    best_distance: chebyshev(pos, fetch.unwrap_or(target)),
                    progress_tick: tick,
                };
                if let Some(order) = super::player_orders::order_for(resources, kind) {
                    *order_counts.entry(order).or_default() += 1;
                }
                if food_short && super::player_orders::edible_harvest(resources, kind) {
                    food_workers += 1;
                }
                for key in job.keys() {
                    reserve(resources, key, id);
                }
                match kind {
                    JobKind::Deliver { site, .. } => {
                        *transit.entry((site, item)).or_insert(0) += amount;
                    }
                    JobKind::Supply { workshop, .. } => {
                        *supply.entry((workshop, item)).or_insert(0) += amount;
                    }
                    JobKind::Gather { .. } => {
                        let carry = u32::from(rule.carry(ItemKind::role("deadwood_output")));
                        gather_short.set(gather_short.get().map(|v| v.saturating_sub(carry)));
                    }
                    JobKind::Craft { bill, workshop, .. } => {
                        *crafting.entry(bill).or_insert(0) += 1;
                        let output = resources
                            .colony
                            .workshops
                            .get(&workshop)
                            .and_then(|shop| shop.bill(bill))
                            .and_then(|b| b.recipe.recipe())
                            .map(|r| r.output);
                        if let Some((kind, n)) = output {
                            if let Some(count) = made.get_mut(&kind) {
                                *count += u32::from(n);
                            }
                        }
                    }
                    _ => {}
                }
                resources.colony.tallies.jobs_taken += 1;
                *resources
                    .colony
                    .tallies
                    .taken_by
                    .entry((id, kind.code()))
                    .or_insert(0) += 1;
                taken.push((entity, job, fetch.unwrap_or(target)));
                assigned.insert(id);
            }
        }
        // PLAY0d option B (D-PLAY0-44): a person with hauling on who fell through every round, while
        // stored food lasts under 3 days, marks the nearest ripe edible plant for harvest. Rate limit
        // without saved state: each person once per game hour, on the minute equal to their id mod 60.
        if rule.economy.is_some()
            && resources.steward.enabled
            && crate::runtime::steward::permits_food_gathering(resources)
        {
            let mut tile_for_hour: Option<Option<(u32, u32)>> = None;
            for row in &available {
                if assigned.contains(&row.0)
                    || row.3.level(WorkType::Haul) == 0
                    || tick % 60 != row.0 % 60
                {
                    continue;
                }
                let tile = *tile_for_hour.get_or_insert_with(|| {
                    crate::runtime::steward::food::idle_harvest_tile(world, resources)
                });
                let Some(tile) = tile else { break };
                resources
                    .colony
                    .designations
                    .insert(tile, sim_core::colony::Designation::Harvest);
                resources.colony.touch(false);
                tile_for_hour = None;
            }
        }
        for (entity, job, goal) in taken {
            if world.insert(entity, (job, SeekTarget::new(goal))).is_ok() {
                super::player_orders::assigned(world, resources, entity, job.kind);
                let agent = world.get::<&Agent>(entity).ok().map(|agent| agent.id);
                if let Some(agent) = agent {
                    super::order_reassign::assigned(world, resources, agent, job.kind);
                    crate::runtime::mind::job_origins::assigned(world, resources, agent, job);
                }
            }
            if let Ok(mut state) = world.get::<&mut AgentState>(entity) {
                *state = AgentState::Seeking {
                    target: TargetKind::Job,
                };
            }
        }
    }
}

/// SIMFIX1 (F4) and WORK1: a new job's duration estimate in ticks: the Chebyshev walk legs (to the
/// tool stop, the source and the destination) × the move interval plus `job_admission.work_estimate_ticks`;
/// a hunt's is `hunt.max_ticks` (its give-up bound). Pure: no draw and no path search. `None` without the
/// day-life data.
pub fn admission_estimate(
    res: &SimResources,
    pos: (u32, u32),
    fetch: Option<(u32, u32)>,
    target: (u32, u32),
    kind: JobKind,
) -> Option<u64> {
    let rule = sim_core::rules::DaylifeRule::get()?;
    if matches!(kind, JobKind::Hunt { .. }) {
        return Some(rule.hunt.max_ticks);
    }
    let stop = fetch.unwrap_or(pos);
    let tiles = chebyshev(pos, stop)
        + chebyshev(stop, target)
        + kind.dest().map_or(0, |dest| chebyshev(target, dest));
    Some(
        res.day_scaled_ticks(u64::from(tiles) * res.rules.agent.move_interval_ticks.max(1))
            + u64::from(rule.job_admission.work_estimate_ticks),
    )
}

/// SIMFIX1 (F4): the minute of day by which a job taken now must end — the person's bedtime (the
/// night-rest start shifted by temperament) − `bedtime_slack_minutes` — and the minute night rest ends.
/// `None` without night rest or the day-life data.
pub fn admission_horizon(world: &World, res: &SimResources, entity: Entity) -> Option<(u64, u64)> {
    let temperament = world.get::<&sim_core::components::Temperament>(entity).ok();
    horizon_for(res, temperament.as_deref())
}

/// [`admission_horizon`] for a person of `temperament` (`None`: the night-rest start itself).
pub fn horizon_for(
    res: &SimResources,
    temperament: Option<&sim_core::components::Temperament>,
) -> Option<(u64, u64)> {
    let slack = sim_core::rules::DaylifeRule::get()?
        .job_admission
        .bedtime_slack_minutes;
    let rest = res.rules.agent.night_rest?;
    let bedtime = match (res.rules.agent.temperament, temperament) {
        (Some(lean), Some(t)) => lean.bedtime(rest.start_minute, t),
        _ => rest.start_minute,
    };
    Some((
        u64::from(bedtime.saturating_sub(slack)),
        u64::from(rest.end_minute),
    ))
}

/// SIMFIX1 (F4): whether a job of `estimate` ticks started now ends, in daytime, after the person's
/// [`admission_horizon`] (only when there is somewhere to sleep).
fn ends_past_bedtime(world: &World, res: &SimResources, entity: Entity, estimate: u64) -> bool {
    // Like `sleep_due`: with nowhere to sleep, bedtime withholds no work.
    let can_sleep = res.sleep_tiles.values().any(|amount| *amount > 0);
    let (Some((horizon, night_end)), true) = (
        admission_horizon(world, res, entity),
        res.ticks_per_day != 0 && can_sleep,
    ) else {
        return false;
    };
    let minute = res.minute_of_day(res.current_tick);
    // Daytime only; at night the sleep need already withholds work.
    let estimate_minutes = estimate.saturating_mul(sim_engine::MINUTES_PER_DAY) / res.ticks_per_day;
    minute >= night_end && minute.saturating_add(estimate_minutes) > horizon
}

/// SIMFIX1 (F4) and WORK1 (provisioning): whether a new job fits the person's day. Its
/// [`admission_estimate`] must end, in daytime, by the [`admission_horizon`] (when there is somewhere to
/// sleep); a job longer than `provision_over_ticks` must also
/// keep hunger (when food is available to the person) and thirst (when there is water) below their seek
/// thresholds to its end (the `prepare_*` mind nodes top them up).
fn admits(
    world: &World,
    res: &SimResources,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
    (entity, id, pos): (Entity, AgentId, (u32, u32)),
    fetch: Option<(u32, u32)>,
    target: (u32, u32),
    kind: JobKind,
) -> bool {
    use crate::runtime::agent_actions::needs as n;
    let (Some(rule), Some(estimate)) = (
        sim_core::rules::DaylifeRule::get(),
        admission_estimate(res, pos, fetch, target, kind),
    ) else {
        return true;
    };
    let a = rule.job_admission;
    if ends_past_bedtime(world, res, entity, estimate) {
        return false;
    }
    // Need values in tenths at the estimate's end (the components' growth is per tick). Fatigue keeps
    // MUX2's rule: work is withheld exactly when the sleep decision is due (`needy`), not earlier.
    let minutes = res.minutes_per_tick();
    let tenths_at_end =
        |value: f64, growth: f64| (value + growth * minutes * estimate as f64) * 10.0;
    // Only a need the person can meet first holds a long job back (else it would wait for ever).
    if estimate > u64::from(a.provision_over_ticks) {
        let carry = world
            .get::<&sim_core::colony::Carry>(entity)
            .ok()
            .map(|carry| *carry);
        let can_eat = food.available_to(res, pos, id, carry);
        let can_drink = res.water_tiles.values().any(|amount| *amount > 0);
        let hungry = can_eat
            && world
                .get::<&sim_core::components::Hunger>(entity)
                .is_ok_and(|h| {
                    tenths_at_end(f64::from(h.value), f64::from(h.growth_rate))
                        >= f64::from(n::HUNGER_THRESHOLD) * 10.0
                });
        let thirsty = can_drink
            && world
                .get::<&sim_core::components::Thirst>(entity)
                .is_ok_and(|t| tenths_at_end(t.value, t.growth_rate) >= n::THIRST_THRESHOLD * 10.0);
        if hungry || thirsty {
            return false;
        }
    }
    true
}

/// Whether `id` is in a fight (`SimResources.combat_pairs`): no new job then.
pub(super) fn in_combat(res: &SimResources, id: AgentId) -> bool {
    res.combat_pairs.iter().any(|&(a, b)| a == id || b == id)
}

/// M3: needs already due to interrupt work must not claim a new reservation.
/// Sleep uses the decision's personal night window and requires a real bed.
pub(super) fn needy(
    world: &World,
    res: &SimResources,
    e: Entity,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) -> bool {
    need_hold(world, res, e, food).is_some()
}

/// Current need that excludes new work, using the same admission availability guards.
/// This does not assign a need target or mutate the person's historical will decision.
pub fn need_hold(
    world: &World,
    res: &SimResources,
    e: Entity,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) -> Option<TargetKind> {
    use crate::runtime::agent_actions::needs as n;
    if res.rules.colony.is_none_or(|c| c.space.is_none()) {
        return None;
    }
    if world
        .get::<&sim_core::components::Hunger>(e)
        .is_ok_and(|h| {
            h.value >= n::HUNGER_THRESHOLD
                && world
                    .get::<&Agent>(e)
                    .ok()
                    .zip(world.get::<&Position>(e).ok())
                    .is_some_and(|(agent, pos)| {
                        food.available_to(
                            res,
                            (pos.x, pos.y),
                            agent.id,
                            world
                                .get::<&sim_core::colony::Carry>(e)
                                .ok()
                                .map(|carry| *carry),
                        )
                    })
        })
    {
        return Some(TargetKind::Food);
    }
    if world
        .get::<&sim_core::components::Thirst>(e)
        .is_ok_and(|t| t.value >= n::THIRST_THRESHOLD)
    {
        return Some(TargetKind::Water);
    }
    sleep_due(world, res, e).then_some(TargetKind::Sleep)
}

/// Match the sleep decision before reserving work, without withholding jobs
/// when there is nowhere to sleep.
fn sleep_due(world: &World, res: &SimResources, entity: Entity) -> bool {
    use crate::runtime::agent_actions::needs as n;
    if !res.sleep_tiles.values().any(|amount| *amount > 0) {
        return false;
    }
    let day_tick = (res.ticks_per_day != 0).then(|| res.minute_of_day(res.current_tick));
    let temperament = world.get::<&sim_core::components::Temperament>(entity).ok();
    let rest = n::person_night_rest(
        res.rules.agent.night_rest,
        res.rules.agent.temperament,
        temperament.as_deref(),
        day_tick,
    );
    let threshold = rest.map_or(n::FATIGUE_THRESHOLD, |rule| rule.fatigue_threshold);
    let sleep = world.get::<&sim_core::components::Sleep>(entity).ok();
    n::actionable_need_with_fatigue_threshold(
        None,
        None,
        sleep.as_deref(),
        n::NeedAvailability {
            food: false,
            water: false,
            sleep: true,
        },
        threshold,
    )
    .is_some()
}

#[cfg(test)]
mod item_memo_tests {
    use super::*;

    #[test]
    fn item_search_memos_are_sparse_and_independent() {
        let mut memo = Exhausted::default();
        assert!(memo.stocked.is_empty() && memo.any_stack.is_empty());
        memo.memo(Search::Stocked(ItemKind::Log)).empty = true;
        assert!(!memo.memo(Search::Stocked(ItemKind::Spear)).empty);
        assert!(!memo.memo(Search::AnyStack(ItemKind::Log)).empty);
        assert!(memo.memo(Search::Stocked(ItemKind::Log)).empty);
        assert_eq!(memo.stocked.len(), 2);
        assert_eq!(memo.any_stack.len(), 1);
        let grain = ItemKind::from_name("wild_grain").expect("grain");
        memo.memo(Search::SupplyStocked(grain)).empty = true;
        memo.memo(Search::SupplyStack(grain)).empty = true;
        assert!(!memo.memo(Search::Stocked(grain)).empty);
        assert!(!memo.memo(Search::AnyStack(grain)).empty);
    }
}

#[cfg(test)]
#[path = "loose_haul_tests.rs"]
mod loose_haul_tests;

#[cfg(test)]
#[path = "age_haul_tests.rs"]
mod age_haul_tests;

#[cfg(test)]
#[path = "age_arrival_tests.rs"]
mod age_arrival_tests;

#[cfg(test)]
mod play0_domain_tests {
    use super::{domain_order, Admission, WorkType};
    use sim_core::colony::policy::{Domain, PlayerPolicy};

    fn rounds() -> Vec<(u8, Option<WorkType>, Admission)> {
        let mut out = Vec::new();
        for pass in 1..=2 {
            out.push((pass, Some(WorkType::Haul), Admission::LooseFuel));
            for work in WorkType::ALL {
                if work == WorkType::Craft {
                    out.push((pass, Some(WorkType::Haul), Admission::Edible));
                }
                out.push((pass, Some(work), Admission::Normal));
                if work == WorkType::Craft {
                    out.push((pass, Some(WorkType::Split), Admission::UrgentFuel));
                }
            }
        }
        out
    }

    fn key(r: &(u8, Option<WorkType>, Admission)) -> (u8, Option<WorkType>, u8) {
        let a = match r.2 {
            Admission::Normal => 0,
            Admission::LooseFuel => 1,
            Admission::UrgentFuel => 2,
            Admission::Edible => 3,
            Admission::OpenHarvest => 4,
            Admission::FoodMinimum => 5,
            Admission::Reassign => 6,
        };
        (r.0, r.1, a)
    }

    #[test]
    fn default_levels_keep_the_authored_round_order() {
        let mut r = rounds();
        domain_order(&mut r, &PlayerPolicy::default());
        assert_eq!(
            r.iter().map(key).collect::<Vec<_>>(),
            rounds().iter().map(key).collect::<Vec<_>>()
        );
    }

    #[test]
    fn food_first_and_craft_last_reorder_inside_each_pass_only() {
        let mut policy = PlayerPolicy::default();
        policy.domains[usize::from(Domain::Food.code())] = 1;
        policy.domains[usize::from(Domain::Craft.code())] = 5;
        let mut r = rounds();
        domain_order(&mut r, &policy);
        for pass in 1..=2u8 {
            let in_pass: Vec<_> = r.iter().filter(|x| x.0 == pass).map(key).collect();
            // Food (edible haul, hunt) leads the pass; the craft domain (craft, both split rounds) closes it.
            assert_eq!(in_pass[0], (pass, Some(WorkType::Haul), 3));
            assert_eq!(in_pass[1], (pass, Some(WorkType::Hunt), 0));
            let craft = |k: &(u8, Option<WorkType>, u8)| {
                matches!(k.1, Some(WorkType::Craft | WorkType::Split))
            };
            let first = in_pass.iter().position(craft).expect("craft rounds");
            assert!(in_pass[first..].iter().all(craft), "{in_pass:?}");
            assert_eq!(in_pass[first], (pass, Some(WorkType::Craft), 0));
        }
        // Passes never mix: every pass-1 round precedes every pass-2 round.
        assert!(r.windows(2).all(|w| w[0].0 <= w[1].0));
    }
}
