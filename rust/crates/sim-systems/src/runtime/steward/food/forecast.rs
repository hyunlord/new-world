//! PLAY0a forecast (brief PLAY0 §2.4): what the player sees before a food shortfall happens.
//!
//! A pure read of the same physical food summary the steward plans with: no order, no state change.
//! The projection eats the reachable lots soonest-gone first at today's consumption (spoilage by
//! item lifetime and store, as `summary::lean_unmet`), with no future harvest counted. The warning
//! (`warn_in`, review fix Q2) counts the harvest the steward expects too, so it fires only on a gap
//! that the planned work does not close.
use super::summary::{lean_needs, lean_unmet, reserve_days, summary};
use hecs::World;
use sim_core::colony::steward::FoodPlan;
use sim_engine::SimResources;

/// Longest food-days projection.
pub const MAX_DAYS: u32 = 99;
/// Review fix Q1/Q2: the alert fires only for a gap at most this many days away.
pub const WARN_DAYS: u32 = 7;
/// Review fix Q1: inside the preparation window and winter the warning projection runs this many
/// days past the reserve horizon at today's rate (the first days after winter, before regrowth).
/// Outside that window there is no warning: daily foraging feeds people and stores alone say nothing.
pub const AFTER_DAYS: usize = 3;

/// One forecast snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Forecast {
    /// Whole days the reachable food lasts at today's consumption, spoilage included (≤ `MAX_DAYS`).
    pub food_days: u32,
    /// Units that spoil within `food_days` before anyone can eat them.
    pub spoil_units: u64,
    /// Days until winter begins (0 in winter).
    pub winter_in: u32,
    /// Winter reserve horizon past winter's start (player policy or one season).
    pub reserve_days: u32,
    /// Whether the player set the reserve.
    pub reserve_set: bool,
    /// Projected units needed from today to the end of the reserve horizon (0 outside the window).
    pub need_units: u64,
    /// Projected units missing by then.
    pub missing_units: u64,
    /// Days from today until the first projected day without enough food, inside the
    /// preparation window or winter; None when the stores cover the whole reserve horizon.
    pub short_in: Option<u32>,
    /// Sick people now.
    pub sick: u32,
    /// Units the steward expects to bring in: issued harvest orders, pending drying/craft output and
    /// ripe edible plants within the harvest radius, the last capped by the steward's harvest capacity.
    pub expected_units: u64,
    /// As `short_in` with the expected harvest counted, over at least `WARN_DAYS` days.
    pub warn_in: Option<u32>,
    /// The food_forecast alert: `warn_in` is at most `WARN_DAYS` away.
    pub warn: bool,
}

/// Forecast from the authored food plan; None without a colony food plan.
pub fn forecast(world: &World, res: &SimResources, policy: &FoodPlan) -> Forecast {
    let facts = summary(world, res, policy);
    let day = crate::runtime::food::day(res);
    let daily = facts.daily_milli.max(1);
    let flat = vec![daily; MAX_DAYS as usize];
    let unmet = lean_unmet(&facts.lean_lots, day, &flat);
    let food_days = unmet
        .iter()
        .position(|n| *n > 0)
        .map_or(MAX_DAYS, |i| u32::try_from(i).unwrap_or(MAX_DAYS));
    let total: u64 = facts
        .lean_lots
        .iter()
        .filter(|(gone, _)| *gone > day)
        .map(|(_, units)| *units)
        .sum();
    let eaten = u64::from(food_days).saturating_mul(daily) / 1000;
    let spoil_units = total
        .saturating_sub(eaten)
        .min(total)
        .saturating_sub(food_left_after(&facts.lean_lots, day, food_days));
    let needs = lean_needs(res, policy, day, facts.warm_daily_milli);
    let (extra, expected_units) = expected_lots(world, res, policy, &facts);
    let warn_in = needs.as_ref().filter(|n| !n.is_empty()).and_then(|needs| {
        let mut ahead = needs.clone();
        ahead.resize(needs.len() + AFTER_DAYS, daily);
        let mut lots = facts.lean_lots.clone();
        lots.extend(extra);
        first_short(&lean_unmet(&lots, day, &ahead))
    });
    let (need_units, missing_units, short_in) =
        match needs {
            Some(needs) if !needs.is_empty() => {
                let unmet = lean_unmet(&facts.lean_lots, day, &needs);
                (
                    needs.iter().sum::<u64>().div_ceil(1000),
                    unmet.iter().sum::<u64>().div_ceil(1000),
                    first_short(&unmet),
                )
            }
            _ => (0, 0, None),
        };
    let sick = world
        .query::<(
            &sim_core::components::Agent,
            &sim_core::colony::people::Sick,
        )>()
        .iter()
        .count();
    Forecast {
        food_days,
        spoil_units,
        winter_in: facts.winter_in,
        reserve_days: reserve_days(res),
        reserve_set: res.policy.reserve_days.is_some(),
        need_units,
        missing_units,
        short_in,
        sick: u32::try_from(sick).unwrap_or(u32::MAX),
        expected_units,
        warn_in,
        warn: warn_in.is_some_and(|d| d <= WARN_DAYS),
    }
}

fn first_short(unmet: &[u64]) -> Option<u32> {
    unmet
        .iter()
        .position(|n| *n > 0)
        .map(|i| u32::try_from(i).unwrap_or(u32::MAX))
}

/// Expected harvest as (gone day, units) lots, from the same facts the steward's harvest plan uses
/// (`harvest::plan`): issued orders count fully, unordered ripe plants within the harvest radius
/// longest keepers first up to the harvest capacity, pending drying/craft output by its window.
fn expected_lots(
    world: &World,
    res: &SimResources,
    policy: &FoodPlan,
    facts: &super::FoodSummary,
) -> (Vec<(u32, u64)>, u64) {
    use sim_core::colony::content::{installed_or_bundled, FoodStorageClass};
    use sim_core::colony::Designation;
    let day = crate::runtime::food::day(res);
    let mut lots = Vec::new();
    let (pending_immediate, pending_winter) =
        super::harvest::pending_output(world, res, policy, facts);
    let winter_end = day
        .saturating_add(facts.winter_in)
        .saturating_add(reserve_days(res))
        .saturating_add(1);
    lots.push((winter_end, pending_winter));
    lots.push((
        day.saturating_add(policy.reserve_days).saturating_add(1),
        pending_immediate.saturating_sub(pending_winter),
    ));
    let Some(hearth) = crate::runtime::jobs::hearth::hearth_tiles(res).first().copied() else {
        let total = lots.iter().map(|(_, u)| *u).sum();
        return (lots, total);
    };
    let mut ordered: std::collections::BTreeSet<_> = res
        .colony
        .designations
        .iter()
        .filter_map(|(&tile, mark)| (*mark == Designation::Harvest).then_some(tile))
        .collect();
    for (_, job) in world.query::<&sim_core::colony::Job>().iter() {
        if let sim_core::colony::JobKind::Harvest { plant } = job.kind {
            ordered.insert(plant);
        }
    }
    let convertible = super::cooking::convertible_immediate(world, res, policy, facts);
    let mut capacity = super::harvest_capacity(world, res, policy, facts, convertible);
    let catalog = installed_or_bundled();
    let mut ripe = Vec::new();
    for (&tile, plant) in &res.food.plants {
        if plant.units_left == 0
            || !crate::runtime::food::plants::harvestable(res, tile)
            || !crate::commands::camp_reaches(res, tile)
        {
            continue;
        }
        let Some(food) = catalog
            .plant(plant.species)
            .and_then(|def| def.yield_item.definition().food.as_ref())
            .filter(|food| food.raw_edible)
        else {
            continue;
        };
        let units = u64::from(plant.units_left) * u64::from(food.units);
        let gone = day.saturating_add(food.lifetime_days(FoodStorageClass::Stockpile));
        if ordered.contains(&tile) {
            capacity = capacity.saturating_sub(units);
            lots.push((gone, units));
        } else if tile.0.abs_diff(hearth.0).max(tile.1.abs_diff(hearth.1))
            <= policy.harvest_radius(facts.lean_missing)
            && !res.colony.designations.contains_key(&tile)
        {
            ripe.push((gone, units, tile));
        }
    }
    // The steward takes the longest keepers first while short (D-CONTENT1-6); nearer breaks ties.
    ripe.sort_by_key(|(gone, _, tile)| {
        (
            std::cmp::Reverse(*gone),
            tile.0.abs_diff(hearth.0).max(tile.1.abs_diff(hearth.1)),
            tile.1,
            tile.0,
        )
    });
    for (gone, units, _) in ripe {
        if capacity == 0 {
            break;
        }
        let take = units.min(capacity);
        capacity -= take;
        lots.push((gone, take));
    }
    lots.retain(|(_, u)| *u > 0);
    let total = lots.iter().map(|(_, u)| *u).sum();
    (lots, total)
}

/// Units still unspoiled on day `day + days` if nobody ate (upper bound of what is left).
fn food_left_after(lots: &[(u32, u64)], day: u32, days: u32) -> u64 {
    let end = day.saturating_add(days);
    lots.iter()
        .filter(|(gone, _)| *gone > end)
        .map(|(_, units)| *units)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn food_days_count_spoilage() {
        // 10 units gone on day 3, 10 units gone on day 30; 5 units a day from day 0.
        let lots = [(3, 10), (30, 10)];
        let unmet = lean_unmet(&lots, 0, &[5000; 10]);
        // Days 0-1 eat the soon-gone lot, days 2-3 the late one: day 4 is the first short day.
        assert_eq!(unmet.iter().position(|n| *n > 0), Some(4));
        assert_eq!(food_left_after(&lots, 0, 4), 10);
    }
}
