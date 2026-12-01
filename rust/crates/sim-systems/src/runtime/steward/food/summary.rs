//! Physical food summary shared by planning, alerts and food acceptance observers.
use hecs::World;
use sim_core::colony::content::FoodStorageClass;
use sim_core::colony::food::FoodOwner;
use sim_core::colony::steward::FoodPlan;
use sim_core::colony::ItemKind;
use sim_core::components::{Agent, Child, Cold};
use sim_engine::SimResources;
use std::collections::{BTreeMap, BTreeSet};

/// Fresh reachable food only; ingredient potential never inflates edible stores.
#[derive(Debug, Default)]
pub struct FoodSummary {
    /// Actual fresh edible units in storage.
    pub stored_units: u64,
    /// Actual fresh edible units in all reachable owners, including hands.
    pub usable_units: u64,
    /// Cooked units available now.
    pub cooked_units: u64,
    /// Stored edible units lasting through the authored winter keep horizon.
    pub winter_units: u64,
    /// Stored units expiring within two days.
    pub expiring_units: u64,
    /// Fresh reachable pieces by item, including inedible ingredients.
    pub pieces: BTreeMap<ItemKind, u64>,
    /// Nutritional groups currently supplied by fresh reachable items.
    pub groups: BTreeSet<String>,
    /// Living adult count.
    pub adults: u64,
    /// All-member daily demand in thousandths before seasonal cold.
    pub warm_daily_milli: u64,
    /// All-member daily demand in thousandths, including current cold.
    pub daily_milli: u64,
    /// Days until the current year's winter begins, zero during winter.
    pub winter_in: u32,
    /// Whether the authored winter preparation window is active.
    pub preparing: bool,
    /// Winter reserve horizon in days past winter's start: one season, or the PLAY0a player
    /// policy (`PlayerPolicy::reserve_days`) when set.
    pub winter_days: u32,
    /// CONTENT1: reachable edible lots as (first day they are gone, units), for the lean-season reserve.
    pub lean_lots: Vec<(u32, u64)>,
    /// CONTENT1: unmet need per day (thousandths) from today to the end of the coming winter
    /// (`FoodPlan::lean`; empty outside the preparation window and winter).
    pub lean_unmet: Vec<u64>,
    /// CONTENT1: the units `lean_unmet` adds up to.
    pub lean_missing: u64,
}

/// PLAY0a: winter reserve days past winter's start: the player's policy, else one season.
pub fn reserve_days(res: &SimResources) -> u32 {
    res.policy
        .reserve_days
        .map_or(res.rules.calendar.days_per_season, u32::from)
}

/// Frozen owner bar: warm adults times six days times 12/5 units per day.
pub fn winter_need(adults: u64) -> u64 {
    adults.saturating_mul(72).div_ceil(5)
}

/// Prospective winter demand uses the authored cold rate even before people are cold.
pub(super) fn winter_target(policy: &FoodPlan, facts: &FoodSummary) -> u64 {
    facts
        .warm_daily_milli
        .saturating_mul(u64::from(policy.cold_multiplier))
        .saturating_mul(u64::from(facts.winter_days))
        .div_ceil(1_000_000)
        .max(winter_need(facts.adults))
}

/// Build one food planning snapshot, never once per person or per tick.
pub fn summary(world: &World, res: &SimResources, policy: &FoodPlan) -> FoodSummary {
    let mut facts = FoodSummary::default();
    for (_, (_, child, cold)) in world
        .query::<(&Agent, Option<&Child>, Option<&Cold>)>()
        .iter()
    {
        let rate = if child.is_some() {
            policy.child_daily_milli
        } else {
            facts.adults += 1;
            policy.adult_daily_milli
        };
        facts.warm_daily_milli += u64::from(rate);
        let multiplier = if cold.is_some() {
            policy.cold_multiplier
        } else {
            1000
        };
        facts.daily_milli += u64::from(rate) * u64::from(multiplier) / 1000;
    }
    let day = crate::runtime::food::day(res);
    let year_days = res
        .rules
        .calendar
        .days_per_season
        .saturating_mul(res.rules.calendar.seasons_per_year);
    let year_day = day.checked_rem(year_days).unwrap_or(0);
    let winter_start = res
        .rules
        .calendar
        .days_per_season
        .saturating_mul(policy.winter_season);
    facts.winter_in = winter_start.saturating_sub(year_day);
    facts.winter_days = reserve_days(res);
    facts.preparing = year_day >= policy.reserve_start_day && year_day < winter_start;
    let positions: BTreeMap<_, _> = world
        .query::<(&Agent, &sim_core::components::Position)>()
        .iter()
        .map(|(_, (agent, position))| (agent.id, (position.x, position.y)))
        .collect();
    for owner in res.food.ages.keys().copied() {
        let Some(stack) = crate::runtime::food::items::stack(world, res, owner) else {
            continue;
        };
        let Some(food) = &stack.kind.definition().food else {
            continue;
        };
        let Ok(remaining) = crate::runtime::food::storage::remaining_days(world, res, owner, day)
        else {
            continue;
        };
        if remaining == 0 || !reachable(&positions, res, owner) {
            continue;
        }
        *facts.pieces.entry(stack.kind).or_default() += u64::from(stack.count);
        facts.groups.extend(food.groups.iter().cloned());
        if !food.raw_edible {
            continue;
        }
        let units = u64::from(stack.count) * u64::from(food.units);
        facts.usable_units += units;
        facts.lean_lots.push((day.saturating_add(remaining), units));
        if food.cooked {
            facts.cooked_units += units;
        }
        if crate::runtime::food::storage::class(res, owner) == FoodStorageClass::Ground {
            continue;
        }
        facts.stored_units += units;
        if remaining <= 2 {
            facts.expiring_units += units;
        }
        if covers_winter(remaining, facts.winter_in, policy.winter_keep_days) {
            facts.winter_units += units;
        }
    }
    if policy.lean.is_some() {
        #[cfg(feature = "subprofile")]
        let timer = crate::subprofile::Timer::start();
        if let Some(needs) = lean_needs(res, policy, day, facts.warm_daily_milli) {
            facts.lean_unmet = lean_unmet(&facts.lean_lots, day, &needs);
            facts.lean_missing = facts.lean_unmet.iter().sum::<u64>().div_ceil(1000);
        }
        #[cfg(feature = "subprofile")]
        timer.stop("c1_lean_sim");
    }
    facts
}

/// CONTENT1 need per day (thousandths) from `day` to the end of the coming winter while preparing,
/// or of the current winter: `warm_milli` before winter, the cold rate in it. Food eaten before
/// winter is not there in winter, so those days count too. None outside both windows.
pub(super) fn lean_needs(
    res: &SimResources,
    policy: &FoodPlan,
    day: u32,
    warm_milli: u64,
) -> Option<Vec<u64>> {
    let calendar = &res.rules.calendar;
    let year_days = calendar
        .days_per_season
        .saturating_mul(calendar.seasons_per_year);
    let year_day = day.checked_rem(year_days)?;
    let winter_start = calendar
        .days_per_season
        .saturating_mul(policy.winter_season);
    let winter_end = winter_start.saturating_add(calendar.days_per_season);
    let in_winter = year_day >= winter_start && year_day < winter_end;
    if !in_winter && (year_day < policy.reserve_start_day || year_day >= winter_start) {
        return None;
    }
    let cold = warm_milli.saturating_mul(u64::from(policy.cold_multiplier)) / 1000;
    // PLAY0a: the reserve reaches `reserve_days` past winter's start (one season unless the player set it).
    let reserve_end = winter_start.saturating_add(reserve_days(res));
    Some(
        (year_day..reserve_end)
            .map(|d| if d < winter_start { warm_milli } else { cold })
            .collect(),
    )
}

/// CONTENT1 unmet need (thousandths) on each day from `start` (`needs[i]` is day `start + i`), eating
/// the soonest-gone lot first; a lot gone by a day feeds nobody that day (it spoiled).
pub fn lean_unmet(lots: &[(u32, u64)], start: u32, needs: &[u64]) -> Vec<u64> {
    let mut lots: Vec<(u32, u64)> = lots
        .iter()
        .filter(|(gone, _)| *gone > start)
        .map(|&(gone, units)| (gone, units.saturating_mul(1000)))
        .collect();
    lots.sort_unstable();
    let mut unmet = Vec::with_capacity(needs.len());
    // Days only grow and lots only empty, so a lot skipped once (gone or eaten) stays skipped:
    // `first` walks the sorted lots once (perf; same result as scanning every lot each day).
    let mut first = 0;
    for (day, &daily) in (start..).zip(needs) {
        while lots
            .get(first)
            .is_some_and(|&(gone, left)| gone <= day || left == 0)
        {
            first += 1;
        }
        let mut need = daily;
        for (gone, left) in &mut lots[first..] {
            if need == 0 {
                break;
            }
            if *gone <= day || *left == 0 {
                continue;
            }
            let take = need.min(*left);
            *left -= take;
            need -= take;
        }
        unmet.push(need);
    }
    unmet
}

pub(super) fn reachable(
    positions: &BTreeMap<u64, (u32, u32)>,
    res: &SimResources,
    owner: FoodOwner,
) -> bool {
    let tile = match owner {
        FoodOwner::Ground(tile) => Some(tile),
        FoodOwner::Shelf { workshop, .. } => res
            .colony
            .workshops
            .get(&workshop)
            .map(|shop| shop.work_tile()),
        FoodOwner::Pot { id, .. } => res.food.pots.get(&id).map(|pot| pot.tile),
        FoodOwner::Carried(id) => positions.get(&id).copied(),
    };
    tile.is_some_and(|tile| crate::commands::camp_reaches(res, tile))
}

/// Expiry on the exclusive winter end is sufficient; expired food never qualifies.
pub(super) const fn covers_winter(remaining: u32, winter_in: u32, keep_days: u32) -> bool {
    remaining > 0 && remaining >= winter_in.saturating_add(keep_days)
}

/// Records `c1_horizon_short` on every return path (subprofile builds only).
#[cfg(feature = "subprofile")]
struct HorizonTimer(crate::subprofile::Timer);
#[cfg(feature = "subprofile")]
impl Drop for HorizonTimer {
    fn drop(&mut self) {
        std::mem::replace(&mut self.0, crate::subprofile::Timer::start()).stop("c1_horizon_short");
    }
}

/// CONTENT1 food-security horizon (`FoodPlan::horizon_permille`): whether the stores fall short of
/// the food the village, with `extra` more adults, needs until its next reliable food. Before and
/// during winter that is the rest of winter at the authored cold rate (only food that keeps until
/// winter counts while preparing); otherwise `reserve_days`. Sick adults are lost labour: the need
/// grows by adults / healthy adults. Pure read; off (false) when `horizon_permille` is 0.
pub fn horizon_short(world: &World, res: &SimResources, policy: &FoodPlan, extra: u64) -> bool {
    horizon_short_with(world, res, policy, Joiners::eaters(extra, policy))
}

/// CONTENT1 (D-CONTENT1-9): a migrant wave's load on the food horizon. `adults` join the head
/// count (the sick-labour ratio); `demand_milli` is their daily ration; `net_milli` is that ration
/// minus what they are expected to gather per day (negative when they bring more than they eat).
/// `reserve_only`: judge by the ordinary `reserve_days` horizon with `net_milli` (the newcomers'
/// labour counts) instead of the lean-season / winter reserve, which uses the whole ration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Joiners {
    /// Newcomers added to the head count.
    pub adults: u64,
    /// Their daily ration, in thousandths.
    pub demand_milli: u64,
    /// Ration minus expected gathering per day, in thousandths.
    pub net_milli: i64,
    /// Judge by the `reserve_days` horizon only.
    pub reserve_only: bool,
}

impl Joiners {
    /// `extra` adults who gather nothing (the judgement before D-CONTENT1-9).
    pub fn eaters(extra: u64, policy: &FoodPlan) -> Self {
        let demand = extra.saturating_mul(u64::from(policy.adult_daily_milli));
        Self {
            adults: extra,
            demand_milli: demand,
            net_milli: i64::try_from(demand).unwrap_or(i64::MAX),
            reserve_only: false,
        }
    }
}

fn add_net(base: u64, net: i64) -> u64 {
    if net >= 0 {
        base.saturating_add(net.unsigned_abs())
    } else {
        base.saturating_sub(net.unsigned_abs())
    }
}

/// [`horizon_short`] with a migrant wave's expected net contribution ([`Joiners`]).
pub fn horizon_short_with(
    world: &World,
    res: &SimResources,
    policy: &FoodPlan,
    joiners: Joiners,
) -> bool {
    let extra = joiners.adults;
    if policy.horizon_permille == 0 {
        return false;
    }
    #[cfg(feature = "subprofile")]
    let _timer = HorizonTimer(crate::subprofile::Timer::start());
    let facts = summary(world, res, policy);
    let sick = world
        .query::<(&Agent, &sim_core::colony::people::Sick)>()
        .without::<&Child>()
        .iter()
        .count() as u64;
    if policy.lean.is_some() && !joiners.reserve_only {
        // CONTENT1 (D-CONTENT1-6): the lean-season reserve judges food by what is left on each day.
        let day = crate::runtime::food::day(res);
        let warm = facts.warm_daily_milli.saturating_add(joiners.demand_milli);
        if let Some(needs) = lean_needs(res, policy, day, warm) {
            let adults = facts.adults.saturating_add(extra);
            let needs: Vec<u64> = needs
                .into_iter()
                .map(|n| {
                    n * u64::from(policy.horizon_permille) / 1000 * adults.max(1)
                        / adults.saturating_sub(sick).max(1)
                })
                .collect();
            return lean_unmet(&facts.lean_lots, day, &needs)
                .iter()
                .any(|n| *n > 0);
        }
    }
    let calendar = &res.rules.calendar;
    let year_days = calendar
        .days_per_season
        .saturating_mul(calendar.seasons_per_year);
    let year_day = crate::runtime::food::day(res)
        .checked_rem(year_days)
        .unwrap_or(0);
    let winter_start = calendar
        .days_per_season
        .saturating_mul(policy.winter_season);
    let winter_end = winter_start.saturating_add(calendar.days_per_season);
    let in_winter = year_day >= winter_start && year_day < winter_end;
    let (days, daily_milli, have) = if (in_winter || facts.preparing) && !joiners.reserve_only {
        let days = if in_winter {
            winter_start
                .saturating_add(facts.winter_days)
                .saturating_sub(year_day)
        } else {
            facts.winter_days
        };
        let warm = facts.warm_daily_milli.saturating_add(joiners.demand_milli);
        let cold = warm.saturating_mul(u64::from(policy.cold_multiplier)) / 1000;
        let have = if in_winter {
            facts.usable_units
        } else {
            facts.winter_units
        };
        (u64::from(days), cold, have)
    } else {
        (
            u64::from(policy.reserve_days),
            add_net(facts.daily_milli, joiners.net_milli),
            facts.usable_units,
        )
    };
    let adults = facts.adults.saturating_add(extra);
    let healthy = adults.saturating_sub(sick).max(1);
    let need = daily_milli
        .saturating_mul(days)
        .saturating_mul(u64::from(policy.horizon_permille))
        / 1000
        * adults.max(1)
        / healthy;
    have.saturating_mul(1000) < need
}
