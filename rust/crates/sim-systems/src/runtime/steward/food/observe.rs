//! Daily winter records use actual post-expiry stores at calendar boundaries.
use hecs::World;
use sim_core::chronicle::{CauseRef, ChronicleEntry, ChronicleKind};
use sim_core::colony::steward::{rules, Action};
use sim_engine::SimResources;

/// A ripe plant within the forage radius whose raw yield, stored now, lasts to the end of winter.
fn keeping_food_in_reach(
    res: &SimResources,
    policy: &sim_core::colony::steward::FoodPlan,
    facts: &super::FoodSummary,
) -> bool {
    let Some(hearth) = crate::runtime::jobs::hearth::hearth_tiles(res)
        .first()
        .copied()
    else {
        return false;
    };
    let catalog = sim_core::colony::content::installed_or_bundled();
    res.food.plants.iter().any(|(&tile, plant)| {
        plant.units_left > 0
            && tile.0.abs_diff(hearth.0).max(tile.1.abs_diff(hearth.1))
                <= policy.harvest_radius(facts.lean_missing)
            && crate::runtime::food::plants::harvestable(res, tile)
            && crate::commands::camp_reaches(res, tile)
            && catalog.plant(plant.species).is_some_and(|def| {
                def.yield_item
                    .definition()
                    .food
                    .as_ref()
                    .filter(|food| food.raw_edible)
                    .is_some_and(|food| {
                        food.lifetime_days(sim_core::colony::content::FoodStorageClass::Stockpile)
                            >= facts.winter_in.saturating_add(facts.winter_days)
                    })
            })
    })
}

/// Observe once after daily expiry; this never issues an order or changes policy.
pub fn observe(world: &World, res: &mut SimResources) {
    if res.rules.colony.is_none() {
        return;
    }
    let Ok(rules) = rules() else {
        return;
    };
    let Some(policy) = rules.rules.iter().find_map(|rule| match &rule.action {
        Action::FoodPlan(policy) => Some(policy),
        _ => None,
    }) else {
        return;
    };
    let day = crate::runtime::food::day(res);
    if res.food.firsts.last_plan_day == Some(day) {
        return;
    }
    res.food.firsts.last_plan_day = Some(day);
    let facts = super::summary(world, res, policy);
    let calendar = &res.rules.calendar;
    let year_days = calendar
        .days_per_season
        .saturating_mul(calendar.seasons_per_year);
    let Some(year) = day.checked_div(year_days) else {
        return;
    };
    let year_day = day % year_days;
    let winter_start = calendar
        .days_per_season
        .saturating_mul(policy.winter_season);
    let need = super::winter_need(facts.adults);
    if year_day == winter_start && facts.adults > 0 && facts.stored_units >= need {
        res.food.firsts.winter_started_with_stores.insert(year);
    }
    let settlement = res.settlements.keys().min().copied();
    // Winter-start evidence is retained even when automatic orders are disabled.
    let mut plan_entry = None;
    if (facts.preparing && res.steward.enabled) || year_day == winter_start {
        let index = res.chronicle.push_caused(
            ChronicleEntry::new(res.current_tick, ChronicleKind::WinterFoodPlan)
                .settlement(settlement)
                .cause(u32::try_from(need).unwrap_or(u32::MAX))
                .value(i64::try_from(facts.stored_units).unwrap_or(i64::MAX)),
            None,
        );
        res.food.winter_plans.insert(
            index,
            sim_core::colony::food::WinterPlanEvidence {
                tick: res.current_tick,
                daily_demand_milli: facts.daily_milli,
                stored_units: facts.stored_units,
                required_units: need,
            },
        );
        plan_entry = Some(index);
    }
    // CONTENT1 (D-CONTENT1-6): once a year, say when the lean season is short and no food that keeps
    // grows within reach (shortcut: drying of berries/meat is not counted as a keeping route).
    if facts.preparing
        && facts.lean_missing > 0
        && !keeping_food_in_reach(res, policy, &facts)
        && !res
            .chronicle
            .entries()
            .iter()
            .any(|e| e.kind == ChronicleKind::LeanNoKeepingFood && e.cause == year)
    {
        res.chronicle.push_caused(
            ChronicleEntry::new(res.current_tick, ChronicleKind::LeanNoKeepingFood)
                .settlement(settlement)
                .cause(year)
                .value(i64::try_from(facts.lean_missing).unwrap_or(i64::MAX)),
            plan_entry.map(CauseRef::Entry),
        );
    }
    if year_day == 0
        && year > 0
        && facts.adults > 0
        && facts.stored_units > 0
        && res
            .food
            .firsts
            .winter_started_with_stores
            .contains(&(year - 1))
        && res.food.firsts.survived_winters.is_empty()
    {
        let start_day = u64::from(
            (year - 1)
                .saturating_mul(year_days)
                .saturating_add(winter_start),
        );
        let start = res
            .chronicle
            .entries()
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, entry)| {
                (entry.kind == ChronicleKind::WinterFoodPlan
                    && entry.settlement == settlement
                    && crate::runtime::resource_regen::day_index_at(res, entry.tick) == start_day
                    && entry.value >= i64::from(entry.cause))
                .then(|| u32::try_from(index).ok())
                .flatten()
            });
        let Some(start) = start else {
            return;
        };
        // The milestone proves a living colony and stores at both boundaries,
        // not that every person survived or that no hunger death occurred.
        res.food.firsts.survived_winters.insert(year - 1);
        res.chronicle.push_caused(
            ChronicleEntry::new(res.current_tick, ChronicleKind::WinterStoredSurvived)
                .settlement(settlement)
                .cause(year - 1)
                .value(i64::try_from(facts.stored_units).unwrap_or(i64::MAX)),
            Some(CauseRef::Entry(start)),
        );
    }
}
