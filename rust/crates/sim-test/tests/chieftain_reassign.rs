//! Real replacement command, ordinary assignment, interruption and optional save state.
mod colony_support;
use colony_support::*;
use sim_core::colony::chieftain::ReturnCondition;
use sim_core::colony::{Command, ItemKind, Job, WorkPriorities, WorkType};
use sim_core::components::{Agent, AgentState, Sleep, Temperament};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::commands::submit;
use sim_systems::runtime::jobs::JobAssignSystem;

fn fixture() -> (SimEngine, hecs::Entity, hecs::Entity) {
    let mut engine = job_world(30, 30);
    let source = worker(&mut engine, 1, 1);
    let alternate = worker(&mut engine, 2, 1);
    for (entity, fatigue) in [(source, 90.0), (alternate, 0.0)] {
        let mut work = WorkPriorities::defaults(false);
        work.levels.fill(0);
        work.levels[WorkType::Chop.code() as usize] = 1;
        engine
            .world
            .insert(
                entity,
                (
                    Sleep::new(fatigue, 0.0),
                    Temperament::from_axes([500; 4]),
                    work,
                ),
            )
            .unwrap();
    }
    // Keep the rested person unavailable until the initial source decision exists.
    engine
        .world
        .insert_one(
            alternate,
            AgentState::Consuming {
                target: sim_core::components::TargetKind::Water,
            },
        )
        .unwrap();
    plant(&mut engine, (15, 15), 4);
    engine.resources.colony.touch(true);
    assert!(
        submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Log,
                min: (15, 15),
                max: (15, 15),
                workers: 1,
                days: 4,
                return_when: ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let id = engine.world.get::<&Agent>(source).unwrap().id;
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, id)]
            .evaluation()
            .band,
        sim_core::colony::obedience::Band::Delay
    );
    engine
        .world
        .insert_one(alternate, AgentState::Idle)
        .unwrap();
    (engine, source, alternate)
}

#[test]
fn replacement_script_records_both_people_and_assigns_real_job() {
    let (mut engine, source, alternate) = fixture();
    let agent = engine.world.get::<&Agent>(source).unwrap().id;
    let replacement = engine.world.get::<&Agent>(alternate).unwrap().id;
    let spec = serde_json::json!({"cmd":"order_reassign", "order":0,"agent":agent,"replacement":replacement});
    let commands = sim_test::probe::colony::resolve(&engine, &spec, &mut Vec::new())
        .expect("recorded replacement command must resolve");
    assert_eq!(commands.len(), 1);
    assert!(submit(&mut engine, commands[0].clone()).accepted);
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert!(engine.world.get::<&Job>(alternate).is_ok());
    assert!(engine.world.get::<&Job>(source).is_err());
}

fn ids(engine: &SimEngine, source: hecs::Entity, alternate: hecs::Entity) -> (u64, u64) {
    (
        engine.world.get::<&Agent>(source).unwrap().id,
        engine.world.get::<&Agent>(alternate).unwrap().id,
    )
}

fn replace(engine: &mut SimEngine, source: hecs::Entity, alternate: hecs::Entity) {
    let (agent, replacement) = ids(engine, source, alternate);
    assert!(
        submit(
            engine,
            Command::OrderReassign {
                order: 0,
                agent,
                replacement
            }
        )
        .accepted
    );
}

#[test]
fn best_candidate_same_task_prediction_real_movement_and_source_exemption() {
    use sim_core::colony::obedience::{Band, Model};
    use sim_systems::runtime::jobs::order_reassign;
    let (mut engine, source, alternate) = fixture();
    let (agent, replacement) = ids(&engine, source, alternate);
    let third = worker(&mut engine, 2, 2);
    engine
        .world
        .insert(
            third,
            (Sleep::new(0.0, 0.0), Temperament::from_axes([500; 4])),
        )
        .unwrap();
    let before = order_reassign::preview(&engine.world, &engine.resources, 0, agent).unwrap();
    assert_eq!(
        before.replacement, replacement,
        "equal W uses lower resident id"
    );
    let expected = Model::authored().unwrap().evaluate(before.inputs).unwrap();
    assert_eq!(expected.band, Band::Accept);
    replace(&mut engine, source, alternate);
    assert_eq!(
        tile_of(&engine, alternate),
        (2, 1),
        "command cannot teleport"
    );
    assert!(
        engine.resources.colony.reservations.is_empty(),
        "pending is not a reservation"
    );
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        engine.world.get::<&Job>(alternate).unwrap().kind,
        sim_core::colony::JobKind::Chop { tree: (15, 15) }
    );
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, replacement)]
            .evaluation()
            .band,
        expected.band
    );
    assert!(engine.world.get::<&Job>(source).is_err());
    assert!(
        engine.world.get::<&Job>(third).is_err(),
        "one-worker cap is respected"
    );
    assert_eq!(
        order_reassign::replacement_for(&engine.world, 0, agent),
        Some(replacement)
    );
    // Execute starts chopping from an adjacent tile, so a working actor need not
    // stand on the tree. Keep the original bound and assert actual work + approach.
    let moved = run_until(&mut engine, 40, |e| {
        e.world
            .get::<&Job>(alternate)
            .is_ok_and(|j| matches!(j.stage, sim_core::colony::JobStage::Working { .. }))
    });
    assert!(
        moved > 0 && moved < 40,
        "actual approach then work: {moved}"
    );
    let at = tile_of(&engine, alternate);
    assert!(
        at.0.abs_diff(15).max(at.1.abs_diff(15)) <= 1,
        "worker at {at:?}"
    );
    assert!(engine.world.get::<&Job>(source).is_err());
    assert!(engine
        .world
        .get::<&sim_core::colony::chieftain::OrderExpedition>(source)
        .is_err());
    // The exemption belongs only to order zero; another ordinary designation is available.
    engine.world.get::<&mut Sleep>(source).unwrap().fatigue = 0.0;
    plant(&mut engine, (1, 2), 2);
    assert!(
        submit(
            &mut engine,
            Command::DesignateChop {
                x0: 1,
                y0: 2,
                x1: 1,
                y1: 2
            }
        )
        .accepted
    );
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        engine.world.get::<&Job>(source).unwrap().kind,
        sim_core::colony::JobKind::Chop { tree: (1, 2) }
    );
}

#[test]
fn stale_candidate_and_target_reject_without_intent_or_reservation() {
    use sim_core::colony::chieftain::OrderReassignment;
    for case in [
        "busy",
        "dead",
        "child",
        "disabled",
        "reserved",
        "removed",
        "unreachable",
        "drafted",
    ] {
        let (mut engine, source, alternate) = fixture();
        let (agent, replacement) = ids(&engine, source, alternate);
        assert!(sim_systems::runtime::jobs::order_reassign::available(
            &engine.world,
            &engine.resources,
            0,
            agent,
            replacement
        ));
        match case {
            "busy" => {
                engine
                    .world
                    .insert_one(
                        alternate,
                        AgentState::Consuming {
                            target: sim_core::components::TargetKind::Water,
                        },
                    )
                    .unwrap();
            }
            "dead" => {
                let mut health = sim_core::components::BodyHealth::new();
                health.hp = 0.0;
                engine.world.insert_one(alternate, health).unwrap();
            }
            "child" => {
                engine
                    .world
                    .insert_one(alternate, sim_core::components::Child { born_tick: 0 })
                    .unwrap();
            }
            "disabled" => engine
                .world
                .get::<&mut WorkPriorities>(alternate)
                .unwrap()
                .levels
                .fill(0),
            "reserved" => {
                engine
                    .resources
                    .colony
                    .reservations
                    .insert(sim_core::colony::ReserveKey::Tree((15, 15)), 999);
            }
            "removed" => {
                engine.resources.colony.trees.remove(&(15, 15));
            }
            "unreachable" => {
                engine
                    .resources
                    .colony
                    .unreachable
                    .insert((replacement, (15, 15)), 100);
            }
            "drafted" => {
                // The M1 micro-world disables the M5 drafting command by design.
                engine.resources.rules.colony.as_mut().unwrap().wildlife =
                    sim_core::rules::WorldRules::colony(0)
                        .colony
                        .unwrap()
                        .wildlife;
                assert!(
                    submit(
                        &mut engine,
                        Command::SetDrafted {
                            agent: replacement,
                            drafted: true
                        }
                    )
                    .accepted
                );
            }
            _ => unreachable!(),
        }
        let held = engine.resources.chieftain.decisions.clone();
        let reservations = engine.resources.colony.reservations.clone();
        assert!(
            !submit(
                &mut engine,
                Command::OrderReassign {
                    order: 0,
                    agent,
                    replacement
                }
            )
            .accepted,
            "{case}"
        );
        assert!(
            engine.world.get::<&OrderReassignment>(source).is_err(),
            "{case}"
        );
        assert_eq!(engine.resources.chieftain.decisions, held, "{case}");
        assert_eq!(engine.resources.colony.reservations, reservations, "{case}");
    }
}

#[test]
fn pending_delay_and_survival_never_take_early_reservation() {
    use sim_core::colony::obedience::Band;
    use sim_core::components::{SeekTarget, TargetKind};
    let (mut engine, source, alternate) = fixture();
    engine.world.get::<&mut Sleep>(alternate).unwrap().fatigue = 40.0;
    let (_, replacement) = ids(&engine, source, alternate);
    replace(&mut engine, source, alternate);
    engine
        .world
        .insert(
            alternate,
            (
                AgentState::Seeking {
                    target: TargetKind::Water,
                },
                SeekTarget::new((2, 4)),
            ),
        )
        .unwrap();
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        state_of(&engine, alternate),
        AgentState::Seeking {
            target: TargetKind::Water
        }
    );
    assert!(engine.world.get::<&Job>(alternate).is_err());
    assert!(engine.resources.colony.reservations.is_empty());
    engine
        .world
        .insert_one(alternate, AgentState::Idle)
        .unwrap();
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let held = engine.resources.chieftain.decisions[&(0, replacement)].clone();
    assert_eq!(held.evaluation().band, Band::Delay);
    assert!(engine.resources.colony.reservations.is_empty());
    assert!(run_until(&mut engine, 350, |e| e.world.get::<&Job>(alternate).is_ok()) < 350);
    assert!(engine.world.get::<&Job>(source).is_err());
}

#[test]
fn terminal_order_cleans_intent_and_stale_remedies_reject() {
    use sim_core::colony::chieftain::OrderReassignment;
    let (mut engine, source, alternate) = fixture();
    let (agent, _) = ids(&engine, source, alternate);
    replace(&mut engine, source, alternate);
    for command in [
        Command::OrderRestFirst { order: 0, agent },
        Command::OrderExtraRation { order: 0, agent },
        Command::OrderEscorts { order: 0, agent },
    ] {
        assert!(!submit(&mut engine, command).accepted);
    }
    engine.resources.current_tick = u64::MAX;
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert!(engine.world.get::<&OrderReassignment>(source).is_err());
    assert!(engine.world.get::<&Job>(alternate).is_err());
}

fn native_fixture() -> (SimEngine, hecs::Entity, hecs::Entity) {
    use sim_core::colony::{people::Mood, Skills};
    use sim_core::components::{Child, Hunger, Position, Thirst};
    let mut engine = sim_test::colony_engine(100);
    let mut adults: Vec<_> = engine
        .world
        .query::<&Agent>()
        .without::<&Child>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect();
    adults.sort_unstable_by_key(|r| r.0);
    let source = adults[0].1;
    let alternate = adults[1].1;
    let people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, _)| e)
        .collect();
    for entity in people {
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        if entity == source {
            priorities.levels[WorkType::Chop.code() as usize] = 1;
        }
        engine.world.insert_one(entity, priorities).unwrap();
    }
    let tree = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .unwrap();
    let origin = (0..engine.resources.tile_grid.height)
        .flat_map(|y| (0..engine.resources.tile_grid.width).map(move |x| (x, y)))
        .find(|tile| {
            engine.resources.nav.reachable(*tile, tree)
                && tile.0.abs_diff(tree.0).max(tile.1.abs_diff(tree.1)) == 5
        })
        .unwrap();
    for entity in [source, alternate] {
        engine
            .world
            .insert(
                entity,
                (
                    Position::new(origin.0, origin.1),
                    AgentState::Idle,
                    Temperament::from_axes([500; 4]),
                    Skills::default(),
                    Mood {
                        value: if entity == source { 0 } else { 500 },
                        ..Default::default()
                    },
                ),
            )
            .unwrap();
        engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 0.0;
        engine.world.get::<&mut Hunger>(entity).unwrap().value = 0.0;
        engine.world.get::<&mut Thirst>(entity).unwrap().value = 0.0;
    }
    // Existing natural actors remain, but none threaten this controlled gathering target.
    engine.resources.colony.wildlife.animals.clear();
    assert!(
        submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Log,
                min: tree,
                max: tree,
                workers: 1,
                days: 4,
                return_when: ReturnCondition::DaysElapsed
            }
        )
        .accepted
    );
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let agent = engine.world.get::<&Agent>(source).unwrap().id;
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        sim_core::colony::obedience::Band::Delay
    );
    engine
        .world
        .get::<&mut WorkPriorities>(alternate)
        .unwrap()
        .levels[WorkType::Chop.code() as usize] = 1;
    assert!(sim_systems::runtime::jobs::order_reassign::preview(
        &engine.world,
        &engine.resources,
        0,
        agent
    )
    .is_some());
    (engine, source, alternate)
}

#[test]
fn native_command_replay_pending_fulfilled_and_empty_archetype_roundtrip() {
    use sim_core::colony::chieftain::OrderReassignment;
    use sim_systems::save;
    let (mut engine, source, alternate) = native_fixture();
    let (agent, replacement) = ids(&engine, source, alternate);
    let start = save::save(&mut engine).unwrap();
    let mut replay = save::load(&start).unwrap();
    let command = Command::OrderReassign {
        order: 0,
        agent,
        replacement,
    };
    let json = sim_test::probe::colony::command_json(0, &command);
    assert_eq!(
        sim_test::probe::colony::resolve(&engine, &json, &mut Vec::new()).unwrap(),
        vec![command.clone()]
    );
    assert!(submit(&mut engine, command.clone()).accepted);
    assert!(submit(&mut replay, command.clone()).accepted);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut replay).unwrap()
    );
    let pending = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&pending).unwrap();
    assert_eq!(pending, save::save(&mut loaded).unwrap());
    assert_eq!(
        sim_bridge::ffi::chieftain::collect_chieftain(&engine),
        sim_bridge::ffi::chieftain::collect_chieftain(&loaded)
    );
    assert!(!submit(&mut engine, command.clone()).accepted);
    assert!(!submit(&mut replay, command).accepted);
    for _ in 0..60 {
        engine.tick();
        replay.tick();
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut replay).unwrap()
        );
    }
    assert!(
        !engine
            .world
            .get::<&OrderReassignment>(source)
            .unwrap()
            .orders[&0]
            .pending
    );
    let fulfilled = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&fulfilled).unwrap();
    assert_eq!(fulfilled, save::save(&mut loaded).unwrap());
    assert_eq!(
        sim_bridge::ffi::chieftain::collect_chieftain(&engine),
        sim_bridge::ffi::chieftain::collect_chieftain(&loaded)
    );
    engine
        .world
        .remove_one::<OrderReassignment>(source)
        .unwrap();
    let removed = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&removed).unwrap();
    assert_eq!(removed, save::save(&mut loaded).unwrap());
}

#[test]
fn export_controlled_window_fixture_and_prediction_evidence() {
    use sim_core::colony::obedience::Model;
    use sim_systems::runtime::jobs::order_reassign;
    let (mut engine, source, alternate) = native_fixture();
    let (agent, replacement) = ids(&engine, source, alternate);
    let preview = order_reassign::preview(&engine.world, &engine.resources, 0, agent).unwrap();
    let predicted = Model::authored().unwrap().evaluate(preview.inputs).unwrap();
    assert_eq!(preview.replacement, replacement);
    let before = sim_systems::save::save(&mut engine).unwrap();
    replace(&mut engine, source, alternate);
    assert!(run_until(&mut engine, 120, |e| e.world.get::<&Job>(alternate).is_ok()) < 120);
    let actual = engine.resources.chieftain.decisions[&(0, replacement)].evaluation();
    assert_eq!(actual.band, predicted.band);
    if let Ok(dir) = std::env::var("M2_REASSIGN_FIXTURE_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("before.wsv"), before).unwrap();
        std::fs::write(dir.join("ids.json"),serde_json::to_vec_pretty(&serde_json::json!({"order":0,"agent":agent,"replacement":replacement,"predicted_w":predicted.score,"actual_w":actual.score,"band":"accept","controlled":true})).unwrap()).unwrap();
    }
}

#[test]
fn pending_alternate_cannot_chain_away_its_promised_task() {
    use sim_core::colony::chieftain::{OrderKind, OrderReassignment};
    let (mut engine, source, alternate) = fixture();
    let (agent, replacement) = ids(&engine, source, alternate);
    engine.world.get::<&mut Sleep>(alternate).unwrap().fatigue = 40.0;
    // Two real marked targets in the same controlled work-zone fixture.
    plant(&mut engine, (16, 15), 4);
    engine
        .resources
        .colony
        .designations
        .insert((16, 15), sim_core::colony::Designation::Chop);
    if let OrderKind::WorkZone { tiles, max, .. } =
        &mut engine.resources.chieftain.orders.get_mut(&0).unwrap().kind
    {
        tiles.push((16, 15));
        *max = (16, 15);
    }
    engine.resources.colony.touch(true);
    replace(&mut engine, source, alternate);
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, replacement)]
            .evaluation()
            .band,
        sim_core::colony::obedience::Band::Delay
    );
    assert!(
        engine
            .world
            .get::<&OrderReassignment>(source)
            .unwrap()
            .orders[&0]
            .pending
    );
    let third = worker(&mut engine, 3, 1);
    engine
        .world
        .insert(
            third,
            (Sleep::new(0.0, 0.0), Temperament::from_axes([500; 4])),
        )
        .unwrap();
    let third_id = engine.world.get::<&Agent>(third).unwrap().id;
    assert!(
        !submit(
            &mut engine,
            Command::OrderReassign {
                order: 0,
                agent: replacement,
                replacement: third_id
            }
        )
        .accepted,
        "an alternate already promised to A cannot exempt itself from A's pending order"
    );
    assert!(sim_systems::runtime::jobs::order_reassign::preview(
        &engine.world,
        &engine.resources,
        0,
        replacement
    )
    .is_none());
    assert_eq!(
        sim_systems::runtime::jobs::order_reassign::replacement_for(&engine.world, 0, agent),
        Some(replacement)
    );
    // Keep another worker from taking the second target while checking the original delay.
    let mut priorities = WorkPriorities::defaults(false);
    priorities.levels.fill(0);
    engine.world.insert_one(third, priorities).unwrap();
    assert!(run_until(&mut engine, 350, |e| e.world.get::<&Job>(alternate).is_ok()) < 350);
    assert!(
        !engine
            .world
            .get::<&OrderReassignment>(source)
            .unwrap()
            .orders[&0]
            .pending
    );
}
