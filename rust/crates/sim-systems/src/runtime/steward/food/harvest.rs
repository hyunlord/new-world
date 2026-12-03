//! Select bounded harvest orders for immediate meals and durable winter reserves.
use super::FoodSummary;
use sim_core::colony::content::{installed_or_bundled, FoodStorageClass};
use sim_core::colony::steward::{FoodPlan, Target};
use sim_core::colony::{Command, Designation};
use sim_engine::SimResources;
use std::cmp::Reverse;

type Tile = (u32, u32);

pub(super) fn plan(
    world: &hecs::World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
) -> Vec<Command> {
    let Some(hearth) = crate::runtime::jobs::hearth::hearth_tiles(res)
        .first()
        .copied()
    else {
        return Vec::new();
    };
    // Optional call-local telemetry (WORLDSIM_MUX2_PROFILE=1); never read by decisions.
    let profile = std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1");
    let mut marks: Vec<(&'static str, std::time::Instant)> =
        vec![("start", std::time::Instant::now())];
    let mut mark = |name: &'static str| {
        if profile {
            marks.push((name, std::time::Instant::now()));
        }
    };
    let (immediate, reserve) = targets(policy, facts);
    let (pending_immediate, pending_winter) = pending_output(world, res, policy, facts);
    mark("pending_output");
    let convertible = super::cooking::convertible_immediate(world, res, policy, facts);
    mark("convertible");
    let mut capacity = super::harvest_capacity(world, res, policy, facts, convertible);
    mark("capacity");
    let mut immediate_gap = immediate
        .saturating_sub(facts.usable_units)
        .saturating_sub(pending_immediate)
        .saturating_sub(convertible);
    let mut winter_gap = reserve
        .saturating_sub(facts.winter_units)
        .saturating_sub(pending_winter);
    // CONTENT1 lean: unmet need per day from today; each harvest fills only the days it lasts to.
    let mut unmet = facts.lean_unmet.clone();
    if policy.lean.is_some() {
        winter_gap = facts.lean_missing;
        lean_fill(
            policy,
            &mut unmet,
            &mut winter_gap,
            u32::MAX,
            pending_winter,
        );
    }
    let catalog = installed_or_bundled();
    let mut ingredients = super::dependencies::ingredient_deficits(world, res, policy, facts);
    mark("ingredients");
    let mut seed_need = super::dependencies::seed_inputs(world, res, policy, facts);
    let mut seed_available = super::cooking::free_inputs(world, res);
    mark("seeds_inputs");
    let seed_recipe = super::dependencies::seed_recipe(policy).and_then(|kind| kind.recipe());
    for (kind, missing) in &mut seed_need {
        let physical = if kind.definition().food.is_some() {
            if let Some(recipe) = seed_recipe {
                super::cooking::take_recipe_input(
                    world,
                    res,
                    &mut seed_available,
                    recipe,
                    *kind,
                    *missing,
                )
            } else {
                seed_available.get(&(None, *kind)).copied().unwrap_or(0)
            }
        } else {
            super::dependencies::physical_pieces(world, res, *kind)
        };
        *missing = missing.saturating_sub(physical);
    }
    let mut accepted: std::collections::BTreeSet<_> = res
        .colony
        .designations
        .iter()
        .filter_map(|(&tile, mark)| (*mark == Designation::Harvest).then_some(tile))
        .collect();
    for (_, job) in world.query::<&sim_core::colony::Job>().iter() {
        if let sim_core::colony::JobKind::Harvest { plant } = job.kind {
            accepted.insert(plant);
        }
    }
    mark("seeds_accepted");
    let mut candidates = Vec::new();
    for (&tile, plant) in &res.food.plants {
        if plant.units_left == 0 || !crate::runtime::food::plants::harvestable(res, tile) {
            continue;
        }
        let Some(def) = catalog.plant(plant.species) else {
            continue;
        };
        let food = def.yield_item.definition().food.as_ref();
        if !crate::commands::camp_reaches(res, tile) {
            continue;
        }
        let units = u64::from(plant.units_left) * food.map_or(0, |food| u64::from(food.units));
        let edible = food.is_some_and(|food| food.raw_edible);
        let durable = food.is_some_and(|food| {
            food.raw_edible
                && super::summary::covers_winter(
                    food.lifetime_days(FoodStorageClass::Stockpile),
                    facts.winter_in,
                    policy.winter_keep_days,
                )
        });
        // CONTENT1 lean reserve: any edible yield may feed lean days; `lean_fill` credits only the
        // days it still exists on (stockpile keep-days from now).
        let keep = food
            .filter(|food| food.raw_edible)
            .map_or(0, |food| food.lifetime_days(FoodStorageClass::Stockpile));
        let durable = if policy.lean.is_some() {
            keep > 0
        } else {
            durable
        };
        if accepted.contains(&tile) {
            if let Some(missing) = seed_need.get_mut(&def.yield_item) {
                *missing = missing.saturating_sub(u64::from(plant.units_left));
            }
            if let Some(missing) = ingredients.get_mut(&def.yield_item) {
                *missing = missing.saturating_sub(u64::from(plant.units_left));
            }
            if edible {
                capacity = capacity.saturating_sub(units);
                immediate_gap = immediate_gap.saturating_sub(units);
            }
            if durable {
                lean_fill(policy, &mut unmet, &mut winter_gap, keep, units);
            }
            continue;
        }
        if distance(tile, hearth) > policy.harvest_radius(facts.lean_missing)
            || res.colony.designations.contains_key(&tile)
            || res
                .steward
                .vetoed(&Target::Tile(tile.0, tile.1), res.current_tick)
        {
            continue;
        }
        let missing_group = food.is_some_and(|food| {
            food.groups
                .iter()
                .any(|group| !facts.groups.contains(group))
        });
        candidates.push((tile, units, edible, durable, missing_group, keep));
    }
    mark("candidates");
    let candidate_count = candidates.len();
    let urgent = facts.usable_units.saturating_mul(1000) < facts.daily_milli;
    // CONTENT1 (D-CONTENT1-6): while the lean season is short, foods that keep longest come first
    // (nuts, pulses before roots); labour per unit is the walk, so nearer plants break ties.
    let lean_short = policy.lean.is_some() && winter_gap > 0;
    let batch = policy
        .harvest_batch
        .saturating_add(policy.lean.as_ref().map_or(0, |lean| {
            let extra = winter_gap.div_ceil(u64::from(lean.units_per_mark.max(1)));
            u32::try_from(extra)
                .unwrap_or(u32::MAX)
                .min(lean.max_extra_marks)
        }));
    candidates.sort_by_key(|(tile, _, edible, durable, missing, keep)| {
        (
            urgent && !edible,
            Reverse(if lean_short { *keep } else { 0 }),
            Reverse(*missing),
            Reverse(facts.preparing && *durable),
            distance(*tile, hearth),
            tile.1,
            tile.0,
        )
    });
    let mut out = Vec::new();
    let mut chosen_groups = facts.groups.clone();
    for (tile, units, edible, durable, _, keep) in candidates {
        if u32::try_from(out.len()).unwrap_or(u32::MAX) >= batch {
            break;
        }
        let Some(plant) = res.food.plants.get(&tile) else {
            continue;
        };
        let Some(def) = catalog.plant(plant.species) else {
            continue;
        };
        let food = def.yield_item.definition().food.as_ref();
        let seed_needed = seed_need.get(&def.yield_item).copied().unwrap_or(0) > 0;
        if immediate_gap == 0 && winter_gap == 0 && !seed_needed {
            continue;
        }
        if edible && immediate_gap == 0 && capacity == 0 && !seed_needed {
            continue;
        }
        let diversity = immediate_gap > 0
            && !urgent
            && food.is_some_and(|food| {
                food.groups
                    .iter()
                    .any(|group| !chosen_groups.contains(group))
            });
        let ingredient_needed = ingredients.get(&def.yield_item).copied().unwrap_or(0) > 0;
        if (immediate_gap == 0 || !edible)
            && (winter_gap == 0 || !durable || !lean_helps(policy, &unmet, keep))
            && !diversity
            && !ingredient_needed
            && !seed_needed
        {
            continue;
        }
        if urgent && !edible {
            continue;
        }
        out.push(Command::DesignateHarvest {
            x0: tile.0,
            y0: tile.1,
            x1: tile.0,
            y1: tile.1,
        });
        if let Some(missing) = seed_need.get_mut(&def.yield_item) {
            *missing = missing.saturating_sub(u64::from(plant.units_left));
        }
        if edible {
            capacity = capacity.saturating_sub(units);
            immediate_gap = immediate_gap.saturating_sub(units);
        }
        if durable {
            lean_fill(policy, &mut unmet, &mut winter_gap, keep, units);
        }
        if let Some(missing) = ingredients.get_mut(&def.yield_item) {
            *missing = missing.saturating_sub(u64::from(plant.units_left));
        }
        if let Some(food) = food {
            chosen_groups.extend(food.groups.iter().cloned());
        }
    }
    mark("choose");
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
            "MUX2_HARVEST_SPANS {{\"tick\":{},\"plants\":{},\"candidates\":{},\"orders\":{},{}}}",
            res.current_tick,
            res.food.plants.len(),
            candidate_count,
            out.len(),
            spans.join(",")
        );
    }
    out
}
/// PLAY0d (D-PLAY0-39 3): food-deficit fallback. While stored food lasts under 3 days, every idle
/// adult (Idle, no job) beyond the open unclaimed harvest orders gets one order on the nearest
/// executable edible plant (ripe, camp-reachable, inside the harvest radius, not ordered or vetoed);
/// at most one per idle worker per steward pass, ordered by (hearth distance, y, x).
pub(super) fn idle_fallback(
    world: &hecs::World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
    planned: &[Command],
) -> Vec<Command> {
    const SHORT_DAYS: u64 = 3;
    if facts.daily_milli == 0
        || facts.stored_units.saturating_mul(1000) >= facts.daily_milli * SHORT_DAYS
    {
        return Vec::new();
    }
    let Some(hearth) = crate::runtime::jobs::hearth::hearth_tiles(res)
        .first()
        .copied()
    else {
        return Vec::new();
    };
    let idle = world
        .query::<(
            &sim_core::components::Agent,
            &sim_core::components::AgentState,
        )>()
        .with::<&sim_core::components::Position>()
        .without::<&sim_core::components::Child>()
        .without::<&sim_core::colony::Job>()
        .iter()
        .filter(|(_, (_, state))| matches!(state, sim_core::components::AgentState::Idle))
        .count();
    let mut taken: std::collections::BTreeSet<Tile> = std::collections::BTreeSet::new();
    for (_, job) in world.query::<&sim_core::colony::Job>().iter() {
        if let sim_core::colony::JobKind::Harvest { plant } = job.kind {
            taken.insert(plant);
        }
    }
    let open = res
        .colony
        .designations
        .iter()
        .filter(|(tile, mark)| {
            // only an order someone can take now (ripe) counts as open
            **mark == Designation::Harvest
                && !taken.contains(*tile)
                && crate::runtime::food::plants::harvestable(res, **tile)
        })
        .count();
    let mut planned_tiles: std::collections::BTreeSet<Tile> = std::collections::BTreeSet::new();
    let mut new_orders = 0usize;
    for command in planned {
        if let Command::DesignateHarvest { x0, y0, .. } = command {
            planned_tiles.insert((*x0, *y0));
            new_orders += 1;
        }
    }
    let want = idle.saturating_sub(open + new_orders);
    if want == 0 {
        return Vec::new();
    }
    fallback_tiles(res, policy, facts, hearth, &planned_tiles)
        .into_iter()
        .take(want)
        .map(|(x, y)| Command::DesignateHarvest {
            x0: x,
            y0: y,
            x1: x,
            y1: y,
        })
        .collect()
}

/// PLAY0d: ripe raw-edible plants the camp reaches, inside the harvest radius, not ordered,
/// planned or vetoed, nearest the hearth first (ties y, x).
pub(super) fn fallback_tiles(
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
    hearth: Tile,
    planned_tiles: &std::collections::BTreeSet<Tile>,
) -> Vec<Tile> {
    let catalog = installed_or_bundled();
    let radius = policy.harvest_radius(facts.lean_missing);
    let mut candidates: Vec<(u32, u32, u32)> = res
        .food
        .plants
        .iter()
        .filter(|(&tile, plant)| {
            plant.units_left > 0
                && crate::runtime::food::plants::harvestable(res, tile)
                && catalog.plant(plant.species).is_some_and(|def| {
                    def.yield_item
                        .definition()
                        .food
                        .as_ref()
                        .is_some_and(|food| food.raw_edible)
                })
                && distance(tile, hearth) <= radius
                && !res.colony.designations.contains_key(&tile)
                && !planned_tiles.contains(&tile)
                && !res
                    .steward
                    .vetoed(&Target::Tile(tile.0, tile.1), res.current_tick)
                && crate::commands::camp_reaches(res, tile)
        })
        .map(|(&tile, _)| (distance(tile, hearth), tile.1, tile.0))
        .collect();
    candidates.sort_unstable();
    candidates.into_iter().map(|(_, y, x)| (x, y)).collect()
}

pub(super) fn pending_output(
    world: &hecs::World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &FoodSummary,
) -> (u64, u64) {
    use sim_core::colony::{Job, JobKind, JobStage};
    let day = crate::runtime::food::day(res);
    let winter_start = day.saturating_add(facts.winter_in);
    let mut immediate = 0u64;
    let mut winter = 0u64;
    let mut count = |kind: sim_core::colony::ItemKind, pieces: u16, due: u64, tile: Tile| {
        if !crate::commands::camp_reaches(res, tile) {
            return;
        }
        let Some(food) = &kind.definition().food else {
            return;
        };
        if !food.raw_edible {
            return;
        }
        let Ok(born) = u32::try_from(crate::runtime::resource_regen::day_index_at(res, due)) else {
            return;
        };
        let lifetime = food.lifetime_days(crate::runtime::food::storage::class(
            res,
            sim_core::colony::food::FoodOwner::Ground(tile),
        ));
        if born.saturating_add(lifetime) <= day {
            return;
        }
        let units = u64::from(pieces).saturating_mul(u64::from(food.units));
        if born <= day.saturating_add(policy.reserve_days) {
            immediate = immediate.saturating_add(units);
        }
        if facts.preparing
            && born <= winter_start
            && born.saturating_add(food.lifetime_days(FoodStorageClass::Stockpile))
                >= winter_start.saturating_add(policy.winter_keep_days)
        {
            winter = winter.saturating_add(units);
        }
    };
    for batch in &res.food.pending_drying {
        if res.colony.workshops.contains_key(&batch.workshop) {
            count(batch.output.kind, batch.count, batch.due_tick, batch.tile);
        }
    }
    for (_, job) in world.query::<&Job>().iter() {
        let (JobKind::Craft { workshop, bill, .. }, JobStage::Working { ticks_left }) =
            (job.kind, job.stage)
        else {
            continue;
        };
        let Some(shop) = res.colony.workshops.get(&workshop) else {
            continue;
        };
        let Some(recipe) = shop.bill(bill).and_then(|bill| bill.recipe.recipe()) else {
            continue;
        };
        let due = res
            .current_tick
            .saturating_add(u64::from(ticks_left))
            .saturating_add(
                u64::from(recipe.food_requirements.duration_days).saturating_mul(res.ticks_per_day),
            );
        count(recipe.output.0, recipe.output.1, due, shop.work_tile());
    }
    (immediate, winter)
}

fn distance(a: Tile, b: Tile) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

pub(super) fn targets(policy: &FoodPlan, facts: &FoodSummary) -> (u64, u64) {
    let immediate = facts
        .daily_milli
        .saturating_mul(u64::from(policy.reserve_days))
        .div_ceil(1000);
    let reserve = if policy.lean.is_some() {
        // CONTENT1: callers subtract `winter_units`, leaving the spoilage-aware lean shortfall.
        facts.lean_missing.saturating_add(facts.winter_units)
    } else if facts.preparing {
        super::summary::winter_target(policy, facts)
    } else {
        0
    };
    (immediate, reserve)
}

/// CONTENT1 lean: whether a lot lasting `keep` days from now still has an unmet day to feed.
fn lean_helps(policy: &FoodPlan, unmet: &[u64], keep: u32) -> bool {
    policy.lean.is_none()
        || unmet
            .iter()
            .take(usize::try_from(keep).unwrap_or(usize::MAX))
            .any(|need| *need > 0)
}

/// Credit `units` against the winter gap. CONTENT1 lean: they fill the unmet days they last to
/// (`keep` days from now), latest first, so long keepers cover late winter and short-lived food the
/// days before it; the gap is what stays unmet. Without the lean plan: plain subtraction.
pub(super) fn lean_fill(
    policy: &FoodPlan,
    unmet: &mut [u64],
    gap: &mut u64,
    keep: u32,
    units: u64,
) {
    if policy.lean.is_none() {
        *gap = gap.saturating_sub(units);
        return;
    }
    let mut left = units.saturating_mul(1000);
    let reach = usize::try_from(keep).unwrap_or(usize::MAX).min(unmet.len());
    for need in unmet[..reach].iter_mut().rev() {
        if left == 0 {
            break;
        }
        let take = (*need).min(left);
        *need -= take;
        left -= take;
    }
    *gap = unmet.iter().sum::<u64>().div_ceil(1000);
}
