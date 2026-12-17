//! FoodDailySystem: day-boundary plant opportunities, physical spoilage and bounded meal history.
//!
//! Priority: 119. Interval: calendar day, at its first tick. Colony only.
//! Reads: calendar, plant and food data, physical storage owners.
//! Writes: FoodState plants/ages/meals/tallies, physical items and item ledger.
//! Events: exact food expiry accounting; narrative consumers read the resulting tallies.
pub mod choice;
pub mod drying;
pub mod events;
pub mod evidence;
mod evidence_validation;
mod ground;
pub mod items;
pub mod loss;
pub mod meals;
pub mod migration;
pub mod origin;
mod owners;
mod placement;
pub mod plants;
mod pots;
pub mod reserves;
pub mod storage;
mod validation;
use hecs::World;
use sim_engine::{RuntimeSystem, SimResources};
pub use validation::validate;

/// Current zero-based simulation calendar day.
pub fn day(res: &SimResources) -> u32 {
    u32::try_from(crate::runtime::resource_regen::day_index(res)).unwrap_or(u32::MAX)
}

/// Calendar-bound daily food maintenance with no per-tick plant or stack scan.
pub struct FoodDailySystem {
    interval: u64,
}
impl FoodDailySystem {
    /// Once a day: schedules are written in minutes of the 1,440-minute day and the engine rescales them to this
    /// world's day (v5 M1b; `ticks_per_day` here ran it every 1,000 ticks on the 1,200-tick day). A stopped clock
    /// keeps interval 1. No per-system evolving state is persisted.
    pub fn new(res: &SimResources) -> Self {
        Self {
            interval: if res.ticks_per_day == 0 {
                1
            } else {
                sim_engine::MINUTES_PER_DAY
            },
        }
    }
}
impl RuntimeSystem for FoodDailySystem {
    fn name(&self) -> &str {
        "FoodDailySystem"
    }
    fn priority(&self) -> u32 {
        119
    }
    fn tick_interval(&self) -> u64 {
        self.interval
    }
    fn tick_offset(&self, res: &SimResources) -> u64 {
        (self.interval - res.clock_offset_minutes() % self.interval) % self.interval
    }
    fn tick(&mut self, world: &mut World, res: &mut SimResources) {
        if res.rules.colony.is_none() {
            return;
        }
        let day = day(res);
        if res.food.last_daily_day == Some(day) {
            return;
        }
        if let Err(error) = storage::spoil_day(world, res, day) {
            panic!("food ownership invariant failed during daily expiry: {error}");
        }
        if let Err(error) = drying::advance(res) {
            panic!("food ownership invariant failed during drying: {error}");
        }
        let previous_day = res.food.last_daily_day;
        plants::advance_day(res, day, previous_day);
        crate::runtime::steward::food::observe(world, res);
        evidence::observe_day(res);
        let window = res.rules.calendar.days_to_ticks(3);
        for meals in res.food.meals.values_mut() {
            meals.prune(res.current_tick, window);
        }
        res.food.last_daily_day = Some(day);
        res.food.touch();
    }
}

#[cfg(test)]
mod operation_tests;
