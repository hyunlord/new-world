//! Real assignment passes enforce player caps, priorities, decisions and expedition returns.
mod colony_support;
use colony_support::*;
use sim_core::colony::building_site::{
    BuildCause, BuildingPiece, BuildingSite, BuildingStatus, PiecePhase,
};
use sim_core::colony::chieftain::{OrderKind, ReturnCondition};
use sim_core::colony::obedience::Band;
use sim_core::colony::wildlife::{Animal, AnimalKind, AnimalState};
use sim_core::colony::{BlueprintKind, Command, Designation, ItemKind, Job, JobKind};
use sim_core::components::{Agent, Sleep, Temperament};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::runtime::jobs::{invariants, JobAssignSystem};

fn assign(engine: &mut SimEngine, tick: u64) {
    engine.resources.current_tick = tick;
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    invariants::check(&engine.world, &engine.resources).unwrap();
}

fn zone(
    engine: &mut SimEngine,
    tiles: Vec<(u32, u32)>,
    workers: u8,
    until: u64,
    return_when: ReturnCondition,
) -> u64 {
    for &tile in &tiles {
        plant(engine, tile, 4);
        engine
            .resources
            .colony
            .designations
            .insert(tile, Designation::Chop);
    }
    engine.resources.colony.touch(true);
    engine
        .resources
        .chieftain
        .record(
            OrderKind::WorkZone {
                resource: ItemKind::Log,
                min: (0, 0),
                max: (29, 29),
                tiles,
                workers,
                days: 1,
                until,
                return_when,
            },
            0,
        )
        .unwrap()
}

fn rested_worker(engine: &mut SimEngine, x: u32, y: u32) -> hecs::Entity {
    let entity = worker(engine, x, y);
    engine
        .world
        .insert_one(entity, Sleep::new(0.0, 0.0))
        .unwrap();
    entity
}

#[test]
fn zone_cap_counts_pending_jobs_and_allows_other_orders() {
    let mut engine = job_world(30, 30);
    for x in 1..=4 {
        rested_worker(&mut engine, x, 1);
    }
    let first = zone(
        &mut engine,
        vec![(8, 8), (9, 8), (10, 8)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    let second = zone(
        &mut engine,
        vec![(15, 8), (16, 8), (17, 8)],
        2,
        1000,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 0);
    let counts = || {
        let mut counts = std::collections::BTreeMap::new();
        for (_, job) in engine.world.query::<&Job>().iter() {
            let id =
                sim_systems::runtime::jobs::player_orders::order_for(&engine.resources, job.kind)
                    .unwrap();
            *counts.entry(id).or_insert(0) += 1;
        }
        counts
    };
    assert_eq!(
        counts(),
        std::collections::BTreeMap::from([(first, 1), (second, 2)])
    );
    assign(&mut engine, 1);
    assert_eq!(engine.world.query::<&Job>().iter().count(), 3);
}

#[test]
fn deadline_cancels_active_work_releases_reservations_and_only_owned_marks() {
    let mut engine = job_world(30, 30);
    rested_worker(&mut engine, 1, 1);
    let id = zone(
        &mut engine,
        vec![(8, 8), (9, 8)],
        1,
        10,
        ReturnCondition::DaysElapsed,
    );
    // Same rectangle, distinct explicitly owned tiles (the real command skips existing marks).
    let other = zone(
        &mut engine,
        vec![(10, 8)],
        1,
        20,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 0);
    assert!(engine
        .world
        .query::<&Job>()
        .iter()
        .any(|(_, j)| j.kind == JobKind::Chop { tree: (8, 8) }));
    assign(&mut engine, 10);
    assert!(!engine.resources.chieftain.orders.contains_key(&id));
    assert!(engine.resources.chieftain.orders.contains_key(&other));
    assert!(!engine.resources.colony.designations.contains_key(&(8, 8)));
    assert!(!engine.resources.colony.designations.contains_key(&(9, 8)));
    assert!(engine.resources.colony.designations.contains_key(&(10, 8)));
    assert!(engine
        .resources
        .colony
        .reservations
        .keys()
        .all(|k| *k != sim_core::colony::ReserveKey::Tree((8, 8))));
    assert!(engine
        .resources
        .chieftain
        .decisions
        .keys()
        .all(|(order, _)| *order != id));
}

#[test]
fn stock_return_uses_physical_inventory_and_stops_before_more_work() {
    let mut engine = job_world(30, 30);
    rested_worker(&mut engine, 1, 1);
    let id = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        1000,
        ReturnCondition::StockReached(4),
    );
    assign(&mut engine, 0);
    assert_eq!(engine.world.query::<&Job>().iter().count(), 1);
    drop_logs(&mut engine, (2, 2), 4);
    assign(&mut engine, 1);
    assert!(!engine.resources.chieftain.orders.contains_key(&id));
    assert!(engine
        .world
        .query::<&Job>()
        .iter()
        .all(|(_, j)| !matches!(j.kind, JobKind::Chop { .. })));
    assert_eq!(ground_logs(&engine), 4);
    assert!(engine.resources.colony.trees.contains_key(&(8, 8)));
}

#[test]
fn dangerous_feasible_assignment_petitions_without_reserving_or_counting_a_job() {
    let mut engine = job_world(30, 30);
    engine.resources.rules.colony.as_mut().unwrap().wildlife =
        sim_core::rules::WorldRules::colony(0)
            .colony
            .unwrap()
            .wildlife;
    let person = rested_worker(&mut engine, 1, 1);
    engine
        .world
        .insert_one(person, Temperament::from_axes([500, 1000, 500, 500]))
        .unwrap();
    let id = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Hunt,
            pos: (8, 8),
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
    assign(&mut engine, 0);
    let agent = engine.world.get::<&Agent>(person).unwrap().id;
    assert_eq!(
        engine.resources.chieftain.decisions[&(id, agent)]
            .evaluation()
            .band,
        Band::Petition
    );
    assert!(engine.world.get::<&Job>(person).is_err());
    assert!(engine.resources.colony.reservations.is_empty());
    assert_eq!(engine.resources.colony.tallies.jobs_taken, 0);
    engine.resources.colony.wildlife.animals.clear();
    assign(&mut engine, 1);
    assert!(engine.world.get::<&Job>(person).is_ok());
    assert_eq!(
        engine.resources.chieftain.decisions[&(id, agent)]
            .evaluation()
            .band,
        Band::Accept
    );
}

fn building(engine: &mut SimEngine, tile: (u32, u32), priority: u8) -> u64 {
    assert!(
        sim_systems::commands::apply_command(
            &mut engine.world,
            &mut engine.resources,
            Command::PlaceBlueprint {
                kind: BlueprintKind::Hut,
                x: tile.0,
                y: tile.1,
            }
        )
        .accepted
    );
    let id = engine.resources.colony.buildings.next_site_id;
    engine.resources.colony.buildings.next_site_id += 1;
    let piece = engine.resources.colony.buildings.next_piece_id;
    engine.resources.colony.buildings.next_piece_id += 1;
    // A real physical hut with controlled template provenance isolates priority/cap from placement.
    engine.resources.colony.buildings.sites.insert(
        id,
        BuildingSite {
            id,
            template: "fixture_hut".into(),
            station: None,
            anchor: tile,
            rotation: 0,
            footprint: (3, 3),
            pieces: vec![BuildingPiece {
                id: piece,
                kind: BlueprintKind::Hut,
                tile,
                size: (3, 3),
                phase: PiecePhase::Active,
            }],
            cause: BuildCause::Command,
            source_record: 0,
            placed_tick: 0,
            status: BuildingStatus::Building,
            completion_entry: None,
        },
    );
    engine
        .resources
        .chieftain
        .record(
            OrderKind::Build {
                site: id,
                priority,
                max_workers: 1,
            },
            0,
        )
        .unwrap()
}

#[test]
fn build_priority_precedes_distance_and_cap_includes_material_delivery() {
    let mut engine = job_world(30, 30);
    for x in 1..=3 {
        rested_worker(&mut engine, x, 1);
    }
    let low = building(&mut engine, (7, 7), 3);
    let high = building(&mut engine, (15, 7), 1);
    drop_logs(&mut engine, (3, 3), 5);
    drop_logs(&mut engine, (4, 3), 5);
    drop_logs(&mut engine, (5, 3), 5);
    engine.resources.colony.touch(false);
    assign(&mut engine, 0);
    let mut jobs: Vec<_> = engine
        .world
        .query::<(&Agent, &Job)>()
        .iter()
        .map(|(_, (a, j))| {
            (
                a.id,
                sim_systems::runtime::jobs::player_orders::order_for(&engine.resources, j.kind)
                    .unwrap(),
                j.kind,
            )
        })
        .collect();
    jobs.sort_by_key(|row| row.0);
    assert_eq!(
        jobs.len(),
        2,
        "one worker per order, including same-pass deliveries"
    );
    assert_eq!((jobs[0].1, jobs[1].1), (high, low));
    assert!(jobs
        .iter()
        .all(|row| matches!(row.2, JobKind::Deliver { .. })));
}

#[test]
fn expired_order_preserves_replaced_marks_and_newer_overlapping_ownership() {
    let mut engine = job_world(30, 30);
    rested_worker(&mut engine, 1, 1);
    let old = zone(
        &mut engine,
        vec![(8, 8), (9, 8)],
        1,
        10,
        ReturnCondition::DaysElapsed,
    );
    // Cancellation/re-designation may create a newer owner while old metadata remains.
    let new = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        20,
        ReturnCondition::DaysElapsed,
    );
    engine
        .resources
        .colony
        .designations
        .insert((9, 8), Designation::Dig);
    assign(&mut engine, 0);
    let kind = engine.world.query::<&Job>().iter().next().unwrap().1.kind;
    assert_eq!(
        sim_systems::runtime::jobs::player_orders::order_for(&engine.resources, kind),
        Some(new)
    );
    assign(&mut engine, 10);
    assert!(!engine.resources.chieftain.orders.contains_key(&old));
    assert!(engine
        .world
        .query::<&Job>()
        .iter()
        .any(|(_, job)| job.kind == kind));
    assert_eq!(
        engine.resources.colony.designations.get(&(9, 8)),
        Some(&Designation::Dig)
    );
    assert_eq!(
        engine.resources.colony.designations.get(&(8, 8)),
        Some(&Designation::Chop)
    );
}

#[test]
fn actual_hut_construction_uses_will_speed_and_blocks_unassigned_bystanders() {
    use sim_core::components::{AgentState, ConstructionSite, TargetKind};
    use sim_systems::runtime::construction::ConstructionSystem;
    fn progress(ordered: bool, bystander: bool) -> u32 {
        let mut engine = job_world(30, 30);
        let worker = rested_worker(&mut engine, 8, 8);
        let order = building(&mut engine, (7, 7), 1);
        if !ordered {
            engine.resources.chieftain.orders.remove(&order);
        }
        drop_logs(&mut engine, (6, 6), 12);
        engine.resources.colony.touch(false);
        let site = sim_systems::runtime::jobs::items::colony_sites(&engine.world)[&(8, 8)].entity;
        engine
            .world
            .get::<&mut ConstructionSite>(site)
            .unwrap()
            .blueprint
            .required_progress = 10_000;
        for _ in 0..1000 {
            if matches!(
                engine.world.get::<&AgentState>(worker).map(|s| *s),
                Ok(AgentState::Consuming {
                    target: TargetKind::ConstructionSite
                })
            ) {
                break;
            }
            tick_checked(&mut engine);
        }
        assert!(matches!(
            engine.world.get::<&AgentState>(worker).map(|s| *s),
            Ok(AgentState::Consuming {
                target: TargetKind::ConstructionSite
            })
        ));
        assert!(matches!(
            engine.world.get::<&Job>(worker).unwrap().kind,
            JobKind::Build { .. }
        ));
        if bystander {
            let extra = rested_worker(&mut engine, 8, 8);
            engine
                .world
                .insert_one(
                    extra,
                    AgentState::Consuming {
                        target: TargetKind::ConstructionSite,
                    },
                )
                .unwrap();
        }
        let before = engine
            .world
            .get::<&ConstructionSite>(site)
            .unwrap()
            .progress;
        let start = engine.resources.current_tick;
        for tick in start + 1..=start + 100 {
            engine.resources.current_tick = tick;
            ConstructionSystem::new().tick(&mut engine.world, &mut engine.resources);
        }
        let after = engine
            .world
            .get::<&ConstructionSite>(site)
            .unwrap()
            .progress;
        after - before
    }
    assert_eq!(progress(false, false), 100);
    let owned = progress(true, false);
    assert!(
        owned > 100,
        "accepted will must accelerate physical hut progress: {owned}"
    );
    assert_eq!(
        progress(true, true),
        owned,
        "non-job bystanders cannot bypass order cap/will"
    );
}

#[test]
fn harvest_picker_skips_full_zone_and_assigns_second_zone() {
    use sim_core::colony::{content::installed_or_bundled, food::PlantState};
    let mut engine = job_world(30, 30);
    for x in 1..=3 {
        rested_worker(&mut engine, x, 1);
    }
    let species = installed_or_bundled().plant_by_name("wild_root").unwrap();
    let resource = installed_or_bundled().plant(species).unwrap().yield_item;
    let mut orders = Vec::new();
    for tiles in [vec![(8, 8), (9, 8)], vec![(15, 8), (16, 8)]] {
        for &tile in &tiles {
            engine.resources.food.plants.insert(
                tile,
                PlantState {
                    species,
                    units_left: 5,
                    next_regrow_day: u32::MAX,
                },
            );
            engine
                .resources
                .colony
                .designations
                .insert(tile, Designation::Harvest);
        }
        orders.push(
            engine
                .resources
                .chieftain
                .record(
                    OrderKind::WorkZone {
                        resource,
                        min: (0, 0),
                        max: (29, 29),
                        tiles,
                        workers: 1,
                        days: 1,
                        until: 1000,
                        return_when: ReturnCondition::DaysElapsed,
                    },
                    0,
                )
                .unwrap(),
        );
    }
    engine.resources.colony.touch(false);
    assign(&mut engine, 0);
    let owned: std::collections::BTreeSet<_> = engine
        .world
        .query::<&Job>()
        .iter()
        .map(|(_, job)| {
            assert!(matches!(job.kind, JobKind::Harvest { .. }));
            sim_systems::runtime::jobs::player_orders::order_for(&engine.resources, job.kind)
                .unwrap()
        })
        .collect();
    assert_eq!(owned, orders.into_iter().collect());
    assert_eq!(engine.world.query::<&Job>().iter().count(), 2);
}

#[test]
fn active_acceptance_refreshes_at_hold_expiry_and_releases_petitioned_work() {
    use sim_core::colony::people::Mood;
    let mut engine = job_world(30, 30);
    let person = rested_worker(&mut engine, 1, 1);
    let order = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 0);
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    let held = engine.resources.chieftain.decisions[&(order, id)].clone();
    assert_eq!(held.evaluation().band, Band::Accept);
    // Ordinary fatigue/mood fluctuations cannot break the accepted commitment early.
    engine.world.get::<&mut Sleep>(person).unwrap().fatigue = 100.0;
    engine
        .world
        .insert_one(
            person,
            Mood {
                value: 0,
                ..Mood::default()
            },
        )
        .unwrap();
    assign(&mut engine, held.held_until() - 1);
    assert_eq!(engine.resources.chieftain.decisions[&(order, id)], held);
    assert!(engine.world.get::<&Job>(person).is_ok());
    assign(&mut engine, held.held_until());
    assert_eq!(
        engine.resources.chieftain.decisions[&(order, id)]
            .evaluation()
            .band,
        Band::Refuse
    );
    assert!(engine.world.get::<&Job>(person).is_err());
    assert!(engine.resources.colony.reservations.is_empty());
    assert!(engine.resources.colony.trees.contains_key(&(8, 8)));
    // Actual recovery, not a counterfactual score, permits the next ordinary offer.
    engine.world.get::<&mut Sleep>(person).unwrap().fatigue = 0.0;
    engine.world.insert_one(person, Mood::default()).unwrap();
    assign(&mut engine, held.held_until() + 1);
    assert_eq!(
        engine.resources.chieftain.decisions[&(order, id)]
            .evaluation()
            .band,
        Band::Accept
    );
    assert!(engine.world.get::<&Job>(person).is_ok());
}

#[test]
fn active_delay_refresh_retains_deadline_and_save_continuation() {
    let mut engine = job_world(30, 30);
    let person = rested_worker(&mut engine, 1, 1);
    let order = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        2000,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 3);
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    engine.world.get::<&mut Sleep>(person).unwrap().fatigue = 60.0;
    assign(&mut engine, 103);
    let held = engine.resources.chieftain.decisions[&(order, id)].clone();
    assert_eq!(held.evaluation().band, Band::Delay);
    assert!(held.ready_at() > 103);
    assert!(engine.world.get::<&Job>(person).is_err());
    assign(&mut engine, held.ready_at());
    assert!(engine.world.get::<&Job>(person).is_ok());
    let bytes = sim_systems::save::save(&mut engine).unwrap();
    let mut restored = sim_systems::save::load_with(&bytes, |e| {
        e.register_system(Box::new(
            sim_systems::runtime::agent::AgentMovementSystem::new(),
        ));
        e.register_system(Box::new(JobAssignSystem::new()));
        e.register_system(Box::new(sim_systems::runtime::jobs::JobExecuteSystem::new()));
        e.register_system(Box::new(
            sim_systems::runtime::construction::ConstructionSystem::new(),
        ));
    })
    .unwrap();
    for e in [&mut engine, &mut restored] {
        let person = e
            .world
            .query::<&Agent>()
            .iter()
            .find(|(_, a)| a.id == id)
            .unwrap()
            .0;
        e.world.get::<&mut Sleep>(person).unwrap().fatigue = 61.0;
        let review = (held.ready_at() - 103).div_ceil(10) * 10 + 103;
        assign(e, review);
        assert_eq!(
            e.resources.chieftain.decisions[&(order, id)].ready_at(),
            held.ready_at()
        );
        assert!(e.world.get::<&Job>(person).is_ok());
        assert_ne!(
            e.resources.chieftain.decisions[&(order, id)]
                .evaluation()
                .score,
            held.evaluation().score
        );
    }
    assert_eq!(engine.resources.chieftain, restored.resources.chieftain);
    assert_eq!(
        engine.resources.colony.reservations,
        restored.resources.colony.reservations
    );
    assert_eq!(
        sim_systems::save::save(&mut engine).unwrap(),
        sim_systems::save::save(&mut restored).unwrap()
    );
}

fn delivery_danger(at_destination: bool) {
    use sim_core::colony::JobStage;
    let mut engine = job_world(30, 30);
    let person = rested_worker(&mut engine, 2, 2);
    engine
        .world
        .insert_one(person, Temperament::from_axes([500, 1000, 500, 500]))
        .unwrap();
    let order = building(&mut engine, (26, 26), 1);
    drop_logs(&mut engine, (3, 3), 12);
    engine.resources.colony.touch(false);
    run_until(&mut engine, 100, |e| {
        job_of(e, person).is_some_and(|job| job.stage == JobStage::ToDest)
    });
    let job = job_of(&engine, person).unwrap();
    assert_eq!(job.stage, JobStage::ToDest);
    assert!(carry_of(&engine, person).is_some());
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    let review = engine.resources.chieftain.decisions[&(order, id)].held_until();
    engine.resources.rules.colony.as_mut().unwrap().wildlife =
        sim_core::rules::WorldRules::colony(0)
            .colony
            .unwrap()
            .wildlife;
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Hunt,
            pos: if at_destination { (29, 29) } else { (0, 0) },
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
    let model = sim_core::colony::obedience::Model::authored().unwrap();
    assert_eq!(
        sim_systems::runtime::jobs::obedience::site_risk(
            &engine.resources,
            &model,
            job.kind.source()
        ),
        if at_destination { 0 } else { 1000 }
    );
    assert_eq!(
        sim_systems::runtime::jobs::obedience::site_risk(
            &engine.resources,
            &model,
            job.kind.dest().unwrap()
        ),
        if at_destination { 1000 } else { 0 }
    );
    assign(&mut engine, review);
    if !at_destination {
        assert_eq!(
            engine.resources.chieftain.decisions[&(order, id)]
                .evaluation()
                .band,
            Band::Accept
        );
        assert_eq!(job_of(&engine, person).unwrap().stage, JobStage::ToDest);
        assert_eq!(
            ground_logs(&engine) + u64::from(carry_of(&engine, person).unwrap().count),
            12
        );
        return;
    }
    assert_eq!(
        engine.resources.chieftain.decisions[&(order, id)]
            .evaluation()
            .band,
        Band::Petition
    );
    assert!(job_of(&engine, person).is_none());
    assert!(carry_of(&engine, person).is_none());
    assert_eq!(ground_logs(&engine), 12);
    assert!(engine.resources.colony.reservations.is_empty());
}

#[test]
fn active_delivery_reviews_destination_danger_and_conserves_cancelled_cargo() {
    delivery_danger(true);
}

#[test]
fn active_delivery_ignores_danger_at_abandoned_source() {
    delivery_danger(false);
}

#[test]
fn active_review_does_not_overwrite_an_interrupted_job_state() {
    use sim_core::components::{AgentState, TargetKind};
    let mut engine = job_world(30, 30);
    let person = rested_worker(&mut engine, 1, 1);
    let order = zone(
        &mut engine,
        vec![(8, 8)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 0);
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    let held = engine.resources.chieftain.decisions[&(order, id)].clone();
    let state = AgentState::Consuming {
        target: TargetKind::Sleep,
    };
    engine.world.insert_one(person, state).unwrap();
    engine.world.get::<&mut Sleep>(person).unwrap().fatigue = 100.0;
    assign(&mut engine, held.held_until());
    assert_eq!(*engine.world.get::<&AgentState>(person).unwrap(), state);
    assert_eq!(engine.resources.chieftain.decisions[&(order, id)], held);
    // The ordinary execution path owns interruption cleanup and retains the need action.
    sim_systems::runtime::jobs::JobExecuteSystem::new()
        .tick(&mut engine.world, &mut engine.resources);
    assert!(job_of(&engine, person).is_none());
    assert!(engine.resources.colony.reservations.is_empty());
    assert_eq!(*engine.world.get::<&AgentState>(person).unwrap(), state);
}
