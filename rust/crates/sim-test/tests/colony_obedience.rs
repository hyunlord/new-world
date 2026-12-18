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
