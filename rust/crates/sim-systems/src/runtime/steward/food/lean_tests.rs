//! CONTENT1 lean-season reserve (D-CONTENT1-6): spoilage-aware shortfall, keep-first harvest, caps.
use hecs::World;
use sim_core::colony::food::PlantState;
use sim_core::colony::steward::{Action, FoodPlan, LeanPlan};
use sim_core::colony::Command;
use sim_core::components::{Agent, Position, Settlement};
use sim_core::rules::WorldRules;
use sim_engine::SimResources;

/// The scan-every-lot form the single-pass `lean_unmet` replaced (D-CONTENT1-7 perf).
fn lean_unmet_reference(lots: &[(u32, u64)], start: u32, needs: &[u64]) -> Vec<u64> {
    let mut lots: Vec<(u32, u64)> = lots
        .iter()
        .filter(|(gone, _)| *gone > start)
        .map(|&(gone, units)| (gone, units * 1000))
        .collect();
    lots.sort_unstable();
    (start..)
        .zip(needs)
        .map(|(day, &daily)| {
            let mut need = daily;
            for (gone, left) in &mut lots {
                if need > 0 && *gone > day && *left > 0 {
                    let take = need.min(*left);
                    *left -= take;
                    need -= take;
                }
            }
            need
        })
        .collect()
}

#[test]
fn single_pass_lean_unmet_equals_the_full_scan() {
    use super::summary::lean_unmet;
    // A fixed LCG gives varied lots (gone days, sizes) and daily needs.
    let mut x: u64 = 0x9e37_79b9;
    let mut next = |m: u64| {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (x >> 33) % m
    };
    for _ in 0..200 {
        let start = next(60) as u32;
        let lots: Vec<(u32, u64)> = (0..next(40))
            .map(|_| (next(120) as u32, next(50)))
            .collect();
        let needs: Vec<u64> = (0..next(80)).map(|_| next(20_000)).collect();
        assert_eq!(
            lean_unmet(&lots, start, &needs),
            lean_unmet_reference(&lots, start, &needs)
        );
    }
}

#[test]
fn lean_unmet_counts_food_gone_before_it_is_eaten() {
    use super::summary::lean_unmet;
    // 4 a day over days 18-23: lot A (10, gone day 20) feeds days 18-19 and rots 2; lot B (10, gone
    // 30) feeds days 20-21 and half of 22; days 22-23 lack 2 + 4.
    assert_eq!(
        lean_unmet(&[(20, 10), (30, 10)], 18, &[4000; 6]),
        vec![0, 0, 0, 0, 2000, 4000]
    );
    // Roots gone on day 19 feed only day 18: 100 units still leave 5 days unfed.
    assert_eq!(
        lean_unmet(&[(19, 100)], 18, &[10_000; 6]),
        vec![0, 10_000, 10_000, 10_000, 10_000, 10_000]
    );
    // Food that outlasts the window covers it exactly.
    assert_eq!(lean_unmet(&[(40, 60)], 18, &[10_000; 6]), vec![0; 6]);
}

#[test]
fn harvest_reach_grows_only_while_the_lean_season_is_short() {
    let (_, _, policy) = fixture(0);
    let lean = policy.lean.clone().unwrap();
    assert_eq!(policy.harvest_radius(0), policy.forage_radius);
    assert_eq!(
        policy.harvest_radius(1),
        lean.forage_radius.max(policy.forage_radius)
    );
    assert!(
        lean.forage_radius > policy.forage_radius,
        "steward.ron: forays reach past the daily radius"
    );
}

#[test]
fn lean_fill_credits_only_the_days_a_harvest_lasts_latest_first() {
    let (_, _, policy) = fixture(0);
    let mut unmet = vec![1000, 1000, 1000, 1000];
    let mut gap = 4;
    // A short keeper (2 days) can feed only days 0-1: 3 units fill day 1, then day 0, 1 unit is wasted.
    super::harvest::lean_fill(&policy, &mut unmet, &mut gap, 2, 3);
    assert_eq!((unmet.clone(), gap), (vec![0, 0, 1000, 1000], 2));
    // A long keeper fills the late days.
    super::harvest::lean_fill(&policy, &mut unmet, &mut gap, 18, 1);
    assert_eq!((unmet, gap), (vec![0, 0, 1000, 0], 1));
}

/// Day 14 (winter 18-24), one adult, a stockpile, a root plant 1 tile out and `hazels` hazels 6 out.
fn fixture(hazels: u32) -> (World, SimResources, FoodPlan) {
    let mut world = World::new();
    let mut res = SimResources::new(24, 24, sim_core::MaterialRegistry::new());
    res.rules = WorldRules::colony(1);
    res.rules.clock_offset_ticks = 0;
    res.ticks_per_day = res.rules.calendar.ticks_per_day;
    res.current_tick = 14 * res.ticks_per_day;
    let mut settlement = Settlement::new_with_id(1, 0);
    settlement.formation_tile = (8, 8);
    res.settlements.insert(1, settlement);
    world.spawn((Agent { id: 1 }, Position::new(8, 8)));
    assert!(
        crate::commands::apply_command(
            &mut world,
            &mut res,
            Command::AddStockpile {
                x0: 7,
                y0: 7,
                x1: 8,
                y1: 7
            }
        )
        .accepted
    );
    let mut policy = sim_core::colony::steward::rules()
        .expect("rules")
        .rules
        .iter()
        .find_map(|rule| match &rule.action {
            Action::FoodPlan(p) => Some(p.clone()),
            _ => None,
        })
        .expect("food policy");
    assert!(
        policy.lean.is_some(),
        "steward.ron rule 8 carries the lean plan"
    );
    policy.recipes.clear();
    policy.vessel_recipes.clear();
    policy.harvest_batch = 1;
    let catalog = sim_core::colony::content::installed_or_bundled();
    let root = catalog.plant_by_name("wild_root").expect("root plant");
    let hazel = catalog.plant_by_name("hazel").expect("hazel");
    res.food.plants.insert(
        (9, 8),
        PlantState {
            species: root,
            units_left: 5,
            next_regrow_day: u32::MAX,
        },
    );
    for i in 0..hazels {
        res.food.plants.insert(
            (10 + i, 14),
            PlantState {
                species: hazel,
                units_left: 1,
                next_regrow_day: u32::MAX,
            },
        );
    }
    (world, res, policy)
}

fn marks(commands: &[Command]) -> Vec<(u32, u32)> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::DesignateHarvest { x0, y0, .. } => Some((*x0, *y0)),
            _ => None,
        })
        .collect()
}

#[test]
fn short_lean_season_marks_keeping_food_before_nearer_roots() {
    let (world, res, mut policy) = fixture(1);
    policy.lean = Some(LeanPlan {
        max_extra_marks: 0,
        ..policy.lean.clone().unwrap()
    });
    let facts = super::summary(&world, &res, &policy);
    assert!(
        facts.lean_missing > 0,
        "no stores: the lean season is short"
    );
    let marks = marks(&super::harvest::plan(&world, &res, &policy, &facts));
    assert_eq!(
        marks,
        vec![(10, 14)],
        "hazel (18 keep-days) before the nearer root (10)"
    );
}

#[test]
fn harvest_marks_scale_with_the_lean_shortfall_and_stop_at_the_ceiling() {
    let (world, res, mut policy) = fixture(12);
    let facts = super::summary(&world, &res, &policy);
    let lean = policy.lean.clone().unwrap();
    let extra = facts.lean_missing.div_ceil(u64::from(lean.units_per_mark));
    let scaled = marks(&super::harvest::plan(&world, &res, &policy, &facts)).len() as u64;
    assert_eq!(
        scaled,
        1 + extra,
        "batch 1 + one per {} missing units",
        lean.units_per_mark
    );
    policy.lean = Some(LeanPlan {
        max_extra_marks: 2,
        ..lean
    });
    let capped = marks(&super::harvest::plan(&world, &res, &policy, &facts)).len();
    assert_eq!(capped, 3, "ceiling: batch 1 + 2 extra");
    policy.lean = None;
    let facts = super::summary(&world, &res, &policy);
    let base = marks(&super::harvest::plan(&world, &res, &policy, &facts)).len();
    assert_eq!(
        base, 1,
        "without the lean plan the authored batch caps the firing"
    );
}
