//! PLAY0a policy levers (brief PLAY0 §2.1, §2.2, §2.6): every lever is a logged player command, saved in
//! the current save tail (pre-life-clock colony saves are refused), refused inside a steward envelope, and changes
//! what the steward does: reserve days the winter reserve, migrants the answer to a waiting wave, domain levels the
//! defence/trade counts.
mod colony_support;

use colony_support::tick_checked;
use sim_core::colony::neighbours::{VisitState, WaveAnswer};
use sim_core::colony::policy::{Domain, MigrantPolicy, PlayerPolicy};
use sim_core::colony::steward::{rules, Action, FoodPlan, StewardScope};
use sim_core::colony::Command;
use sim_systems::commands::submit;
use sim_systems::runtime::steward::food::{forecast::forecast, summary};
use sim_systems::save;

const DAY: u64 = 1_440;

fn plan() -> FoodPlan {
    rules()
        .unwrap()
        .rules
        .iter()
        .find_map(|rule| match &rule.action {
            Action::FoodPlan(plan) => Some(plan.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn levers_are_logged_saved_and_pre_life_clock_colony_saves_are_refused() {
    let mut engine = sim_test::colony_engine(0);
    let v29 = save::save_format29(&mut engine).expect("format 29");
    for cmd in [
        Command::SetReservePolicy { days: Some(20) },
        Command::SetMigrantPolicy {
            policy: MigrantPolicy::FoodDays(5),
        },
        Command::SetDomainPriority {
            domain: Domain::Food,
            level: 1,
        },
    ] {
        assert!(submit(&mut engine, cmd.clone()).accepted, "{cmd:?}");
    }
    for bad in [
        Command::SetReservePolicy { days: Some(31) },
        Command::SetDomainPriority {
            domain: Domain::Trade,
            level: 6,
        },
        Command::SetReservePolicy { days: Some(20) },
        Command::Steward {
            rule: 19,
            command: Box::new(Command::SetMigrantPolicy {
                policy: MigrantPolicy::Always,
            }),
        },
    ] {
        assert!(!submit(&mut engine, bad.clone()).accepted, "{bad:?}");
    }
    let log: Vec<&str> = engine
        .resources
        .colony
        .command_log
        .iter()
        .map(|r| r.command.name())
        .collect();
    assert_eq!(
        &log[..3],
        &[
            "set_reserve_policy",
            "set_migrant_policy",
            "set_domain_priority"
        ]
    );
    let expected = engine.resources.policy.clone();
    assert_eq!(expected.reserve_days, Some(20));
    assert_eq!(expected.reserve_set, Some(0));
    let bytes = save::save(&mut engine).expect("current format");
    assert_eq!(&bytes[8..12], &save::FORMAT_VERSION.to_le_bytes());
    assert_eq!(
        save::load(&bytes).expect("loads").resources.policy,
        expected
    );
    // M1b refuses pre-life-clock colony saves instead of guessing biological ages.
    assert!(matches!(
        save::load(&v29),
        Err(save::SaveError::LifeClock { found: 29 })
    ));

    // Baseline worlds remain compatible; format 29 has no policy tail.
    let mut baseline = sim_test::baseline_engine(0);
    let legacy = save::save_format29(&mut baseline).expect("baseline format 29");
    let old = save::load(&legacy).expect("baseline format 29 loads");
    assert_eq!(old.resources.policy, PlayerPolicy::default());
}

#[test]
fn reserve_days_set_the_steward_winter_reserve_and_the_forecast_need() {
    let mut engine = sim_test::colony_engine(0);
    let plan = plan();
    let season = engine.resources.rules.calendar.days_per_season;
    // Into the preparation window, where the reserve is planned.
    while sim_systems::runtime::food::day(&engine.resources)
        % (season * engine.resources.rules.calendar.seasons_per_year)
        < plan.reserve_start_day
    {
        tick_checked(&mut engine);
    }
    let auto = forecast(&engine.world, &engine.resources, &plan);
    assert_eq!(auto.reserve_days, season);
    assert!(!auto.reserve_set);
    assert_eq!(
        summary(&engine.world, &engine.resources, &plan).winter_days,
        season
    );
    assert!(submit(&mut engine, Command::SetReservePolicy { days: Some(20) }).accepted);
    let raised = forecast(&engine.world, &engine.resources, &plan);
    assert_eq!(raised.reserve_days, 20);
    assert!(raised.reserve_set);
    assert_eq!(
        summary(&engine.world, &engine.resources, &plan).winter_days,
        20
    );
    assert!(
        raised.need_units > auto.need_units,
        "a longer reserve needs more food: {} vs {}",
        raised.need_units,
        auto.need_units
    );
    assert!(raised.missing_units >= auto.missing_units);
    assert!(submit(&mut engine, Command::SetReservePolicy { days: Some(0) }).accepted);
    let none = forecast(&engine.world, &engine.resources, &plan);
    assert!(none.need_units < auto.need_units);
}

/// The steward answers the first waiting wave by the player's policy, not by its own judgement.
fn first_answer(policy: MigrantPolicy) -> Option<WaveAnswer> {
    let mut engine = sim_test::colony_engine(3);
    assert!(
        submit(
            &mut engine,
            Command::SetSteward {
                on: true,
                scope: StewardScope::All,
            }
        )
        .accepted
    );
    assert!(submit(&mut engine, Command::SetMigrantPolicy { policy }).accepted);
    while engine.current_tick() < 14 * DAY {
        tick_checked(&mut engine);
        if let Some(w) = engine
            .resources
            .colony
            .neighbours
            .waves
            .iter()
            .find(|w| w.answer.is_some() && !matches!(w.state, VisitState::Arriving))
        {
            return w.answer;
        }
    }
    None
}

#[test]
fn migrant_policy_decides_the_steward_answer() {
    assert_eq!(
        first_answer(MigrantPolicy::Never),
        Some(WaveAnswer::Declined)
    );
    assert_eq!(
        first_answer(MigrantPolicy::Always),
        Some(WaveAnswer::Accepted)
    );
}

#[test]
fn defence_and_trade_levels_scale_the_steward_counts() {
    let mut p = PlayerPolicy::default();
    assert_eq!(p.scaled(Domain::Defence, 4), 4);
    p.domains[usize::from(Domain::Defence.code())] = 1;
    p.domains[usize::from(Domain::Trade.code())] = 5;
    assert_eq!(p.scaled(Domain::Defence, 4), 8);
    assert_eq!(
        p.scaled(Domain::Trade, 2),
        0,
        "trade last = no automatic barter"
    );
}
