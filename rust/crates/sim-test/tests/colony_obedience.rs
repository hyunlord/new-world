//! Live-component will adapter and species-backed task danger regressions.
use sim_core::colony::obedience::{Band, Model, Term};
use sim_core::colony::people::Mood;
use sim_core::colony::wildlife::{Animal, AnimalKind, AnimalState};
use sim_core::colony::SkillKind;
use sim_core::components::{Sleep, Temperament};
use sim_systems::runtime::jobs::obedience::{candidate_inputs, site_risk};

#[test]
fn real_components_differ_by_fear_and_predator_state_without_mutating_needs() {
    let mut engine = sim_test::colony_engine(100);
    let model = Model::authored().unwrap();
    let animal = Animal {
        id: 900,
        kind: AnimalKind::from_name("wolf").unwrap(),
        hp: 100,
        state: AnimalState::Hunt,
        pos: (10, 10),
        pack: None,
        born_tick: 0,
        path: vec![],
        goal: None,
        home: None,
    };
    engine.resources.colony.wildlife.animals.clear();
    engine
        .resources
        .colony
        .wildlife
        .animals
        .insert(animal.id, animal);
    let low = engine.world.spawn((
        Temperament::from_axes([500, 0, 500, 500]),
        Sleep::new(0.0, 0.0),
        Mood::default(),
    ));
    let high = engine.world.spawn((
        Temperament::from_axes([500, 1000, 500, 500]),
        Sleep::new(0.0, 0.0),
        Mood::default(),
    ));
    let inputs = |entity| {
        candidate_inputs(
            &engine.world,
            &engine.resources,
            &model,
            entity,
            SkillKind::ALL[0],
            (10, 10),
            false,
        )
        .unwrap()
    };
    let low_w = model.evaluate(inputs(low)).unwrap();
    let high_w = model.evaluate(inputs(high)).unwrap();
    assert_eq!((low_w.score, low_w.band), (57500, Band::Delay));
    assert_eq!((high_w.score, high_w.band), (27500, Band::Petition));
    assert_eq!(engine.world.get::<&Sleep>(high).unwrap().fatigue, 0.0);
    assert_eq!(site_risk(&engine.resources, &model, (1000, 1000)), 0);
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Wander;
    assert_eq!(site_risk(&engine.resources, &model, (10, 10)), 700);
    engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap()
        .state = AnimalState::Retreat;
    assert_eq!(site_risk(&engine.resources, &model, (10, 10)), 0);
    let animal = engine
        .resources
        .colony
        .wildlife
        .animals
        .get_mut(&900)
        .unwrap();
    animal.state = AnimalState::Attack { target: 1 };
    animal.hp = 0;
    assert_eq!(site_risk(&engine.resources, &model, (10, 10)), 0);
}

#[test]
fn ration_is_applied_once_and_missing_resident_is_not_a_will_band() {
    let mut engine = sim_test::colony_engine(100);
    let model = Model::authored().unwrap();
    let entity = engine.world.spawn((Sleep::new(20.0, 0.0), Mood::default()));
    let inputs = candidate_inputs(
        &engine.world,
        &engine.resources,
        &model,
        entity,
        SkillKind::ALL[0],
        (0, 0),
        true,
    )
    .unwrap();
    assert_eq!(inputs.get(Term::Reward), 500);
    assert_eq!(inputs.get(Term::Fatigue), 200);
    engine.world.despawn(entity).unwrap();
    assert!(candidate_inputs(
        &engine.world,
        &engine.resources,
        &model,
        entity,
        SkillKind::ALL[0],
        (0, 0),
        false
    )
    .is_err());
}

fn ordered_resident() -> (sim_engine::SimEngine, hecs::Entity, u64, (u32, u32)) {
    use sim_core::colony::chieftain::ReturnCondition;
    use sim_core::colony::{Command, ItemKind};
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let (entity, id) = engine
        .world
        .query::<&sim_core::components::Agent>()
        .iter()
        .map(|(entity, a)| (entity, a.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    let tile = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .unwrap();
    assert!(
        sim_systems::commands::submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Log,
                min: tile,
                max: tile,
                workers: 1,
                days: 2,
                return_when: ReturnCondition::DaysElapsed,
            }
        )
        .accepted
    );
    engine
        .world
        .insert(
            entity,
            (
                Sleep::new(60.0, 0.0),
                Mood::default(),
                sim_core::colony::Skills::default(),
            ),
        )
        .unwrap();
    (engine, entity, id, tile)
}

#[test]
fn offered_delay_keeps_deadline_without_reservations_and_survives_save() {
    use sim_core::colony::JobKind;
    use sim_systems::runtime::jobs::obedience::admit;
    let (mut engine, entity, id, tree) = ordered_resident();
    let offer = JobKind::Chop { tree };
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    let held = &engine.resources.chieftain.decisions[&(0, id)];
    assert_eq!(held.evaluation().band, Band::Delay);
    let ready = held.ready_at();
    assert!(ready > 0);
    assert!(engine.resources.colony.reservations.is_empty());
    engine.resources.current_tick = ready - 1;
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 61.0;
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, id)].ready_at(),
        ready
    );
    let bytes = sim_systems::save::save(&mut engine).unwrap();
    let mut restored = sim_systems::save::load(&bytes).unwrap();
    assert_eq!(restored.resources.chieftain, engine.resources.chieftain);
    let restored_entity = restored
        .world
        .query::<&sim_core::components::Agent>()
        .iter()
        .find(|(_, a)| a.id == id)
        .map(|(e, _)| e)
        .unwrap();
    restored.resources.current_tick = ready;
    assert!(admit(
        &mut restored.world,
        &mut restored.resources,
        restored_entity,
        0,
        offer,
        tree
    ));
    assert!(restored.resources.colony.reservations.is_empty());
}

#[test]
fn accepted_offer_holds_then_rechecks_real_changed_inputs() {
    use sim_core::colony::JobKind;
    use sim_systems::runtime::jobs::obedience::admit;
    let (mut engine, entity, id, tree) = ordered_resident();
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 0.0;
    let offer = JobKind::Chop { tree };
    assert!(admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    let accepted = engine.resources.chieftain.decisions[&(0, id)].clone();
    assert_eq!(accepted.evaluation().band, Band::Accept);
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 100.0;
    engine.world.get::<&mut Mood>(entity).unwrap().value = 0;
    engine.resources.current_tick = accepted.held_until() - 1;
    assert!(admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    assert_eq!(engine.resources.chieftain.decisions[&(0, id)], accepted);
    engine.resources.current_tick = accepted.held_until();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, id)]
            .evaluation()
            .band,
        Band::Refuse
    );
    assert!(engine.resources.colony.reservations.is_empty());
    // No caller-side fake remedy: actual recovered components change the next offer.
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 20.0;
    engine.world.get::<&mut Mood>(entity).unwrap().value = 500;
    assert!(admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
}

mod colony_support;

#[test]
fn live_order_delay_reserves_nothing_then_scales_actual_chopping() {
    use colony_support::{job_of, job_world, plant, tick_checked, worker};
    use sim_core::colony::{chieftain::ReturnCondition, Command, ItemKind, JobStage};
    let mut engine = job_world(24, 24);
    let person = worker(&mut engine, 2, 2);
    engine
        .world
        .insert(person, (Sleep::new(45.0, 0.0), Mood::default()))
        .unwrap();
    let id = engine
        .world
        .get::<&sim_core::components::Agent>(person)
        .unwrap()
        .id;
    let tree = (4, 4);
    plant(&mut engine, tree, 4);
    assert!(
        sim_systems::commands::submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Log,
                min: tree,
                max: tree,
                workers: 1,
                days: 2,
                return_when: ReturnCondition::DaysElapsed,
            }
        )
        .accepted
    );
    tick_checked(&mut engine);
    let held = engine
        .resources
        .chieftain
        .decisions
        .get(&(0, id))
        .expect("feasible offer evaluated");
    assert_eq!(held.evaluation().band, Band::Delay);
    assert!(job_of(&engine, person).is_none());
    assert!(engine.resources.colony.reservations.is_empty());
    let ready = held.ready_at();
    let mut working = 0;
    for _ in 0..500 {
        if matches!(
            job_of(&engine, person).map(|j| j.stage),
            Some(JobStage::Working { .. })
        ) {
            working += 1;
        }
        tick_checked(&mut engine);
        if engine.current_tick() < ready {
            assert!(job_of(&engine, person).is_none());
            assert!(engine.resources.colony.reservations.is_empty());
        }
        if !engine.resources.colony.trees.contains_key(&tree) {
            break;
        }
    }
    assert!(
        !engine.resources.colony.trees.contains_key(&tree),
        "delayed order never finished"
    );
    // The M1 90-unit chop needs 128 or 129 working ticks at authored 700 permille.
    assert!(
        (128..=129).contains(&working),
        "actual working ticks={working}"
    );
    assert_eq!(engine.resources.colony.ground_total(ItemKind::Log), 4);
    assert!(engine.resources.colony.reservations.is_empty());
}

#[test]
fn public_refusal_affects_only_nearby_witnesses_once_across_save_load() {
    use sim_core::colony::JobKind;
    use sim_core::components::{Agent, Position};
    use sim_systems::runtime::jobs::obedience::admit;
    let (mut engine, entity, id, tree) = ordered_resident();
    engine.world.get::<&mut Position>(entity).unwrap().x = 10;
    engine.world.get::<&mut Position>(entity).unwrap().y = 10;
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 100.0;
    engine.world.get::<&mut Mood>(entity).unwrap().value = 0;
    // Existing residents, including the exact Chebyshev boundary and one beyond it.
    let mut others: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .filter(|(_, a)| a.id != id)
        .map(|(e, a)| (a.id, e))
        .collect();
    others.sort_by_key(|row| row.0);
    let witnesses: Vec<_> = others.iter().take(3).copied().collect();
    assert_eq!(witnesses.len(), 3);
    for (i, &(_, e)) in witnesses.iter().enumerate() {
        let pos = if i == 2 {
            Position::new(19, 10)
        } else {
            Position::new(18, 18)
        };
        engine.world.insert(e, (pos, Mood::default())).unwrap();
    }
    // Adults at world creation have no Mood until the hourly offset-7 pass.
    engine.world.remove_one::<Mood>(witnesses[1].1).unwrap();
    let offer = JobKind::Chop { tree };
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        offer,
        tree
    ));
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, id)]
            .evaluation()
            .band,
        Band::Refuse
    );
    for (i, &(_, e)) in witnesses.iter().enumerate() {
        assert_eq!(
            engine.world.get::<&Mood>(e).unwrap().value,
            if i == 2 { 500 } else { 475 }
        );
    }
    assert_eq!(engine.world.get::<&Mood>(entity).unwrap().value, 0);
    let count = |e: &sim_engine::SimEngine| {
        e.resources
            .chronicle
            .entries()
            .iter()
            .filter(|entry| entry.kind == sim_core::chronicle::ChronicleKind::OrderRefused)
            .count()
    };
    assert_eq!(count(&engine), 1);
    let event = engine.resources.chronicle.entries().last().unwrap();
    assert_eq!(event.subject, Some(id));
    assert_eq!(
        event.value,
        i64::from(
            engine.resources.chieftain.decisions[&(0, id)]
                .evaluation()
                .score
        )
    );
    assert!(event.cause >= 2);
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 99.0;
    for tick in [1, 10, 100] {
        engine.resources.current_tick = tick;
        assert!(!admit(
            &mut engine.world,
            &mut engine.resources,
            entity,
            0,
            offer,
            tree
        ));
    }
    assert_eq!(
        engine.world.get::<&Mood>(witnesses[0].1).unwrap().value,
        475
    );
    let bytes = sim_systems::save::save(&mut engine).unwrap();
    let mut restored = sim_systems::save::load(&bytes).unwrap();
    let e = restored
        .world
        .query::<&Agent>()
        .iter()
        .find(|(_, a)| a.id == id)
        .unwrap()
        .0;
    assert!(!admit(
        &mut restored.world,
        &mut restored.resources,
        e,
        0,
        offer,
        tree
    ));
    assert_eq!(sim_systems::save::save(&mut restored).unwrap(), bytes);
    assert_eq!(count(&restored), 1);
    restored.world.get::<&mut Sleep>(e).unwrap().fatigue = 0.0;
    restored.world.get::<&mut Mood>(e).unwrap().value = 500;
    assert!(admit(
        &mut restored.world,
        &mut restored.resources,
        e,
        0,
        offer,
        tree
    ));
    restored.resources.current_tick += 100;
    restored.world.get::<&mut Sleep>(e).unwrap().fatigue = 100.0;
    restored.world.get::<&mut Mood>(e).unwrap().value = 0;
    assert!(!admit(
        &mut restored.world,
        &mut restored.resources,
        e,
        0,
        offer,
        tree
    ));
    assert_eq!(count(&restored), 2);
}

#[test]
fn rested_resident_refuses_predator_order_for_map_feedback() {
    let (mut engine, entity, id, tree) = ordered_resident();
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 0.0;
    engine.world.get::<&mut Mood>(entity).unwrap().value = 0;
    engine
        .world
        .insert_one(entity, Temperament::from_axes([500, 1000, 500, 500]))
        .unwrap();
    engine.resources.colony.wildlife.animals.insert(
        900,
        Animal {
            id: 900,
            kind: AnimalKind::from_name("wolf").unwrap(),
            hp: 100,
            state: AnimalState::Hunt,
            pos: tree,
            pack: None,
            born_tick: 0,
            path: vec![],
            goal: None,
            home: None,
        },
    );
    assert!(!sim_systems::runtime::jobs::obedience::admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        sim_core::colony::JobKind::Chop { tree },
        tree,
    ));
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, id)]
            .evaluation()
            .band,
        Band::Refuse
    );
    let view = sim_bridge::ffi::chieftain::collect_chieftain(&engine);
    let row = &view.orders[0].decisions[0];
    assert_eq!(row.agent_id, id);
    assert!(
        row.hold_reason.is_empty(),
        "refusal must not be hidden by a current need hold"
    );
    if let Ok(path) = std::env::var("M2_MAP_REFUSAL_FIXTURE_OUT") {
        std::fs::write(path, sim_systems::save::save(&mut engine).unwrap()).unwrap();
    }
}
