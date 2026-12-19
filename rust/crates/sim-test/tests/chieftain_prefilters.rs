//! Pre-decision impossibility is a scheduler prerequisite, never a will refusal.
mod colony_support;
use colony_support::*;
use sim_bridge::ffi::chieftain::collect_chieftain;
use sim_core::colony::chieftain::{OrderKind, OrderReturn, ReturnCondition};
use sim_core::colony::knowledge::{self, Knowledge, Source};
use sim_core::colony::{Command, Designation, ItemKind, Job, JobKind, WorkPriorities, WorkType};
use sim_core::components::{
    Agent, AgentState, Child, Hunger, Life, Position, Sleep, TargetKind, Temperament, Thirst,
};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::commands::submit;
use sim_systems::runtime::jobs::JobAssignSystem;

fn rows(engine: &SimEngine, order: u64) -> Vec<(u64, &'static str)> {
    collect_chieftain(engine)
        .orders
        .into_iter()
        .find(|row| row.id == order)
        .unwrap()
        .prefilters
        .into_iter()
        .map(|row| (row.agent_id, row.reason))
        .collect()
}

fn zone(engine: &mut SimEngine, tiles: Vec<(u32, u32)>) -> u64 {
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
                workers: 3,
                days: 4,
                until: 1000,
                return_when: ReturnCondition::DaysElapsed,
            },
            0,
        )
        .unwrap()
}

fn rested(engine: &mut SimEngine, x: u32, y: u32) -> hecs::Entity {
    let e = worker(engine, x, y);
    engine
        .world
        .insert(
            e,
            (
                Sleep::new(0.0, 0.0),
                Hunger::new(0.0, 0.0),
                Thirst::new(0.0, 0.0),
                Temperament::from_axes([500; 4]),
            ),
        )
        .unwrap();
    e
}

fn split_map(engine: &mut SimEngine) {
    let mut map = sim_core::nav::CostMap::new(30, 30);
    for y in 0..30 {
        map.set((10, y), 0);
    }
    engine.resources.nav.install(map);
}

#[test]
fn blocked_path_clears_then_ordinary_assignment_creates_real_job_without_tool() {
    let mut engine = job_world(30, 30);
    let e = rested(&mut engine, 2, 2);
    let id = engine.world.get::<&Agent>(e).unwrap().id;
    let order = zone(&mut engine, vec![(15, 15)]);
    split_map(&mut engine);
    assert_eq!(rows(&engine, order), vec![(id, "path")]);
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert!(engine.world.get::<&Job>(e).is_err());
    assert!(engine.resources.chieftain.decisions.is_empty());
    engine
        .resources
        .nav
        .install(sim_core::nav::CostMap::new(30, 30));
    assert!(rows(&engine, order).is_empty());
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        engine.world.get::<&Job>(e).unwrap().kind,
        JobKind::Chop { tree: (15, 15) }
    );
    assert!(engine
        .resources
        .chieftain
        .decisions
        .contains_key(&(order, id)));
}

#[test]
fn feasible_alternative_suppresses_impossible_even_if_reserved_or_work_disabled() {
    let mut engine = job_world(30, 30);
    let e = rested(&mut engine, 2, 2);
    let order = zone(&mut engine, vec![(15, 15), (5, 5)]);
    split_map(&mut engine);
    engine
        .resources
        .colony
        .reservations
        .insert(sim_core::colony::ReserveKey::Tree((5, 5)), 999);
    let mut work = WorkPriorities::defaults(false);
    work.levels.fill(0);
    engine.world.insert_one(e, work).unwrap();
    assert!(rows(&engine, order).is_empty());
    engine.resources.colony.trees.remove(&(5, 5));
    assert_eq!(rows(&engine, order)[0].1, "path");
    let newer = zone(&mut engine, vec![(15, 15)]);
    assert!(
        rows(&engine, order).is_empty(),
        "reowned target does not blame old order"
    );
    assert_eq!(rows(&engine, newer)[0].1, "path");
    engine.resources.current_tick = 1000;
    assert!(
        rows(&engine, newer).is_empty(),
        "elapsed order is not an impossible task"
    );
}

#[test]
fn holds_returns_children_and_existing_decisions_are_not_prefilter_refusals() {
    let mut engine = job_world(30, 30);
    let people: Vec<_> = (1..=5).map(|x| rested(&mut engine, x, 2)).collect();
    let order = zone(&mut engine, vec![(15, 15)]);
    split_map(&mut engine);
    let ids: Vec<_> = people
        .iter()
        .map(|&e| engine.world.get::<&Agent>(e).unwrap().id)
        .collect();
    assert_eq!(
        rows(&engine, order),
        ids.iter().map(|&id| (id, "path")).collect::<Vec<_>>()
    );
    engine
        .world
        .insert_one(
            people[0],
            AgentState::Consuming {
                target: TargetKind::Water,
            },
        )
        .unwrap();
    engine
        .world
        .insert_one(people[1], OrderReturn { home: (1, 1) })
        .unwrap();
    engine
        .world
        .insert_one(people[2], Child { born_tick: 0 })
        .unwrap();
    sim_systems::runtime::jobs::obedience::admit(
        &mut engine.world,
        &mut engine.resources,
        people[3],
        order,
        JobKind::Chop { tree: (15, 15) },
        (15, 15),
    );
    assert_eq!(rows(&engine, order), vec![(ids[4], "path")]);
    assert_eq!(engine.resources.chieftain.decisions.len(), 1);
}

fn know_clay(engine: &mut SimEngine, person: hecs::Entity) {
    let mut knowledge = Knowledge::default();
    knowledge.set(
        knowledge::id("clay_digging").unwrap(),
        1000,
        Source::Seeded,
        0,
    );
    engine.world.insert_one(person, knowledge).unwrap();
}

#[test]
fn knowledge_block_clears_and_assigns_same_clay_target() {
    let mut engine = job_world_m2(30, 30);
    engine
        .resources
        .nav
        .install(sim_core::nav::CostMap::new(30, 30));
    engine.resources.rules.colony = Some(sim_core::rules::ColonyRule::M4);
    let person = rested(&mut engine, 2, 2);
    engine
        .world
        .insert_one(person, Knowledge::default())
        .unwrap();
    let tile = (15, 15);
    engine.resources.colony.nodes.insert(
        tile,
        sim_core::colony::ResourceNode {
            kind: sim_core::colony::NodeKind::ClayBank,
            left: 18,
            material: sim_core::colony::materials::CLAY,
        },
    );
    assert!(
        submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Clay,
                min: tile,
                max: tile,
                workers: 1,
                days: 4,
                return_when: ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    assert_eq!(rows(&engine, 0)[0].1, "knowledge");
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert!(engine.world.get::<&Job>(person).is_err());
    assert!(engine.resources.chieftain.decisions.is_empty());
    know_clay(&mut engine, person);
    assert!(rows(&engine, 0).is_empty());
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        engine.world.get::<&Job>(person).unwrap().kind,
        JobKind::DigClay { node: tile }
    );
}

#[test]
fn native_read_purity_save_load_and_controlled_ui_fixture() {
    let mut engine = sim_test::colony_engine(100);
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect();
    people.sort_unstable_by_key(|row| row.0);
    let tile = engine
        .resources
        .colony
        .nodes
        .iter()
        .find(|(tile, node)| {
            node.kind == sim_core::colony::NodeKind::ClayBank
                && sim_systems::commands::camp_reaches(&engine.resources, **tile)
        })
        .map(|(&tile, _)| tile)
        .unwrap();
    let origin = (0..engine.resources.tile_grid.height)
        .flat_map(|y| (0..engine.resources.tile_grid.width).map(move |x| (x, y)))
        .find(|&at| {
            engine.resources.nav.passable(at)
                && engine.resources.nav.reachable(at, tile)
                && at.0.abs_diff(tile.0).max(at.1.abs_diff(tile.1)) == 3
        })
        .unwrap();
    let year = engine.resources.rules.life_year_ticks();
    for &(_, person) in &people {
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        priorities.levels[WorkType::Mine.code() as usize] = 1;
        engine
            .world
            .insert(
                person,
                (
                    Position::new(origin.0, origin.1),
                    AgentState::Idle,
                    Sleep::new(0.0, 0.0),
                    Hunger::new(0.0, 0.0),
                    Thirst::new(0.0, 0.0),
                    Knowledge::default(),
                    Temperament::from_axes([500; 4]),
                    priorities,
                    Life {
                        born_tick: -(30 * year as i64),
                        lifespan_ticks: 80 * year,
                    },
                    sim_core::colony::people::Mood::default(),
                ),
            )
            .unwrap();
        let _ = engine.world.remove_one::<Child>(person);
    }
    engine.resources.colony.wildlife.animals.clear();
    assert!(
        submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Clay,
                min: tile,
                max: tile,
                workers: 1,
                days: 4,
                return_when: ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    let before = sim_systems::save::save(&mut engine).unwrap();
    let expected = rows(&engine, 0);
    assert_eq!(
        expected,
        people
            .iter()
            .map(|&(id, _)| (id, "knowledge"))
            .collect::<Vec<_>>()
    );
    assert!(engine.resources.chieftain.decisions.is_empty());
    assert_eq!(
        before,
        sim_systems::save::save(&mut engine).unwrap(),
        "reading cannot change save or held decisions"
    );
    let loaded = sim_systems::save::load(&before).unwrap();
    assert_eq!(rows(&loaded, 0), expected);
    for &(_, person) in &people {
        know_clay(&mut engine, person);
    }
    assert!(rows(&engine, 0).is_empty());
    engine.tick();
    assert!(
        engine
            .world
            .get::<&Job>(people[0].1)
            .is_ok_and(|job| job.kind == JobKind::DigClay { node: tile }),
        "first resident receives the real formerly blocked job"
    );
    assert!(rows(&engine, 0).is_empty());
    if let Ok(out) = std::env::var("M2_PREFILTER_OUT") {
        let out = std::path::Path::new(&out);
        std::fs::create_dir_all(out).unwrap();
        std::fs::write(out.join("before.wsave"), before).unwrap();
        std::fs::write(
            out.join("cleared.wsave"),
            sim_systems::save::save(&mut engine).unwrap(),
        )
        .unwrap();
        std::fs::write(out.join("fixture.json"), serde_json::to_vec_pretty(&serde_json::json!({"controlled":true,"order":0,"agent":people[0].0,"reason":"knowledge","target":tile})).unwrap()).unwrap();
    }
}

#[test]
fn prepared_targets_match_runtime_ownership_for_unsorted_overlapping_orders() {
    use sim_systems::runtime::jobs::{assign::work_zone_targets, player_orders::order_for};
    let mut engine = job_world(30, 30);
    let older = zone(&mut engine, vec![(15, 15), (5, 5), (8, 8)]);
    let newer = zone(&mut engine, vec![(8, 8), (15, 15), (8, 8)]);
    let mut mismatch = engine.resources.chieftain.orders[&newer].kind.clone();
    if let OrderKind::WorkZone { resource, .. } = &mut mismatch {
        *resource = ItemKind::Clay;
    }
    engine.resources.chieftain.record(mismatch, 0).unwrap();
    let prepared = work_zone_targets(&engine.resources);
    assert_eq!(prepared[&older], vec![((5, 5), Designation::Chop)]);
    assert_eq!(
        prepared[&newer],
        vec![((8, 8), Designation::Chop), ((15, 15), Designation::Chop)]
    );
    assert_eq!(
        prepared.len(),
        2,
        "mismatched resource cannot steal an existing target"
    );
    for (order, targets) in prepared {
        for (tile, _) in targets {
            assert_eq!(
                Some(order),
                order_for(&engine.resources, JobKind::Chop { tree: tile })
            );
        }
    }
}
