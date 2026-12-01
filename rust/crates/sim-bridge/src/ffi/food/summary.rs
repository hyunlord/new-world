//! Food alert observations use the same summary as the steward, with no UI policy copy.
use sim_core::colony::steward::{rules, Action};
use sim_engine::SimResources;

/// One colony-wide supply observation; colony fission is disabled in this pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoodSummaryView {
    /// Actual stored edible satiety units.
    pub stored: u64,
    /// Daily demand in thousandths of units.
    pub daily_milli: u64,
    /// Warm-adult owner winter reserve bar.
    pub winter_need: u64,
    /// Days until winter, zero during winter.
    pub winter_in: u32,
    /// Authored preparation window is active.
    pub preparing: bool,
    /// Stored edible units expiring within two days.
    pub expiring: u64,
    /// Real camp tile for alert navigation.
    pub tile: (u32, u32),
    /// PLAY0a forecast (same summary, pure read).
    pub forecast: sim_systems::runtime::steward::food::forecast::Forecast,
    /// PLAY0a: whole days of firewood at today's burn (-1 when nothing burns).
    pub firewood_days: i64,
    /// PLAY0a why-chain: 1-based day the player set the reserve lever (-1 = auto).
    pub reserve_order_day: i64,
    /// PLAY0a why-chain: 1-based day the player set the migrant lever (-1 = auto).
    pub migrant_order_day: i64,
    /// PLAY0a migrant policy bridge code (0 auto, 1 always, 2 never, 3 food days) and its days.
    pub migrant_policy: (i64, i64),
}
/// No defaults are invented if the food planning rule is absent or invalid.
pub fn collect_food_summary(world: &hecs::World, res: &SimResources) -> Option<FoodSummaryView> {
    res.rules.colony?;
    let registry = rules().ok()?;
    let policy = registry.rules.iter().find_map(|rule| match &rule.action {
        Action::FoodPlan(policy) => Some(policy),
        _ => None,
    })?;
    let facts = sim_systems::runtime::steward::food::summary(world, res, policy);
    let (&settlement, first) = res.settlements.iter().min_by_key(|(id, _)| *id)?;
    let tile = first.formation_tile;
    let calendar = &res.rules.calendar;
    let season = sim_systems::runtime::food::day(res) / calendar.days_per_season.max(1)
        % calendar.seasons_per_year.max(1);
    let burn = res.rules.society.firewood.map_or(0.0, |rule| {
        sim_systems::runtime::settlement::firewood::burn_per_day(
            &rule,
            usize::try_from(season).unwrap_or(0),
        )
    });
    let wood = sim_systems::runtime::settlement::firewood::wood_in_hand(world, res, settlement);
    // shortcut: whole days at today's season burn; the HUD has no fractional firewood view.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let firewood_days = if burn > 0.0 {
        (wood as f64 / burn).floor() as i64
    } else {
        -1
    };
    Some(FoodSummaryView {
        stored: facts.stored_units,
        daily_milli: facts.daily_milli,
        winter_need: sim_systems::runtime::steward::food::winter_need(facts.adults),
        winter_in: facts.winter_in,
        preparing: facts.preparing,
        expiring: facts.expiring_units,
        tile,
        forecast: sim_systems::runtime::steward::food::forecast::forecast(world, res, policy),
        firewood_days,
        reserve_order_day: order_day(res, res.policy.reserve_set),
        migrant_order_day: order_day(res, res.policy.migrants_set),
        migrant_policy: match res.policy.migrants {
            sim_core::colony::policy::MigrantPolicy::Auto => (0, 0),
            sim_core::colony::policy::MigrantPolicy::Always => (1, 0),
            sim_core::colony::policy::MigrantPolicy::Never => (2, 0),
            sim_core::colony::policy::MigrantPolicy::FoodDays(days) => (3, i64::from(days)),
        },
    })
}

fn order_day(res: &SimResources, tick: Option<u64>) -> i64 {
    tick.map_or(-1, |tick| {
        i64::try_from(tick / res.rules.calendar.ticks_per_day.max(1) + 1).unwrap_or(i64::MAX)
    })
}
