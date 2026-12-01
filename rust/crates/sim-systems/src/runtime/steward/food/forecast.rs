//! PLAY0a forecast (brief PLAY0 §2.4): what the player sees before a food shortfall happens.
//!
//! A pure read of the same physical food summary the steward plans with: no order, no state change.
//! The projection eats the reachable lots soonest-gone first at today's consumption (spoilage by
//! item lifetime and store, as `summary::lean_unmet`), with no future harvest counted.
use super::summary::{lean_needs, lean_unmet, reserve_days, summary};
use hecs::World;
use sim_core::colony::steward::FoodPlan;
use sim_engine::SimResources;

/// Longest food-days projection.
pub const MAX_DAYS: u32 = 99;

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
    let (need_units, missing_units, short_in) =
        match lean_needs(res, policy, day, facts.warm_daily_milli) {
            Some(needs) if !needs.is_empty() => {
                let unmet = lean_unmet(&facts.lean_lots, day, &needs);
                (
                    needs.iter().sum::<u64>().div_ceil(1000),
                    unmet.iter().sum::<u64>().div_ceil(1000),
                    unmet
                        .iter()
                        .position(|n| *n > 0)
                        .map(|i| u32::try_from(i).unwrap_or(u32::MAX)),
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
    }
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
