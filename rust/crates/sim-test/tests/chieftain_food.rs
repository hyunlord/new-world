//! Standing food orders use real harvest jobs and the existing needs/will gates.
mod colony_support;
use colony_support::*;
use sim_core::colony::{
    content::installed_or_bundled, food::PlantState, Command, Designation, ItemKind, ItemSpec, Job,
    JobKind, WorkPriorities, WorkType,
};
use sim_core::components::{Agent, BuildingKind, Sleep};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::runtime::jobs::{invariants, JobAssignSystem};

fn fixture() -> SimEngine {
    let mut engine = job_world(30, 30);
    engine
        .resources
        .building_kinds
        .insert((2, 2), BuildingKind::Hearth);
    engine.resources.rules.clock_offset_ticks = 0;
    for x in 1..=4 {
        let person = worker(&mut engine, x, 1);
        engine
            .world
            .insert_one(person, Sleep::new(0.0, 0.0))
            .unwrap();
        plant(&mut engine, (x + 5, 5), 4);
        engine
            .resources
            .colony
            .designations
            .insert((x + 5, 5), Designation::Chop);
        let species = installed_or_bundled().plant_by_name("wild_root").unwrap();
        engine.resources.food.plants.insert(
            (x + 5, 6),
            PlantState {
                species,
                units_left: 5,
                next_regrow_day: u32::MAX,
            },
        );
    }
    engine.resources.colony.touch(true);
    engine
}
fn order(engine: &mut SimEngine, days: u8, min_workers: u8) -> u64 {
    let id = engine.resources.chieftain.next_order;
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::OrderFoodStock { days, min_workers }
        )
        .accepted
    );
    id
}
fn assign(engine: &mut SimEngine) {
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    invariants::check(&engine.world, &engine.resources).unwrap();
}
fn harvesters(engine: &SimEngine) -> usize {
    engine
        .world
        .query::<&Job>()
        .iter()
        .filter(|(_, job)| matches!(job.kind, JobKind::Harvest { .. }))
        .count()
}
#[test]
fn food_minimum_claims_only_floor_before_other_work_in_same_tick() {
    let mut engine = fixture();
    let id = order(&mut engine, 6, 2);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
    assert_eq!(
        engine
            .world
            .query::<&Job>()
            .iter()
            .filter(|(_, job)| matches!(job.kind, JobKind::Chop { .. }))
            .count(),
        2
    );
    assert_eq!(
        engine
            .resources
            .chieftain
            .decisions
            .keys()
            .filter(|(order, _)| *order == id)
            .count(),
        2
    );
    engine.resources.current_tick += 1;
    assign(&mut engine);
    assert_eq!(
        harvesters(&engine),
        2,
        "existing jobs count toward the floor"
    );
}
#[test]
fn no_food_order_preserves_existing_assignment() {
    let mut engine = fixture();
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 0);
    assert_eq!(engine.world.query::<&Job>().iter().count(), 4);
    assert!(engine.resources.chieftain.decisions.is_empty());
}
#[test]
fn enough_physical_food_stops_forced_assignment_even_with_minimum() {
    let mut engine = fixture();
    order(&mut engine, 6, 4);
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::AddStockpile {
                x0: 2,
                y0: 3,
                x1: 3,
                y1: 3
            }
        )
        .accepted
    );
    for tile in [(2, 3), (3, 3)] {
        sim_systems::runtime::food::items::create_ground(
            &mut engine.resources,
            tile,
            ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
            40,
            0,
            sim_systems::runtime::food::items::FoodSource::Debug,
        )
        .unwrap();
    }
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 0);
    assert_eq!(engine.world.query::<&Job>().iter().count(), 4);
}
#[test]
fn food_minimum_respects_disabled_hauling_and_busy_people() {
    let mut engine = fixture();
    order(&mut engine, 6, 4);
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, a)| (a.id, entity))
        .collect();
    people.sort_unstable();
    let mut priorities = WorkPriorities::defaults(false);
    priorities.levels[WorkType::Haul.code() as usize] = 0;
    engine.world.insert_one(people[0].1, priorities).unwrap();
    engine
        .world
        .insert_one(
            people[1].1,
            sim_core::components::AgentState::Consuming {
                target: sim_core::components::TargetKind::Food,
            },
        )
        .unwrap();
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
    assert!(engine.world.get::<&Job>(people[1].1).is_err());
}

#[test]
fn zero_minimum_still_prioritizes_food_at_normal_economy_priority() {
    let mut engine = fixture();
    engine.resources.rules.colony.as_mut().unwrap().economy =
        sim_core::rules::ColonyRule::M2.economy;
    engine.resources.rules.society.firewood = None;
    order(&mut engine, 6, 0);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 4);
}

#[test]
fn minimum_is_not_a_cap_when_other_work_is_unavailable() {
    let mut engine = fixture();
    engine.resources.colony.designations.clear();
    engine.resources.colony.touch(false);
    order(&mut engine, 6, 1);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 4);
}

fn stock(engine: &mut SimEngine, count: u16, born: u32) {
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::AddStockpile {
                x0: 2,
                y0: 3,
                x1: 3,
                y1: 3
            }
        )
        .accepted
    );
    sim_systems::runtime::food::items::create_ground(
        &mut engine.resources,
        (2, 3),
        ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        count,
        born,
        sim_systems::runtime::food::items::FoodSource::Debug,
    )
    .unwrap();
}

#[test]
fn requested_days_change_assignment_without_storage_capacity_clamp() {
    for (days, expected) in [(2, 0), (6, 2)] {
        let mut engine = fixture();
        stock(&mut engine, 30, 0);
        order(&mut engine, days, 2);
        assign(&mut engine);
        assert_eq!(harvesters(&engine), expected, "requested {days} days");
    }
}

#[test]
fn expired_before_target_food_does_not_satisfy_target() {
    let mut engine = fixture();
    stock(&mut engine, 100, 0);
    engine.resources.current_tick = 8 * engine.resources.ticks_per_day;
    order(&mut engine, 6, 2);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
}

#[test]
fn explicit_zone_keeps_ownership_and_personal_unmarked_plants_remain_unowned() {
    let mut engine = fixture();
    let target = (6, 6);
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::OrderWorkZone {
                resource: ItemKind::from_name("roots").unwrap(),
                min: target,
                max: target,
                workers: 1,
                days: 1,
                return_when: sim_core::colony::chieftain::ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    let food = order(&mut engine, 6, 2);
    assert_eq!(
        sim_systems::runtime::jobs::player_orders::order_for(
            &engine.resources,
            JobKind::Harvest { plant: target }
        ),
        Some(0)
    );
    assert_eq!(
        sim_systems::runtime::jobs::player_orders::order_for(
            &engine.resources,
            JobKind::Harvest { plant: (7, 6) }
        ),
        None
    );
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
    assert!(engine
        .resources
        .chieftain
        .decisions
        .keys()
        .any(|(id, _)| *id == food));
}

#[test]
fn petitions_keep_reservations_free_and_designation_backlog_bounded() {
    let mut engine = fixture();
    engine.resources.colony.designations.clear();
    let people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, _)| entity)
        .collect();
    for entity in people {
        engine
            .world
            .insert_one(
                entity,
                sim_core::colony::people::Mood {
                    value: 0,
                    ..Default::default()
                },
            )
            .unwrap();
    }
    let id = order(&mut engine, 6, 4);
    for tick in 0..4 {
        engine.resources.current_tick = tick;
        assign(&mut engine);
        assert_eq!(harvesters(&engine), 0);
        assert!(engine.resources.colony.reservations.is_empty());
        assert_eq!(engine.resources.colony.designations.len(), 4);
    }
    assert_eq!(
        engine
            .resources
            .chieftain
            .decisions
            .keys()
            .filter(|(order, _)| *order == id)
            .count(),
        4
    );
}

#[test]
fn capped_zone_marks_do_not_hide_other_available_food() {
    let mut engine = fixture();
    let species = installed_or_bundled().plant_by_name("wild_root").unwrap();
    for x in 6..10 {
        engine.resources.food.plants.insert(
            (x, 7),
            PlantState {
                species,
                units_left: 5,
                next_regrow_day: u32::MAX,
            },
        );
    }
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::OrderWorkZone {
                resource: ItemKind::from_name("roots").unwrap(),
                min: (6, 6),
                max: (9, 6),
                workers: 1,
                days: 1,
                return_when: sim_core::colony::chieftain::ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    order(&mut engine, 6, 4);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 4);
    assert_eq!(
        engine
            .world
            .query::<&Job>()
            .iter()
            .filter(
                |(_, job)| sim_systems::runtime::jobs::player_orders::order_for(
                    &engine.resources,
                    job.kind
                ) == Some(0)
            )
            .count(),
        1
    );
}

#[test]
fn live_food_command_replay_and_save_resume_remain_identical() {
    use sim_systems::{commands::submit, save};
    let mut original = sim_test::colony_engine(0);
    let mut replay = sim_test::colony_engine(0);
    assert!(
        submit(
            &mut original,
            Command::OrderFoodStock {
                days: 12,
                min_workers: 4
            }
        )
        .accepted
    );
    for record in &original.resources.colony.command_log {
        assert_eq!(submit(&mut replay, record.command.clone()), record.result);
    }
    for _ in 0..240 {
        original.tick();
        replay.tick();
    }
    assert!(
        !original.resources.chieftain.decisions.is_empty(),
        "real assignment must have evaluated food will"
    );
    let bytes = save::save(&mut original).unwrap();
    assert_eq!(bytes, save::save(&mut replay).unwrap());
    let mut restored = save::load(&bytes).unwrap();
    for _ in 0..120 {
        original.tick();
        restored.tick();
    }
    assert_eq!(
        save::save(&mut original).unwrap(),
        save::save(&mut restored).unwrap()
    );
}

#[test]
fn distant_worker_gets_local_food_despite_many_marks_near_other_worker() {
    let mut engine = fixture();
    engine
        .resources
        .rules
        .colony
        .as_mut()
        .unwrap()
        .job_scan_radius = 4;
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, a)| (a.id, entity))
        .collect();
    people.sort_unstable();
    for (_, entity) in &people[2..] {
        engine.world.despawn(*entity).unwrap();
    }
    engine
        .world
        .insert_one(people[0].1, sim_core::components::Position::new(6, 6))
        .unwrap();
    engine
        .world
        .insert_one(people[1].1, sim_core::components::Position::new(14, 6))
        .unwrap();
    let species = installed_or_bundled().plant_by_name("wild_root").unwrap();
    engine.resources.food.plants.insert(
        (14, 7),
        PlantState {
            species,
            units_left: 5,
            next_regrow_day: u32::MAX,
        },
    );
    for x in 6..10 {
        engine
            .resources
            .colony
            .designations
            .insert((x, 6), Designation::Harvest);
    }
    engine.resources.colony.touch(false);
    order(&mut engine, 6, 2);
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
    assert_eq!(
        engine.world.get::<&Job>(people[1].1).unwrap().kind,
        JobKind::Harvest { plant: (14, 7) }
    );
}

#[test]
fn replacement_food_order_refreshes_existing_workers_under_new_order() {
    let mut engine = fixture();
    let old = order(&mut engine, 6, 2);
    assign(&mut engine);
    let new = order(&mut engine, 8, 2);
    engine.resources.current_tick = 1;
    assign(&mut engine);
    assert_eq!(harvesters(&engine), 2);
    assert!(!engine.resources.chieftain.orders.contains_key(&old));
    assert!(engine
        .resources
        .chieftain
        .decisions
        .keys()
        .all(|(id, _)| *id == new));
    assert_eq!(engine.resources.chieftain.decisions.len(), 2);
}
