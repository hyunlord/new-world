//! Real assignment passes enforce player caps, priorities, decisions and expedition returns.
mod colony_support;
use colony_support::*;
use sim_core::colony::building_site::{
    BuildCause, BuildingPiece, BuildingSite, BuildingStatus, PiecePhase,
};
use sim_core::colony::chieftain::{OrderKind, ReturnCondition};
use sim_core::colony::obedience::{Band, Term};
use sim_core::colony::wildlife::{Animal, AnimalKind, AnimalState};
use sim_core::colony::{
    people::Mood, BlueprintKind, Command, Designation, ItemKind, Job, JobKind, Skills,
    WorkPriorities, WorkType,
};
use sim_core::components::{Agent, AgentState, Child, Hunger, Sleep, Temperament, Thirst};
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
    // A held petition alone never proves expedition participation.
    let bytes = sim_systems::save::save(&mut engine).unwrap();
    let mut unassigned = load_job_fixture(&bytes);
    unassigned
        .resources
        .building_kinds
        .insert((20, 20), sim_core::components::BuildingKind::Hearth);
    assign(&mut unassigned, 1000);
    assert!(unassigned
        .world
        .query::<&sim_core::colony::chieftain::OrderReturn>()
        .iter()
        .next()
        .is_none());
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

#[test]
fn thirty_founders_receive_real_held_decisions_for_the_same_dangerous_order() {
    let seed = 100;
    let mut config = sim_systems::worldgen::WorldGenConfig::colony(seed);
    config.starting_agents = 30;
    config.colony.as_mut().unwrap().min_adults = 30;
    let mut engine =
        sim_systems::worldgen::build_world_with(&config, sim_core::rules::WorldRules::colony(seed));
    let mut residents: Vec<_> = engine
        .world
        .query::<(&Agent, &Temperament)>()
        .iter()
        .map(|(entity, (agent, temperament))| (agent.id, entity, temperament.ha))
        .collect();
    residents.sort_unstable_by_key(|row| row.0);
    assert_eq!(residents.len(), 30);
    let camp = sim_systems::worldgen::colony::hearth(&engine.resources).unwrap();
    let tile = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .filter(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .min_by_key(|tile| (tile.0.abs_diff(camp.0).max(tile.1.abs_diff(camp.1)), *tile))
        .unwrap();
    // Controlled comparison: generated fear stays intact; founders are awake,
    // fed, neutral and untrained so differing bands isolate the existing trait.
    // No decision is injected: normal assignment owns every held row.
    for &(_, entity, _) in &residents {
        assert!(engine.world.get::<&Child>(entity).is_err());
        engine.world.get::<&mut Hunger>(entity).unwrap().value = 0.0;
        engine.world.get::<&mut Thirst>(entity).unwrap().value = 0.0;
        engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 0.0;
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        priorities.levels[usize::from(WorkType::Chop.code())] = 1;
        engine
            .world
            .insert(
                entity,
                (
                    AgentState::Idle,
                    Skills::default(),
                    Mood::default(),
                    priorities,
                ),
            )
            .unwrap();
    }
    engine.resources.colony.wildlife.animals.clear();
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Hunt,
            pos: tile,
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
    let command = Command::OrderWorkZone {
        resource: ItemKind::Log,
        min: tile,
        max: tile,
        workers: 3,
        days: 2,
        return_when: ReturnCondition::DaysElapsed,
    };
    assert!(sim_systems::commands::submit(&mut engine, command.clone()).accepted);
    assert!(engine
        .resources
        .colony
        .command_log
        .iter()
        .any(|entry| entry.command == command && entry.result.accepted));
    assign(&mut engine, 0);
    assert_eq!(engine.resources.chieftain.decisions.len(), 30);
    assert_eq!(engine.world.query::<&Job>().iter().count(), 0);
    assert!(engine.resources.colony.reservations.is_empty());
    let mut table = String::from("order\tagent\tfear_permille\trisk_permille\tfatigue_permille\tdiscontent_permille\tscore_milli\tband\n");
    let mut rows = Vec::new();
    for &(agent, _, fear) in &residents {
        let held = &engine.resources.chieftain.decisions[&(0, agent)];
        let inputs = held.inputs();
        let evaluation = held.evaluation();
        assert_eq!(inputs.get(Term::Fear), fear);
        assert_eq!(inputs.get(Term::Risk), 1000);
        assert_eq!(inputs.get(Term::Fatigue), 0);
        assert_eq!(inputs.get(Term::Discontent), 0);
        // 50 + 20*0.5 + 15*0.5 + 10*0.5 - 30*(0.5 + fear).
        assert_eq!(evaluation.score, 57_500 - 30 * i32::from(fear));
        assert!(matches!(evaluation.band, Band::Delay | Band::Petition));
        table.push_str(&format!(
            "0\t{agent}\t{fear}\t1000\t0\t0\t{}\t{:?}\n",
            evaluation.score, evaluation.band
        ));
        rows.push(
            serde_json::json!({"order": 0, "agent": agent, "fear_permille": fear,
            "inputs": inputs, "evaluation": evaluation, "held": held, "has_job": false}),
        );
    }
    let low = residents.iter().min_by_key(|row| row.2).unwrap();
    let high = residents.iter().max_by_key(|row| row.2).unwrap();
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, low.0)]
            .evaluation()
            .band,
        Band::Delay
    );
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, high.0)]
            .evaluation()
            .band,
        Band::Petition
    );
    let saved = sim_systems::save::save(&mut engine).unwrap();
    let mut loaded = sim_systems::save::load(&saved).unwrap();
    assert_eq!(saved, sim_systems::save::save(&mut loaded).unwrap());
    assert_eq!(
        loaded.resources.chieftain.decisions,
        engine.resources.chieftain.decisions
    );
    // D-M2-3 diagnostic only: the same cohort and nearby target without predators.
    // Isolate each candidate so a one-tree reservation cannot censor later people.
    if let Ok(out) = std::env::var("M2_SAFE_DECISIONS_OUT") {
        let mut safe_rows = Vec::new();
        let mut distribution = std::collections::BTreeMap::<String, usize>::new();
        for &(agent, _, fear) in &residents {
            let mut safe = sim_systems::save::load(&saved).unwrap();
            safe.resources.colony.wildlife.animals.clear();
            let mut people: Vec<_> = safe
                .world
                .query::<&Agent>()
                .iter()
                .map(|(entity, a)| (a.id, entity))
                .collect();
            people.sort_unstable_by_key(|row| row.0);
            for (id, entity) in people {
                let mut priorities = WorkPriorities::defaults(false);
                priorities.levels.fill(0);
                if id == agent {
                    priorities.levels[usize::from(WorkType::Chop.code())] = 1;
                }
                safe.world.insert_one(entity, priorities).unwrap();
            }
            assign(&mut safe, 0);
            let held = &safe.resources.chieftain.decisions[&(0, agent)];
            let band = format!("{:?}", held.evaluation().band);
            *distribution.entry(band.clone()).or_default() += 1;
            let has_job = safe
                .world
                .query::<(&Agent, &Job)>()
                .iter()
                .any(|(_, (a, _))| a.id == agent);
            let negative = Term::ALL.into_iter().zip(held.evaluation().contributions).filter(|(_, value)| *value < 0).min_by_key(|(_, value)| *value).map(|(term, value)| serde_json::json!({"term": format!("{term:?}"), "value_milli": value}));
            safe_rows.push(serde_json::json!({"agent": agent, "fear_permille": fear, "risk_permille": held.inputs().get(Term::Risk), "score_milli": held.evaluation().score, "band": band, "has_job": has_job, "dominant_negative": negative}));
        }
        let report = serde_json::json!({"seed": seed, "founders": 30, "tile": tile,
            "scope": "diagnostic only; same rested cohort and logged nearby order; predators removed (risk 0, not 0.1); one eligible candidate per cloned world avoids reservation censoring; not natural gameplay",
            "distribution": distribution, "rows": safe_rows});
        std::fs::write(
            std::path::Path::new(&out).join("thirty-safe.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
        println!("M2_SAFE_CALIBRATION {report}");
    }
    if let Ok(out) = std::env::var("M2_DECISIONS_OUT") {
        let out = std::path::Path::new(&out);
        std::fs::write(out.join("thirty-decisions.tsv"), &table).unwrap();
        std::fs::write(out.join("thirty-decisions.wsave"), saved).unwrap();
        std::fs::write(out.join("thirty-decisions.json"), serde_json::to_vec_pretty(&serde_json::json!({
            "scope": "controlled real JobAssignSystem admission, not natural population gameplay",
            "seed": seed, "founders": 30, "min_adults": 30, "tile": tile,
            "controls": "awake/fed/neutral/untrained; only Chop enabled; one Hunt predator; generated fear unchanged",
            "low_fear_agent": low.0, "high_fear_agent": high.0, "rows": rows
        })).unwrap()).unwrap();
    }
    println!(
        "M2_ACTUAL_W_TABLE seed={seed} founders=30 held=30 low={} high={}\n{table}",
        low.0, high.0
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

#[test]
fn expedition_retirement_preserves_survival_and_conserves_cargo() {
    use sim_core::colony::{Carry, ItemSpec};
    use sim_core::components::{SeekTarget, TargetKind};
    for (target, consuming, stock_return) in
        [TargetKind::Food, TargetKind::Water, TargetKind::Sleep]
            .into_iter()
            .flat_map(|target| {
                [false, true].into_iter().flat_map(move |consuming| {
                    [false, true].map(|stock| (target, consuming, stock))
                })
            })
    {
        let mut engine = job_world(30, 30);
        let person = rested_worker(&mut engine, 1, 1);
        let id = zone(
            &mut engine,
            vec![(8, 8)],
            1,
            10,
            if stock_return {
                ReturnCondition::StockReached(2)
            } else {
                ReturnCondition::DaysElapsed
            },
        );
        assign(&mut engine, 0);
        assert!(engine.world.get::<&Job>(person).is_ok());
        let state = if consuming {
            AgentState::Consuming { target }
        } else {
            AgentState::Seeking { target }
        };
        engine.resources.colony.item_ledger.create(ItemKind::Log, 2);
        engine
            .world
            .insert(
                person,
                (
                    state,
                    SeekTarget::new((3, 3)),
                    Carry::of(ItemSpec::raw(ItemKind::Log, None), 2),
                ),
            )
            .unwrap();
        assign(&mut engine, if stock_return { 1 } else { 10 });
        assert!(!engine.resources.chieftain.orders.contains_key(&id));
        assert!(engine.world.get::<&Job>(person).is_err());
        assert!(engine.resources.colony.reservations.is_empty());
        assert_eq!(*engine.world.get::<&AgentState>(person).unwrap(), state);
        assert_eq!(
            engine.world.get::<&SeekTarget>(person).unwrap().tile,
            (3, 3)
        );
        assert_eq!(
            ground_logs(&engine) + u64::from(carry_of(&engine, person).map_or(0, |c| c.count)),
            2
        );
    }
}

fn returning_worker(stock_return: bool) -> (SimEngine, hecs::Entity) {
    let mut engine = job_world(30, 30);
    engine
        .resources
        .building_kinds
        .insert((1, 1), sim_core::components::BuildingKind::Hearth);
    let person = rested_worker(&mut engine, 20, 20);
    zone(
        &mut engine,
        vec![(19, 19)],
        1,
        10,
        if stock_return {
            ReturnCondition::StockReached(2)
        } else {
            ReturnCondition::DaysElapsed
        },
    );
    assign(&mut engine, 0);
    assert!(job_of(&engine, person).is_some());
    if stock_return {
        drop_logs(&mut engine, (5, 5), 2);
    }
    (engine, person)
}

#[test]
fn expedition_return_walks_home_before_accepting_more_work() {
    for stock_return in [false, true] {
        let (mut engine, person) = returning_worker(stock_return);
        zone(
            &mut engine,
            vec![(25, 25)],
            1,
            1000,
            ReturnCondition::DaysElapsed,
        );
        assign(&mut engine, 10);
        assert!(
            job_of(&engine, person).is_none(),
            "return must precede the next job"
        );
        assert_eq!(
            tile_of(&engine, person),
            (20, 20),
            "retirement cannot teleport"
        );
        let returning = sim_bridge::ffi::chieftain::collect_chieftain(&engine);
        assert_eq!(returning.returns.len(), 1);
        assert_eq!(returning.returns[0].home, (1, 1));
        assert!(returning.returns[0].hold_reason.is_empty());
        assert!(!returning.orders.iter().any(|order| order.id == 0));
        let mut reached = false;
        for _ in 0..30 {
            let before = tile_of(&engine, person);
            tick_checked(&mut engine);
            let after = tile_of(&engine, person);
            assert!(before.0.abs_diff(after.0) <= 1 && before.1.abs_diff(after.1) <= 1);
            if after == (1, 1) {
                reached = true;
                break;
            }
            assert!(
                job_of(&engine, person).is_none(),
                "new job before physical return: {after:?}"
            );
        }
        assert!(reached, "expedition worker never reached camp");
        assert!(sim_bridge::ffi::chieftain::collect_chieftain(&engine)
            .returns
            .is_empty());
        assert!(
            job_of(&engine, person).is_some(),
            "ordinary work resumes at camp"
        );
    }
}

#[test]
fn expedition_return_resumes_after_survival_action() {
    use sim_core::components::{SeekTarget, TargetKind};
    for target in [TargetKind::Food, TargetKind::Water, TargetKind::Sleep] {
        let (mut engine, person) = returning_worker(false);
        let state = AgentState::Consuming { target };
        engine
            .world
            .insert(person, (state, SeekTarget::new((20, 20))))
            .unwrap();
        assign(&mut engine, 10);
        for _ in 0..3 {
            tick_checked(&mut engine);
        }
        assert_eq!(tile_of(&engine, person), (20, 20));
        assert_eq!(state_of(&engine, person), state);
        engine.world.insert_one(person, AgentState::Idle).unwrap();
        engine.world.remove_one::<SeekTarget>(person).unwrap();
        let mut reached = false;
        for _ in 0..30 {
            tick_checked(&mut engine);
            if tile_of(&engine, person) == (1, 1) {
                reached = true;
                break;
            }
        }
        assert!(reached, "return did not resume after {target:?}");
    }
}

#[test]
fn expedition_return_mid_walk_save_continues_byte_identically() {
    use sim_systems::runtime::agent::AgentMovementSystem;
    use sim_systems::runtime::construction::ConstructionSystem;
    use sim_systems::runtime::jobs::JobExecuteSystem;
    use sim_systems::save;
    let (mut engine, person) = returning_worker(false);
    assign(&mut engine, 10);
    tick_checked(&mut engine);
    assert_eq!(tile_of(&engine, person), (19, 19));
    let bytes = save::save(&mut engine).unwrap();
    let mut restored = save::load_with(&bytes, |e| {
        e.register_system(Box::new(AgentMovementSystem::new()));
        e.register_system(Box::new(JobAssignSystem::new()));
        e.register_system(Box::new(JobExecuteSystem::new()));
        e.register_system(Box::new(ConstructionSystem::new()));
    })
    .unwrap();
    assert_eq!(bytes, save::save(&mut restored).unwrap());
    let mut reached = false;
    for _ in 0..30 {
        tick_checked(&mut engine);
        tick_checked(&mut restored);
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut restored).unwrap()
        );
        if tile_of(&engine, person) == (1, 1) {
            reached = true;
            break;
        }
    }
    assert!(reached, "saved return did not reach camp");
}

#[test]
fn expedition_return_without_reachable_home_does_not_block_work() {
    for absent in [false, true] {
        let (mut engine, person) = returning_worker(false);
        if absent {
            engine.resources.building_kinds.clear();
        } else {
            for y in 0..30 {
                engine
                    .resources
                    .nav
                    .set_cost((10, y), sim_core::nav::IMPASSABLE);
            }
        }
        zone(
            &mut engine,
            vec![(25, 25)],
            1,
            1000,
            ReturnCondition::DaysElapsed,
        );
        assign(&mut engine, 10);
        assert!(
            job_of(&engine, person).is_some(),
            "no home must not lock out ordinary work"
        );
    }
}

#[test]
fn expedition_return_releases_work_hold_when_home_becomes_unreachable() {
    let (mut engine, person) = returning_worker(false);
    zone(
        &mut engine,
        vec![(25, 25)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    assign(&mut engine, 10);
    assert!(job_of(&engine, person).is_none());
    for y in 0..30 {
        engine
            .resources
            .nav
            .set_cost((10, y), sim_core::nav::IMPASSABLE);
    }
    assign(&mut engine, 11);
    assert!(
        job_of(&engine, person).is_some(),
        "a lost route must not cause permanent work exclusion"
    );
}

#[test]
fn expedition_return_yields_to_draft_and_flight_movement() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::colony::people::{DraftOrder, Drafted, Fleeing};
    use sim_core::components::{SeekTarget, TargetKind};
    for flight in [false, true] {
        let (mut engine, person) = returning_worker(false);
        assign(&mut engine, 10);
        assert!(engine.world.get::<&OrderReturn>(person).is_ok());
        if flight {
            engine
                .world
                .insert(
                    person,
                    (
                        Fleeing {
                            until: 100,
                            from: 1,
                            to: (25, 25),
                            since: 0,
                        },
                        AgentState::Seeking {
                            target: TargetKind::Job,
                        },
                        SeekTarget::new((25, 25)),
                    ),
                )
                .unwrap();
        } else {
            engine
                .world
                .insert(
                    person,
                    (
                        Drafted {
                            since: 0,
                            order: DraftOrder::Hold,
                            arming: None,
                        },
                        AgentState::Consuming {
                            target: TargetKind::Job,
                        },
                    ),
                )
                .unwrap();
        }
        tick_checked(&mut engine);
        assert_eq!(
            tile_of(&engine, person),
            if flight { (21, 21) } else { (20, 20) }
        );
        assert!(engine.world.get::<&OrderReturn>(person).is_ok());
    }
}

#[test]
fn expedition_return_full_colony_with_routines_and_social_reaches_home() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::components::{Position, Social};
    use sim_systems::save;
    let mut engine = sim_test::colony_engine(100);
    assert!(engine.resources.rules.agent.routine.is_some());
    assert!(engine.resources.rules.agent.social_seek.is_some());
    let home = sim_systems::worldgen::colony::hearth(&engine.resources).unwrap();
    sim_systems::runtime::nav::ensure(&mut engine.resources);
    let (id, person) = engine
        .world
        .query::<&Agent>()
        .without::<&Child>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .min()
        .unwrap();
    let from = (0..engine.resources.tile_grid.height)
        .flat_map(|y| (0..engine.resources.tile_grid.width).map(move |x| (x, y)))
        .find(|&tile| {
            let distance = tile.0.abs_diff(home.0).max(tile.1.abs_diff(home.1));
            (8..=12).contains(&distance)
                && engine.resources.nav.passable(tile)
                && engine
                    .resources
                    .nav
                    .reaches(engine.resources.nav.region_of(tile), home)
        })
        .unwrap();
    engine
        .world
        .insert(
            person,
            (
                Position::new(from.0, from.1),
                AgentState::Idle,
                OrderReturn { home },
                Hunger::new(0.0, 0.0),
                Thirst::new(0.0, 0.0),
                Sleep::new(0.0, 0.0),
                Social::new(100.0, 0.0),
            ),
        )
        .unwrap();
    let saved = save::save(&mut engine).unwrap();
    let mut restored = save::load(&saved).unwrap();
    assert_eq!(saved, save::save(&mut restored).unwrap());
    let mut reached = false;
    for _ in 0..180 {
        engine.tick();
        restored.tick();
        invariants::check(&engine.world, &engine.resources).unwrap();
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut restored).unwrap()
        );
        let at = engine
            .world
            .query::<(&Position, &Agent)>()
            .iter()
            .find_map(|(_, (p, a))| (a.id == id).then_some((p.x, p.y)))
            .unwrap();
        if engine.resources.nav.arrived(at, home) {
            reached = true;
            break;
        }
    }
    assert!(
        reached,
        "full colony mind must not replace return with endless leisure"
    );
    assert!(engine.world.get::<&OrderReturn>(person).is_err());
}

#[test]
fn expedition_return_optional_codec_tracks_use_hash_and_empty_archetypes() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_systems::runtime::agent::AgentMovementSystem;
    use sim_systems::runtime::construction::ConstructionSystem;
    use sim_systems::runtime::jobs::JobExecuteSystem;
    use sim_systems::save;
    let has_codec = |engine: &mut SimEngine| {
        // Raw world::capture reserves allocator IDs; the public save restores them.
        let entities = engine.world.len();
        let bytes = save::save(engine).unwrap();
        assert_eq!(engine.world.len(), entities);
        bytes
            .windows(b"OrderReturn".len())
            .any(|bytes| bytes == b"OrderReturn")
    };
    let (mut engine, person) = returning_worker(false);
    assert!(
        !has_codec(&mut engine),
        "untouched format32 registry must stay unchanged"
    );
    assign(&mut engine, 10);
    assert!(has_codec(&mut engine));
    let mut first_hash = Vec::new();
    save::world::write_entities(&engine.world, &mut first_hash).unwrap();
    let before = save::save(&mut engine).unwrap();
    engine.world.get::<&mut OrderReturn>(person).unwrap().home = (2, 2);
    let mut second_hash = Vec::new();
    save::world::write_entities(&engine.world, &mut second_hash).unwrap();
    assert_ne!(
        first_hash, second_hash,
        "return destination is authoritative hash state"
    );
    assert_ne!(before, save::save(&mut engine).unwrap());
    engine.world.get::<&mut OrderReturn>(person).unwrap().home = (1, 1);
    for _ in 0..30 {
        tick_checked(&mut engine);
        if engine.world.get::<&OrderReturn>(person).is_err() {
            break;
        }
    }
    assert_eq!(tile_of(&engine, person), (1, 1));
    assert!(engine.world.get::<&OrderReturn>(person).is_err());
    assert!(
        has_codec(&mut engine),
        "empty return archetypes retain query-order identity"
    );
    let completed = save::save(&mut engine).unwrap();
    let mut loaded = save::load_with(&completed, |e| {
        e.register_system(Box::new(AgentMovementSystem::new()));
        e.register_system(Box::new(JobAssignSystem::new()));
        e.register_system(Box::new(JobExecuteSystem::new()));
        e.register_system(Box::new(ConstructionSystem::new()));
    })
    .unwrap();
    assert_eq!(completed, save::save(&mut loaded).unwrap());
    tick_checked(&mut engine);
    tick_checked(&mut loaded);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut loaded).unwrap()
    );
}

fn completed_expedition() -> (SimEngine, hecs::Entity, u64) {
    let mut engine = job_world(30, 30);
    engine
        .resources
        .building_kinds
        .insert((1, 1), sim_core::components::BuildingKind::Hearth);
    let person = rested_worker(&mut engine, 20, 20);
    let order = zone(
        &mut engine,
        vec![(19, 19)],
        1,
        1000,
        ReturnCondition::DaysElapsed,
    );
    run_until(&mut engine, 300, |e| {
        !e.resources.colony.trees.contains_key(&(19, 19))
    });
    assert!(
        !engine.resources.colony.trees.contains_key(&(19, 19)),
        "real chop must finish"
    );
    assert!(job_of(&engine, person).is_none());
    assert_eq!(ground_logs(&engine), 4);
    assert!(engine.resources.chieftain.orders.contains_key(&order));
    (engine, person, order)
}

#[test]
fn completed_expedition_returns_at_deadline_or_stock_target() {
    use sim_core::colony::chieftain::OrderReturn;
    for stock_return in [false, true] {
        let (mut engine, person, order) = completed_expedition();
        if stock_return {
            if let OrderKind::WorkZone { return_when, .. } = &mut engine
                .resources
                .chieftain
                .orders
                .get_mut(&order)
                .unwrap()
                .kind
            {
                *return_when = ReturnCondition::StockReached(4);
            }
        }
        let before = tile_of(&engine, person);
        let tick = if stock_return {
            engine.current_tick()
        } else {
            1000
        };
        assign(&mut engine, tick);
        assert!(!engine.resources.chieftain.orders.contains_key(&order));
        assert_eq!(tile_of(&engine, person), before, "no teleport");
        assert!(
            engine.world.get::<&OrderReturn>(person).is_ok(),
            "finished workers still owe the trip home"
        );
        run_until(&mut engine, 40, |e| tile_of(e, person) == (1, 1));
        assert_eq!(tile_of(&engine, person), (1, 1));
        assert!(engine.world.get::<&OrderReturn>(person).is_err());
        assert_eq!(ground_logs(&engine), 4);
    }
}

#[test]
fn completed_expedition_survives_save_before_retirement() {
    use sim_systems::runtime::agent::AgentMovementSystem;
    use sim_systems::runtime::construction::ConstructionSystem;
    use sim_systems::runtime::jobs::JobExecuteSystem;
    use sim_systems::save;
    let (mut engine, person, _) = completed_expedition();
    let bytes = save::save(&mut engine).unwrap();
    let mut restored = save::load_with(&bytes, |e| {
        e.register_system(Box::new(AgentMovementSystem::new()));
        e.register_system(Box::new(JobAssignSystem::new()));
        e.register_system(Box::new(JobExecuteSystem::new()));
        e.register_system(Box::new(ConstructionSystem::new()));
    })
    .unwrap();
    assert_eq!(bytes, save::save(&mut restored).unwrap());
    assign(&mut engine, 1000);
    assign(&mut restored, 1000);
    for _ in 0..40 {
        tick_checked(&mut engine);
        tick_checked(&mut restored);
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut restored).unwrap()
        );
        if tile_of(&engine, person) == (1, 1) {
            break;
        }
    }
    assert_eq!(
        tile_of(&engine, person),
        (1, 1),
        "saved participation must survive completed Job removal"
    );
}

#[test]
fn completed_expedition_return_preserves_survival_destination() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::components::{SeekTarget, TargetKind};
    let (mut engine, person, _) = completed_expedition();
    let state = AgentState::Seeking {
        target: TargetKind::Water,
    };
    engine
        .world
        .insert(person, (state, SeekTarget::new((25, 25))))
        .unwrap();
    assign(&mut engine, 1000);
    assert_eq!(state_of(&engine, person), state);
    assert_eq!(
        engine.world.get::<&SeekTarget>(person).unwrap().tile,
        (25, 25)
    );
    assert!(engine.world.get::<&OrderReturn>(person).is_ok());
}

#[test]
fn completed_expedition_return_waits_for_unrelated_ordered_job() {
    use sim_core::colony::chieftain::OrderReturn;
    let (mut engine, person, first) = completed_expedition();
    let second = zone(
        &mut engine,
        vec![(25, 25)],
        1,
        2000,
        ReturnCondition::DaysElapsed,
    );
    let assigned_at = engine.current_tick();
    assign(&mut engine, assigned_at);
    let job = job_of(&engine, person).unwrap();
    assert_eq!(job.kind, JobKind::Chop { tree: (25, 25) });
    let state = state_of(&engine, person);
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    let review = engine.resources.chieftain.decisions[&(second, id)].held_until();
    assert!(review > assigned_at);
    if let OrderKind::WorkZone { until, .. } = &mut engine
        .resources
        .chieftain
        .orders
        .get_mut(&first)
        .unwrap()
        .kind
    {
        *until = review;
    }
    assign(&mut engine, review);
    assert!(!engine.resources.chieftain.orders.contains_key(&first));
    assert!(engine.world.get::<&OrderReturn>(person).is_ok());
    assert_eq!(
        job_of(&engine, person),
        Some(job),
        "return must not cancel unrelated accepted work during W review"
    );
    assert_eq!(state_of(&engine, person), state);
    assert_eq!(engine.resources.colony.reservations.len(), 1);
    run_until(&mut engine, 100, |e| {
        !e.resources.colony.trees.contains_key(&(25, 25))
    });
    assert!(!engine.resources.colony.trees.contains_key(&(25, 25)));
    run_until(&mut engine, 40, |e| tile_of(e, person) == (1, 1));
    assert_eq!(tile_of(&engine, person), (1, 1));
    assert!(engine.resources.chieftain.orders.contains_key(&second));
    assert_eq!(ground_logs(&engine), 8);
}

#[test]
fn completed_expedition_optional_codec_hashes_membership_and_empty_archetypes() {
    use sim_core::colony::chieftain::OrderExpedition;
    use sim_systems::save;
    let mut untouched = job_world(30, 30);
    rested_worker(&mut untouched, 20, 20);
    let has_codec = |engine: &mut SimEngine| {
        let bytes = save::save(engine).unwrap();
        bytes
            .windows(b"OrderExpedition".len())
            .any(|v| v == b"OrderExpedition")
    };
    assert!(!has_codec(&mut untouched));
    let (mut engine, person, order) = completed_expedition();
    assert!(has_codec(&mut engine));
    let mut before = Vec::new();
    save::world::write_entities(&engine.world, &mut before).unwrap();
    engine
        .world
        .get::<&mut OrderExpedition>(person)
        .unwrap()
        .orders
        .insert(order + 1);
    let mut after = Vec::new();
    save::world::write_entities(&engine.world, &mut after).unwrap();
    assert_ne!(before, after, "participation affects the state hash");
    engine
        .world
        .get::<&mut OrderExpedition>(person)
        .unwrap()
        .orders
        .remove(&(order + 1));
    assign(&mut engine, 1000);
    assert!(engine.world.get::<&OrderExpedition>(person).is_err());
    assert!(
        has_codec(&mut engine),
        "used empty archetypes retain layout identity"
    );
    let bytes = save::save(&mut engine).unwrap();
    let mut restored = load_job_fixture(&bytes);
    assert_eq!(bytes, save::save(&mut restored).unwrap());
}

fn load_job_fixture(bytes: &[u8]) -> SimEngine {
    sim_systems::save::load_with(bytes, |e| {
        e.register_system(Box::new(
            sim_systems::runtime::agent::AgentMovementSystem::new(),
        ));
        e.register_system(Box::new(JobAssignSystem::new()));
        e.register_system(Box::new(sim_systems::runtime::jobs::JobExecuteSystem::new()));
        e.register_system(Box::new(
            sim_systems::runtime::construction::ConstructionSystem::new(),
        ));
    })
    .unwrap()
}

#[test]
fn expedition_return_retargets_reachable_hearth_and_preserves_survival() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::components::{BuildingKind, SeekTarget, TargetKind};
    for survival in [false, true] {
        let (mut engine, person) = returning_worker(false);
        assign(&mut engine, 10);
        assert_eq!(
            engine.world.get::<&OrderReturn>(person).unwrap().home,
            (1, 1)
        );
        // The first hearth still exists, but a new wall isolates it. A second
        // real hearth on the worker's side must receive the returning worker.
        engine
            .resources
            .building_kinds
            .insert((25, 20), BuildingKind::Hearth);
        engine
            .resources
            .building_kinds
            .insert((20, 25), BuildingKind::Hearth);
        for y in 0..30 {
            engine
                .resources
                .nav
                .set_cost((10, y), sim_core::nav::IMPASSABLE);
        }
        if survival {
            engine
                .world
                .insert(
                    person,
                    (
                        AgentState::Consuming {
                            target: TargetKind::Water,
                        },
                        SeekTarget::new((20, 20)),
                    ),
                )
                .unwrap();
        }
        assign(&mut engine, 11);
        assert_eq!(tile_of(&engine, person), (20, 20), "no teleport");
        assert_eq!(
            engine.world.get::<&OrderReturn>(person).unwrap().home,
            (25, 20)
        );
        assert!(job_of(&engine, person).is_none());
        if survival {
            tick_checked(&mut engine);
            assert_eq!(tile_of(&engine, person), (20, 20));
            assert_eq!(
                state_of(&engine, person),
                AgentState::Consuming {
                    target: TargetKind::Water
                }
            );
            assert_eq!(
                engine.world.get::<&SeekTarget>(person).unwrap().tile,
                (20, 20)
            );
            engine.world.insert_one(person, AgentState::Idle).unwrap();
            engine.world.remove_one::<SeekTarget>(person).unwrap();
        }
        run_until(&mut engine, 15, |e| tile_of(e, person) == (25, 20));
        assert_eq!(tile_of(&engine, person), (25, 20));
        assert!(engine.world.get::<&OrderReturn>(person).is_err());
    }
}

#[test]
fn expedition_return_detours_when_a_saved_path_is_blocked() {
    use sim_core::colony::chieftain::OrderReturn;
    let (mut engine, person) = returning_worker(false);
    assign(&mut engine, 10);
    tick_checked(&mut engine);
    assert_eq!(tile_of(&engine, person), (19, 19));
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    assert!(engine.resources.nav.paths.contains_key(&id));
    for y in 5..30 {
        engine
            .resources
            .nav
            .set_cost((10, y), sim_core::nav::IMPASSABLE);
    }
    for _ in 0..80 {
        let before = tile_of(&engine, person);
        tick_checked(&mut engine);
        let after = tile_of(&engine, person);
        assert!(before.0.abs_diff(after.0) <= 1 && before.1.abs_diff(after.1) <= 1);
        assert!(
            engine.resources.nav.passable(after),
            "walked into wall at {after:?}"
        );
        if after == (1, 1) {
            break;
        }
        assert!(engine.world.get::<&OrderReturn>(person).is_ok());
    }
    assert_eq!(tile_of(&engine, person), (1, 1));
    assert!(engine.world.get::<&OrderReturn>(person).is_err());
}

#[test]
fn expedition_return_prefers_member_home_over_nearer_hearth() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::components::{BuildingKind, Settlement};
    let (mut engine, person) = returning_worker(false);
    let id = engine.world.get::<&Agent>(person).unwrap().id;
    let mut home = Settlement::new_with_id(1, 0);
    home.formation_tile = (25, 25);
    home.member_agents.insert(id);
    engine.resources.settlements.insert(1, home);
    engine
        .resources
        .building_kinds
        .insert((21, 20), BuildingKind::Hearth);
    assign(&mut engine, 10);
    assert_eq!(
        engine.world.get::<&OrderReturn>(person).unwrap().home,
        (25, 25)
    );
}

#[test]
fn expedition_return_starts_toward_alternative_when_first_hearth_is_isolated() {
    use sim_core::colony::chieftain::OrderReturn;
    use sim_core::components::BuildingKind;
    let (mut engine, person) = returning_worker(false);
    engine
        .resources
        .building_kinds
        .insert((25, 20), BuildingKind::Hearth);
    for y in 0..30 {
        engine
            .resources
            .nav
            .set_cost((10, y), sim_core::nav::IMPASSABLE);
    }
    assign(&mut engine, 10);
    assert_eq!(
        engine.world.get::<&OrderReturn>(person).unwrap().home,
        (25, 20)
    );
    run_until(&mut engine, 15, |e| tile_of(e, person) == (25, 20));
    assert_eq!(tile_of(&engine, person), (25, 20));
}
