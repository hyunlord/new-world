//! Real escort command, physical rendezvous, interruption and save identity.
mod colony_support;
use colony_support::*;
use sim_core::colony::chieftain::{OrderEscort, ReturnCondition};
use sim_core::colony::obedience::{Band, Model, Remedy, Term};
use sim_core::colony::people::{DraftOrder, Drafted};
use sim_core::colony::wildlife::{Animal, AnimalKind, AnimalState, Fighter};
use sim_core::colony::{Command, ItemKind, ItemSpec, Job, Tool, WorkPriorities};
use sim_core::components::{Agent, AgentState, Sleep, Temperament};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::commands::submit;
use sim_systems::runtime::jobs::{order_escorts, JobAssignSystem};
use sim_systems::runtime::wildlife::DraftSystem;
use sim_systems::save;

fn fixture() -> (SimEngine, hecs::Entity, u64, [hecs::Entity; 2]) {
    let mut engine = job_world(30, 30);
    engine.resources.rules.colony.as_mut().unwrap().wildlife =
        sim_core::rules::WorldRules::colony(0)
            .colony
            .unwrap()
            .wildlife;
    engine.register_system(Box::new(DraftSystem));
    let person = worker(&mut engine, 1, 1);
    engine
        .world
        .insert(
            person,
            (
                Sleep::new(0.0, 0.0),
                Temperament::from_axes([500, 500, 500, 500]),
            ),
        )
        .unwrap();
    let guards = [worker(&mut engine, 2, 1), worker(&mut engine, 3, 1)];
    for guard in guards {
        engine
            .world
            .insert_one(guard, sim_core::components::BodyHealth::new())
            .unwrap();
        engine
            .world
            .insert_one(guard, Sleep::new(0.0, 0.0))
            .unwrap();
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        engine.world.insert_one(guard, priorities).unwrap();
        engine
            .world
            .insert_one(
                guard,
                Tool {
                    item: ItemSpec::raw(ItemKind::Spear, None),
                    uses: 0,
                },
            )
            .unwrap();
        engine
            .resources
            .colony
            .item_ledger
            .create(ItemKind::Spear, 1);
    }
    plant(&mut engine, (15, 15), 4);
    engine.resources.colony.touch(true);
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Wander,
            pos: (15, 15),
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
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
    let agent = engine.world.get::<&Agent>(person).unwrap().id;
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        Band::Delay
    );
    assert!(order_escorts::available(
        &engine.world,
        &engine.resources,
        0,
        agent
    ));
    (engine, person, agent, guards)
}

#[test]
fn two_defenders_walk_before_discount_and_prediction_matches() {
    let (mut engine, person, agent, guards) = fixture();
    let model = Model::authored().unwrap();
    let before = engine.resources.chieftain.decisions[&(0, agent)].clone();
    let predicted = model
        .remedies(before.inputs(), &[], true)
        .unwrap()
        .into_iter()
        .find(|p| p.remedy == Remedy::Escorts)
        .unwrap();
    assert_eq!(predicted.evaluation.band, Band::Accept);
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    assert!(!submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    assert!(!order_escorts::protected(
        &engine.world,
        &engine.resources,
        person,
        0,
        (15, 15),
        &model
    ));
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(engine.resources.chieftain.decisions[&(0, agent)], before);
    let elapsed = run_until(&mut engine, 80, |e| e.world.get::<&Job>(person).is_ok());
    assert!(elapsed > 0 && elapsed < 80, "guards must walk: {elapsed}");
    for guard in guards {
        assert!(tile_of(&engine, guard).0 >= 11);
    }
    let actual = &engine.resources.chieftain.decisions[&(0, agent)];
    assert_eq!(actual.evaluation().band, predicted.evaluation.band);
    assert_eq!(actual.inputs().get(Term::Risk), 200);
    assert_eq!(actual.evaluation().score, predicted.evaluation.score);
}

#[test]
fn guard_loss_interrupts_accept_hold_and_preserves_manual_order() {
    let (mut engine, person, agent, guards) = fixture();
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    assert!(run_until(&mut engine, 80, |e| e.world.get::<&Job>(person).is_ok()) < 80);
    let id = engine.world.get::<&Agent>(guards[0]).unwrap().id;
    assert!(
        submit(
            &mut engine,
            Command::DraftMove {
                agent: id,
                x: 2,
                y: 2
            }
        )
        .accepted
    );
    engine.tick();
    assert!(engine.world.get::<&OrderEscort>(guards[0]).is_err());
    assert_eq!(
        engine.world.get::<&Drafted>(guards[0]).unwrap().order,
        DraftOrder::MoveTo((2, 2))
    );
    assert!(engine.world.get::<&Drafted>(guards[1]).is_err());
    assert!(engine.world.get::<&Job>(person).is_err());
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        Band::Delay
    );
}

#[test]
fn defenders_attack_real_predators_and_release_on_expiry() {
    let (mut engine, person, agent, guards) = fixture();
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    assert!(run_until(&mut engine, 80, |e| e.world.get::<&Job>(person).is_ok()) < 80);
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Hunt;
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    for guard in guards {
        assert_eq!(
            engine.world.get::<&Drafted>(guard).unwrap().order,
            DraftOrder::Attack(Fighter::Animal(900))
        );
    }
    engine.resources.current_tick = u64::MAX;
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    for guard in guards {
        assert!(engine.world.get::<&Drafted>(guard).is_err());
        assert!(engine.world.get::<&OrderEscort>(guard).is_err());
    }
}

#[test]
fn unarmed_busy_dead_and_excused_people_are_ineligible() {
    for case in ["unarmed", "sleeping", "dead", "child", "rest", "return"] {
        let (mut engine, _, agent, guards) = fixture();
        match case {
            "unarmed" => {
                engine.world.remove_one::<Tool>(guards[0]).unwrap();
            }
            "sleeping" => {
                engine
                    .world
                    .insert_one(
                        guards[0],
                        AgentState::Consuming {
                            target: sim_core::components::TargetKind::Sleep,
                        },
                    )
                    .unwrap();
            }
            "dead" => {
                engine
                    .world
                    .get::<&mut sim_core::components::BodyHealth>(guards[0])
                    .unwrap()
                    .hp = 0.0;
            }
            "child" => {
                engine
                    .world
                    .insert_one(guards[0], sim_core::components::Child { born_tick: 0 })
                    .unwrap();
            }
            "rest" => {
                engine
                    .world
                    .insert_one(
                        guards[0],
                        sim_core::colony::chieftain::OrderRest {
                            order: 0,
                            slept: false,
                        },
                    )
                    .unwrap();
            }
            "return" => {
                engine
                    .world
                    .insert_one(
                        guards[0],
                        sim_core::colony::chieftain::OrderReturn { home: (1, 1) },
                    )
                    .unwrap();
            }
            _ => unreachable!(),
        }
        assert!(
            !submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted,
            "{case}"
        );
        assert_eq!(engine.world.query::<&OrderEscort>().iter().count(), 0);
    }
}

#[test]
fn command_replay_optional_component_and_empty_archetype_roundtrip() {
    let (mut engine, _, agent, guards) = native_fixture();
    let start = save::save(&mut engine).unwrap();
    let mut replay = save::load(&start).unwrap();
    let command = Command::OrderEscorts { order: 0, agent };
    let json = sim_test::probe::colony::command_json(0, &command);
    assert_eq!(
        sim_test::probe::colony::resolve(&engine, &json, &mut Vec::new()).unwrap(),
        vec![command.clone()]
    );
    assert!(submit(&mut engine, command.clone()).accepted);
    assert!(submit(&mut replay, command).accepted);
    let saved = save::save(&mut engine).unwrap();
    assert_eq!(saved, save::save(&mut replay).unwrap());
    let mut loaded = save::load(&saved).unwrap();
    assert_eq!(saved, save::save(&mut loaded).unwrap());
    for guard in guards {
        engine.world.remove_one::<OrderEscort>(guard).unwrap();
    }
    let removed = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&removed).unwrap();
    assert_eq!(removed, save::save(&mut loaded).unwrap());
}

#[test]
fn unfinished_pair_does_not_repeat_public_refusal() {
    let (mut engine, person, agent, guards) = fixture();
    engine.world.get::<&mut Sleep>(person).unwrap().fatigue = 100.0;
    engine
        .world
        .insert_one(
            person,
            sim_core::colony::people::Mood {
                value: 0,
                ..Default::default()
            },
        )
        .unwrap();
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let held = engine.resources.chieftain.decisions[&(0, agent)].clone();
    assert_eq!(held.evaluation().band, Band::Refuse);
    let refusals = |e: &SimEngine| {
        e.resources
            .chronicle
            .entries()
            .iter()
            .filter(|row| row.kind == sim_core::chronicle::ChronicleKind::OrderRefused)
            .count()
    };
    let count = refusals(&engine);
    assert_eq!(count, 1);
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    let guard = engine.world.get::<&Agent>(guards[0]).unwrap().id;
    assert!(
        submit(
            &mut engine,
            Command::SetDrafted {
                agent: guard,
                drafted: false
            }
        )
        .accepted
    );
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    assert_eq!(engine.resources.chieftain.decisions[&(0, agent)], held);
    assert_eq!(refusals(&engine), count);
}

#[test]
fn active_defenders_retarget_next_owned_unreserved_resource() {
    let (mut engine, _, agent, guards) = fixture();
    plant(&mut engine, (25, 25), 4);
    engine
        .resources
        .colony
        .designations
        .insert((25, 25), sim_core::colony::Designation::Chop);
    if let sim_core::colony::chieftain::OrderKind::WorkZone { tiles, .. } =
        &mut engine.resources.chieftain.orders.get_mut(&0).unwrap().kind
    {
        tiles.push((25, 25));
    }
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    engine.resources.colony.designations.remove(&(15, 15));
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    for guard in guards {
        assert_eq!(
            engine.world.get::<&OrderEscort>(guard).unwrap().post,
            (25, 25)
        );
    }
}

#[test]
fn real_combat_damages_a_threat_before_expiry() {
    let (mut engine, _, agent, _) = fixture();
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Hunt;
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    let mut movement = sim_systems::runtime::agent::AgentMovementSystem::new();
    let mut combat = sim_systems::runtime::combat::CombatSystem;
    for tick in 1..120 {
        engine.resources.current_tick = tick;
        movement.tick(&mut engine.world, &mut engine.resources);
        DraftSystem.tick(&mut engine.world, &mut engine.resources);
        combat.tick(&mut engine.world, &mut engine.resources);
        if engine
            .resources
            .colony
            .wildlife
            .animals
            .get(&900)
            .is_none_or(|animal| animal.hp < 100)
        {
            return;
        }
    }
    panic!("escort draft attacks must actually damage the predator");
}

fn native_fixture() -> (SimEngine, hecs::Entity, u64, [hecs::Entity; 2]) {
    use sim_core::colony::{people::Mood, Skills, WorkType};
    use sim_core::components::{Child, Hunger, Position, Thirst};
    let mut engine = sim_test::colony_engine(100);
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect();
    people.sort_unstable_by_key(|r| r.0);
    let adults: Vec<_> = people
        .iter()
        .copied()
        .filter(|(_, e)| engine.world.get::<&Child>(*e).is_err())
        .collect();
    let (agent, person) = adults[0];
    let guards = [adults[1].1, adults[2].1];
    for (id, e) in people {
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        if id == agent {
            priorities.levels[WorkType::Chop.code() as usize] = 1;
        }
        engine.world.insert_one(e, priorities).unwrap();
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
                && tile.0.abs_diff(tree.0).max(tile.1.abs_diff(tree.1)) == 10
        })
        .unwrap();
    for e in [person, guards[0], guards[1]] {
        engine
            .world
            .insert_one(e, Position::new(origin.0, origin.1))
            .unwrap();
        engine.world.insert_one(e, AgentState::Idle).unwrap();
        engine.world.get::<&mut Sleep>(e).unwrap().fatigue = 0.0;
        engine.world.get::<&mut Hunger>(e).unwrap().value = 0.0;
        engine.world.get::<&mut Thirst>(e).unwrap().value = 0.0;
        engine
            .world
            .insert_one(
                e,
                Mood {
                    value: 500,
                    ..Default::default()
                },
            )
            .unwrap();
        engine.world.insert_one(e, Skills::default()).unwrap();
    }
    engine
        .world
        .insert_one(person, Temperament::from_axes([500, 500, 500, 500]))
        .unwrap();
    for guard in guards {
        if let Ok(old) = engine.world.remove_one::<Tool>(guard) {
            engine
                .resources
                .colony
                .item_ledger
                .consume(old.item.kind, 1);
        }
        engine
            .world
            .insert_one(
                guard,
                Tool {
                    item: ItemSpec::raw(ItemKind::Spear, None),
                    uses: 0,
                },
            )
            .unwrap();
        engine
            .resources
            .colony
            .item_ledger
            .create(ItemKind::Spear, 1);
    }
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Rest { steps: 1000 },
            pos: tree,
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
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
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        Band::Delay
    );
    assert!(order_escorts::available(
        &engine.world,
        &engine.resources,
        0,
        agent
    ));
    (engine, person, agent, guards)
}

#[test]
fn native_escorts_save_replay_tick_continuity_and_optional_ui_fixture() {
    let (mut engine, person, agent, _) = native_fixture();
    let model = Model::authored().unwrap();
    let held = &engine.resources.chieftain.decisions[&(0, agent)];
    let prediction = model
        .remedies(held.inputs(), &[], true)
        .unwrap()
        .into_iter()
        .find(|p| p.remedy == Remedy::Escorts)
        .unwrap();
    let before = save::save(&mut engine).unwrap();
    if let Ok(path) = std::env::var("M2_ESCORT_FIXTURE_OUT") {
        std::fs::write(&path, &before).unwrap();
        println!(
            "ESCORT_FIXTURE order=0 agent={agent} predicted_band={:?} predicted_w={} path={path}",
            prediction.evaluation.band, prediction.evaluation.score
        );
    }
    let mut replay = save::load(&before).unwrap();
    let command = Command::OrderEscorts { order: 0, agent };
    assert!(submit(&mut engine, command.clone()).accepted);
    assert!(submit(&mut replay, command).accepted);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut replay).unwrap()
    );
    let saved = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&saved).unwrap();
    assert_eq!(saved, save::save(&mut loaded).unwrap());
    let mut accepted = false;
    for _ in 0..180 {
        engine.tick();
        loaded.tick();
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut loaded).unwrap()
        );
        if engine.world.get::<&Job>(person).is_ok()
            && engine.resources.chieftain.decisions[&(0, agent)]
                .evaluation()
                .band
                == prediction.evaluation.band
        {
            accepted = true;
        }
    }
    assert!(
        accepted,
        "native colony must actually admit the escorted job"
    );
}

#[test]
fn occupied_nearer_post_is_skipped_for_an_available_owned_target() {
    let (mut engine, _, agent, guards) = fixture();
    plant(&mut engine, (25, 25), 4);
    engine
        .resources
        .colony
        .designations
        .insert((25, 25), sim_core::colony::Designation::Chop);
    if let sim_core::colony::chieftain::OrderKind::WorkZone { tiles, .. } =
        &mut engine.resources.chieftain.orders.get_mut(&0).unwrap().kind
    {
        tiles.push((25, 25));
    }
    let other = worker(&mut engine, 14, 15);
    let other_id = engine.world.get::<&Agent>(other).unwrap().id;
    let job = Job {
        kind: sim_core::colony::JobKind::Chop { tree: (15, 15) },
        stage: sim_core::colony::JobStage::ToSource,
        taken_at: 0,
        amount: 0,
        item: ItemKind::Log,
        material: None,
        fetch: None,
        best_distance: 1,
        progress_tick: 0,
    };
    engine.world.insert_one(other, job).unwrap();
    engine
        .resources
        .colony
        .reservations
        .insert(sim_core::colony::ReserveKey::Tree((15, 15)), other_id);
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    for guard in guards {
        assert_eq!(
            engine.world.get::<&OrderEscort>(guard).unwrap().post,
            (25, 25)
        );
    }
    sim_systems::runtime::jobs::invariants::check(&engine.world, &engine.resources).unwrap();
}

#[test]
fn increased_effective_risk_interrupts_accept_hold_with_both_guards_present() {
    let (mut engine, person, agent, _) = fixture();
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    assert!(run_until(&mut engine, 80, |e| e.world.get::<&Job>(person).is_ok()) < 80);
    let held = engine.resources.chieftain.decisions[&(0, agent)].clone();
    let model = Model::authored().unwrap();
    assert_eq!(held.evaluation().band, Band::Accept);
    assert!(!held.review_due(&model, engine.resources.current_tick));
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Hunt;
    assert!(order_escorts::protected(
        &engine.world,
        &engine.resources,
        person,
        0,
        (15, 15),
        &model
    ));
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let actual = &engine.resources.chieftain.decisions[&(0, agent)];
    assert_eq!(actual.inputs().get(Term::Risk), 500);
    assert_eq!(actual.evaluation().band, Band::Delay);
    assert!(engine.world.get::<&Job>(person).is_err());
    sim_systems::runtime::jobs::invariants::check(&engine.world, &engine.resources).unwrap();
}

#[test]
fn returning_to_guard_post_stops_outgoing_attacks_but_preserves_incoming_fights() {
    let (mut engine, _, agent, guards) = fixture();
    assert!(submit(&mut engine, Command::OrderEscorts { order: 0, agent }).accepted);
    for guard in guards {
        let mut p = engine
            .world
            .get::<&mut sim_core::components::Position>(guard)
            .unwrap();
        p.x = 15;
        p.y = 15;
    }
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Hunt;
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    let guard_ids: Vec<_> = guards
        .iter()
        .map(|e| engine.world.get::<&Agent>(*e).unwrap().id)
        .collect();
    for id in &guard_ids {
        assert!(engine
            .resources
            .colony
            .fights
            .contains_key(&(Fighter::Person(*id), Fighter::Animal(900))));
    }
    let incoming = (Fighter::Animal(900), Fighter::Person(guard_ids[0]));
    engine.resources.colony.fights.insert(
        incoming,
        sim_core::colony::wildlife::Fight {
            progress: 0,
            ticks: 100,
            damage: 1,
            hits_left: 0,
            quarrel: None,
        },
    );
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Rest { steps: 100 };
    DraftSystem.tick(&mut engine.world, &mut engine.resources);
    for (guard, id) in guards.iter().zip(guard_ids.iter()) {
        assert_eq!(
            engine.world.get::<&Drafted>(*guard).unwrap().order,
            DraftOrder::MoveTo((15, 15))
        );
        assert!(!engine
            .resources
            .colony
            .fights
            .keys()
            .any(|(attacker, _)| *attacker == Fighter::Person(*id)));
    }
    assert!(engine.resources.colony.fights.contains_key(&incoming));
}
