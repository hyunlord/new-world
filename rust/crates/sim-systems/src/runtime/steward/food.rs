//! Demand-limited food orders and observable physical winter stores.
mod cooking;
mod dependencies;
pub mod forecast;
mod harvest;
mod observe;
mod preservation;
mod storage;
mod summary;
use hecs::World;
pub use observe::observe;
use sim_core::colony::steward::FoodPlan;
use sim_core::colony::Command;
use sim_engine::SimResources;
pub use summary::{horizon_short, horizon_short_with, summary, winter_need, FoodSummary, Joiners};
/// Missing cooking and vessel stations use the same targets as ordinary food planning.
pub(super) fn workshop_space_needed(world: &World, res: &SimResources, policy: &FoodPlan) -> bool {
    cooking::workshop_space_needed(world, res, policy)
}

/// CONTENT1 `Condition::WinterComing`: the food plan's winter preparation window or winter itself.
pub fn winter_near(res: &SimResources) -> bool {
    let Ok(data) = sim_core::colony::steward::rules() else {
        return false;
    };
    data.rules.iter().any(|rule| match &rule.action {
        sim_core::colony::steward::Action::FoodPlan(policy) => {
            summary::lean_needs(res, policy, crate::runtime::food::day(res), 0).is_some()
        }
        _ => false,
    })
}

/// PLAY0d option B: the nearest fallback harvest tile when stored food lasts under 3 days (the
/// food plan's facts; `None` without a food plan, a hearth or a candidate).
pub fn idle_harvest_tile(world: &World, res: &SimResources) -> Option<(u32, u32)> {
    let data = sim_core::colony::steward::rules().ok()?;
    let policy = data.rules.iter().find_map(|rule| match &rule.action {
        sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
        _ => None,
    })?;
    let facts = summary(world, res, policy);
    if facts.daily_milli == 0 || facts.stored_units.saturating_mul(1000) >= facts.daily_milli * 3 {
        return None;
    }
    let hearth = *crate::runtime::jobs::hearth::hearth_tiles(res).first()?;
    harvest::fallback_tiles(
        res,
        policy,
        &facts,
        hearth,
        &std::collections::BTreeSet::new(),
    )
    .into_iter()
    .next()
}

/// A continuous player stock target uses the existing expiry-aware physical lots,
/// independent of steward mode, winter policy and unbuilt storage capacity.
/// Candidate selection reuses the ordinary reachable edible fallback; callers bound
/// designations by free workers and retain all ordinary assignment admission gates.
pub(crate) fn stock_target_harvest(
    world: &World,
    res: &SimResources,
    days: u8,
    wanted: usize,
) -> Option<(bool, Vec<(u32, u32)>)> {
    let data = sim_core::colony::steward::rules().ok()?;
    let policy = data.rules.iter().find_map(|rule| match &rule.action {
        sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
        _ => None,
    })?;
    let facts = summary(world, res, policy);
    let needs = vec![facts.daily_milli; usize::from(days)];
    let short = summary::lean_unmet(&facts.lean_lots, crate::runtime::food::day(res), &needs)
        .iter()
        .any(|need| *need > 0);
    let candidates = if short && wanted > 0 {
        crate::runtime::jobs::hearth::hearth_tiles(res)
            .first()
            .map_or_else(Vec::new, |&hearth| {
                harvest::fallback_tiles(
                    res,
                    policy,
                    &facts,
                    hearth,
                    &std::collections::BTreeSet::new(),
                )
            })
    } else {
        Vec::new()
    };
    Some((short, candidates))
}

/// Plan normal replayable commands from one current food snapshot.
pub fn plan(world: &World, res: &SimResources, policy: &FoodPlan) -> Vec<Command> {
    // Optional call-local telemetry (WORLDSIM_MUX2_PROFILE=1): stage times, never read by decisions.
    let profile = std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1");
    let mut marks: Vec<(&str, std::time::Instant)> = vec![("start", std::time::Instant::now())];
    let mut mark = |name: &'static str| {
        if profile {
            marks.push((name, std::time::Instant::now()));
        }
    };
    let facts = summary(world, res, policy);
    mark("summary");
    let mut commands = field_orders(world, res, policy, &facts);
    mark("field_orders");
    commands.extend(storage::plan(world, res, policy, &facts));
    mark("storage");
    let roofed_store = res.colony.rooms.values().any(|room| {
        room.role == sim_core::rooms::RoomRole::Storehouse && super::housing::constructed(res, room)
    });
    // CONTENT1 (D-CONTENT1-5): stores short of the next reliable food make the village lay in the
    // lean-season reserve even before a roofed store stands (keeping is judged at stockpile lifetime).
    if roofed_store || horizon_short(world, res, policy, 0) {
        commands.extend(harvest::plan(world, res, policy, &facts));
    } else {
        // Keep immediate meals available while the real storage enclosure is built.
        let mut immediate = policy.clone();
        immediate.reserve_days = 1;
        let mut immediate_facts = summary(world, res, &immediate);
        immediate_facts.preparing = false;
        commands.extend(harvest::plan(world, res, &immediate, &immediate_facts));
    }
    let fallback = harvest::idle_fallback(world, res, policy, &facts, &commands);
    commands.extend(fallback);
    mark("harvest");
    commands.extend(cooking::plan(world, res, policy, &facts));
    mark("cooking");
    let reserved_pots = dependencies::reserved_cooking_pots(res, policy);
    if let Some((&tile, _)) = res.colony.ground_items.iter().find(|(tile, stack)| {
        stack.kind.definition().pot_capacity > 0
            && res.colony.zone_of_tile.contains_key(tile)
            && !reserved_pots.contains(*tile)
            && !res.food.pots.values().any(|pot| pot.tile == **tile)
            && !res.steward.vetoed(
                &sim_core::colony::steward::Target::Tile(tile.0, tile.1),
                res.current_tick,
            )
    }) {
        commands.push(Command::DeployFoodPot { tile });
    }
    mark("pots");
    if profile {
        let spans: Vec<String> = marks
            .windows(2)
            .map(|w| {
                format!(
                    "\"{}\":{}",
                    w[1].0,
                    w[1].1.duration_since(w[0].1).as_nanos()
                )
            })
            .collect();
        eprintln!(
            "MUX2_STEWARD_FOOD_SPANS {{\"tick\":{},{}}}",
            res.current_tick,
            spans.join(",")
        );
    }
    commands
}

/// Effective harvest snapshot and (immediate, durable, credited immediate, pending durable) units.
/// Immediate credit includes pending output and executable net cooking conversion.
pub fn budget_observation(
    world: &World,
    res: &SimResources,
) -> Option<(FoodSummary, (u64, u64, u64, u64))> {
    harvest_budget_observation(world, res).map(|(facts, targets, _)| (facts, targets))
}

type FoodBudgetTargets = (u64, u64, u64, u64);

pub(crate) fn harvest_budget_observation(
    world: &World,
    res: &SimResources,
) -> Option<(FoodSummary, FoodBudgetTargets, u64)> {
    let data = sim_core::colony::steward::rules().ok()?;
    let mut policy = data.rules.iter().find_map(|rule| match &rule.action {
        sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy.clone()),
        _ => None,
    })?;
    let roofed = res.colony.rooms.values().any(|room| {
        room.role == sim_core::rooms::RoomRole::Storehouse && super::housing::constructed(res, room)
    });
    // One snapshot: `summary` does not read `reserve_days` (perf: the mind captures this every pass).
    #[cfg(feature = "subprofile")]
    let timer = crate::subprofile::Timer::start();
    let mut facts = summary(world, res, &policy);
    #[cfg(feature = "subprofile")]
    timer.stop("c1_budget_summary");
    #[cfg(feature = "subprofile")]
    let timer = crate::subprofile::Timer::start();
    // CONTENT1: a short lean season (D-CONTENT1-6) lifts the pre-storehouse 1-day cap for self-harvest.
    let lean_short = policy.lean.is_some() && facts.lean_missing > 0;
    let immediate_only = !roofed && !lean_short;
    if immediate_only {
        policy.reserve_days = 1;
        facts.preparing = false;
    }
    let (immediate, durable) = harvest::targets(&policy, &facts);
    let (pending_immediate, pending_durable) = harvest::pending_output(world, res, &policy, &facts);
    #[cfg(feature = "subprofile")]
    let split = crate::subprofile::Timer::start();
    let convertible = cooking::convertible_immediate(world, res, &policy, &facts);
    #[cfg(feature = "subprofile")]
    split.stop("c1_bt_convertible");
    #[cfg(feature = "subprofile")]
    let split = crate::subprofile::Timer::start();
    let capacity = harvest_capacity(world, res, &policy, &facts, convertible);
    #[cfg(feature = "subprofile")]
    split.stop("c1_bt_capacity");
    let pending_immediate = pending_immediate.saturating_add(convertible);
    #[cfg(feature = "subprofile")]
    timer.stop("c1_budget_targets");
    Some((
        facts,
        (immediate, durable, pending_immediate, pending_durable),
        capacity,
    ))
}

/// Space for new edible harvest after accepted output and executable physical cooking.
fn harvest_capacity(
    world: &World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
    convertible: u64,
) -> u64 {
    let headroom = cooking::food_headroom(world, res, policy, facts).saturating_sub(convertible);
    // CONTENT1 (D-CONTENT1-6): while the lean season is short, headroom scales with the missing
    // units, bounded by `max_headroom_days` of cold-rate need so a full village stops.
    let Some(lean) = policy.lean.as_ref().filter(|_| facts.lean_missing > 0) else {
        return headroom;
    };
    let ceiling = facts
        .warm_daily_milli
        .saturating_mul(u64::from(policy.cold_multiplier))
        .saturating_mul(u64::from(lean.max_headroom_days))
        / 1_000_000;
    headroom.max(
        facts
            .lean_missing
            .saturating_mul(u64::from(lean.headroom_permille))
            .div_ceil(1000)
            .min(ceiling),
    )
}

fn seed_reserve(
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
) -> Option<(sim_core::colony::ItemKind, u64)> {
    let plan = policy.cultivation.as_ref()?;
    let crop = sim_core::colony::content::installed_or_bundled().crop(plan.crop)?;
    let year_days = res
        .rules
        .calendar
        .days_per_season
        .saturating_mul(res.rules.calendar.seasons_per_year);
    let (target, _) = cultivation_area(plan, annual_food_milli(res, policy, facts, year_days));
    let accepted = res
        .cultivation
        .fields
        .values()
        .filter(|field| field.crop == plan.crop && field.active)
        .count() as u64;
    Some((
        crop.seed_item,
        target
            .max(accepted)
            .saturating_mul(u64::from(crop.seeds_per_tile)),
    ))
}

/// Unmet physical field area under the current steward's authored cultivation plan.
pub(crate) fn field_space_needed(world: &World, res: &SimResources) -> u64 {
    let Ok(data) = sim_core::colony::steward::rules() else {
        return 0;
    };
    data.rules
        .iter()
        .filter(|rule| res.steward.scope.permits(rule.scope))
        .filter_map(|rule| {
            let sim_core::colony::steward::Action::FoodPlan(policy) = &rule.action else {
                return None;
            };
            let plan = policy.cultivation.as_ref()?;
            let facts = summary(world, res, policy);
            let days = res
                .rules
                .calendar
                .days_per_season
                .saturating_mul(res.rules.calendar.seasons_per_year);
            let (target, cap) =
                cultivation_area(plan, annual_food_milli(res, policy, &facts, days));
            let accepted = res
                .cultivation
                .fields
                .values()
                .filter(|field| field.crop == plan.crop && field.active)
                .count() as u64;
            Some(target.min(cap).saturating_sub(accepted))
        })
        .max()
        .unwrap_or(0)
}

fn field_orders(
    world: &World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
) -> Vec<Command> {
    // Pending wall/bed pieces do not describe their eventual roof interior.
    if !res.colony.space_sites.is_empty() {
        return Vec::new();
    }
    let Some(plan) = &policy.cultivation else {
        return Vec::new();
    };
    let Some(hearth) = crate::runtime::jobs::hearth::hearth_tiles(res)
        .first()
        .copied()
    else {
        return Vec::new();
    };
    let year_days = res
        .rules
        .calendar
        .days_per_season
        .saturating_mul(res.rules.calendar.seasons_per_year);
    let (target, cap) = cultivation_area(plan, annual_food_milli(res, policy, facts, year_days));
    let accepted = res
        .cultivation
        .fields
        .values()
        .filter(|field| {
            field.crop == plan.crop
                && (field.active
                    || matches!(
                        field.phase,
                        sim_core::colony::cultivation::FieldPhase::Sown { .. }
                            | sim_core::colony::cultivation::FieldPhase::Growing { .. }
                            | sim_core::colony::cultivation::FieldPhase::Ripe { .. }
                    ))
        })
        .count() as u64;
    let needed = target
        .saturating_sub(accepted)
        .min(cap.saturating_sub(accepted))
        .min(u64::from(plan.batch));
    if needed == 0 {
        return Vec::new();
    }
    // The candidate scan's other tests are cheap and pure; the reserved set (a full house plan,
    // ~4.5 ms at N=1000) is built only when some tile passes them. Same tiles, same order.
    let t_scan = std::time::Instant::now();
    let mut tiles = Vec::new();
    for y in 0..res.tile_grid.height {
        for x in 0..res.tile_grid.width {
            if x.abs_diff(hearth.0).max(y.abs_diff(hearth.1)) <= policy.forage_radius
                && !res.steward.vetoed(
                    &sim_core::colony::steward::Target::Tile(x, y),
                    res.current_tick,
                )
                && super::zone_growth::allows(
                    res,
                    sim_core::colony::zones::ZoneUse::Field,
                    (x, y),
                    (1, 1),
                )
                && crate::runtime::cultivation::commands::zoneable(res, (x, y))
            {
                tiles.push((x, y));
            }
        }
    }
    let scan_ns = t_scan.elapsed().as_nanos();
    let t_reserved = std::time::Instant::now();
    if !tiles.is_empty() {
        let mut reserved = super::planning::reserved_field_house_tiles(world, res, hearth);
        for (_, site) in world.query::<&sim_core::colony::ColonySite>().iter() {
            reserved.extend(site.tiles());
        }
        reserved.extend(res.colony.site_work_tiles.values().copied());
        reserved.extend(res.colony.workshops.values().map(|shop| shop.work_tile()));
        tiles.retain(|tile| !reserved.contains(tile));
    }
    if std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1") {
        eprintln!(
            "MUX2_STEWARD_FIELD_SPANS {{\"tick\":{},\"scan_ns\":{},\"reserved_ns\":{},\"tiles\":{}}}",
            res.current_tick,
            scan_ns,
            t_reserved.elapsed().as_nanos(),
            tiles.len()
        );
    }
    tiles.sort_by_key(|&(x, y)| (x.abs_diff(hearth.0).max(y.abs_diff(hearth.1)), y, x));
    tiles
        .into_iter()
        .take(usize::try_from(needed).unwrap_or(usize::MAX))
        .map(|tile| Command::ZoneField {
            min: tile,
            max: tile,
            crop: plan.crop,
        })
        .collect()
}

/// Population demand across the authored warm and winter seasons, in thousandths.
fn annual_food_milli(
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
    year_days: u32,
) -> u64 {
    let winter = res.rules.calendar.days_per_season.min(year_days);
    let warm = facts
        .warm_daily_milli
        .saturating_mul(u64::from(year_days - winter));
    let cold = facts
        .warm_daily_milli
        .saturating_mul(u64::from(winter))
        .saturating_mul(u64::from(policy.cold_multiplier))
        .div_ceil(1000);
    warm.saturating_add(cold)
}

/// Target and hard area cap in tiles; physical seeds limit jobs, never this replacement goal.
pub fn cultivation_area(
    policy: &sim_core::colony::steward::CultivationPlan,
    annual_milli: u64,
) -> (u64, u64) {
    let target = annual_milli
        .saturating_mul(u64::from(policy.replacement_permille))
        .div_ceil(1_000_000u64.saturating_mul(u64::from(policy.net_units_per_tile).max(1)));
    (
        target,
        target.saturating_mul(u64::from(policy.area_cap_permille)) / 1000,
    )
}

#[cfg(test)]
mod storage_tests;

#[cfg(test)]
mod cooking_bill_tests;

#[cfg(test)]
mod horizon_tests;
#[cfg(test)]
mod lean_tests;
#[cfg(test)]
mod preservation_tests;
