//! Real-engine chieftain bridge contracts and a diagnostic thirty-resident danger comparison.
mod colony_support;
mod spine_support;

use sim_bridge::ffi::chieftain::{
    collect_chieftain, submit_build, submit_food, submit_mode, submit_ration, submit_rest,
    submit_zone,
};
use sim_core::colony::obedience::{Band, Model, Term};
use sim_core::colony::people::Mood;
use sim_core::colony::wildlife::{Animal, AnimalKind, AnimalState};
use sim_core::colony::{ItemKind, Job, JobKind, JobStage, SkillKind, Skills};
use sim_core::components::{Agent, AgentState, Sleep, TargetKind, Temperament};
use sim_engine::SimEngine;
use sim_systems::runtime::jobs::obedience::{admit, candidate_inputs};
use sim_systems::{commands::submit, save};

fn tree(engine: &SimEngine) -> (u32, u32) {
    engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .expect("fixture has a reachable tree")
}

fn rectangle(tile: (u32, u32)) -> (i32, i32, i32, i32) {
    let x = i32::try_from(tile.0).unwrap();
    let y = i32::try_from(tile.1).unwrap();
    (x, y, x, y)
}

#[test]
fn bridge_order_commands_preserve_parameters_and_replay_saved_world() {
    let mut engine = spine_support::scene();
    let initial_records = engine.resources.colony.command_log.len();
    assert!(submit_mode(&mut engine, false).accepted);
    assert!(submit_mode(&mut engine, true).accepted);
    assert!(submit_food(&mut engine, 6, 3).accepted);
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 3, 2, 40).accepted);
    let anchor = spine_support::anchor(&engine, "log_house");
    assert!(
        submit_build(
            &mut engine,
            "log_house",
            (
                i32::try_from(anchor.0).unwrap(),
                i32::try_from(anchor.1).unwrap()
            ),
            0,
            "",
            2,
            4,
        )
        .accepted
    );
    assert_eq!(
        engine.resources.colony.command_log.len(),
        initial_records + 5
    );
    let view = collect_chieftain(&engine);
    assert!(view.enabled);
    assert_eq!(view.orders.len(), 3);
    for row in &view.orders {
        assert_eq!(row.order, engine.resources.chieftain.orders[&row.id]);
        assert!(row.decisions.is_empty());
    }
    let mut replay = spine_support::scene();
    for record in &engine.resources.colony.command_log[initial_records..] {
        assert_eq!(submit(&mut replay, record.command.clone()), record.result);
    }
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut replay).unwrap()
    );
}

#[test]
fn invalid_bridge_numbers_and_resource_names_never_change_the_world() {
    let mut engine = sim_test::colony_engine(100);
    let before = save::save(&mut engine).unwrap();
    for value in [-1, i64::MAX] {
        assert!(!submit_food(&mut engine, value, 3).accepted);
        assert!(!submit_food(&mut engine, 6, value).accepted);
        assert!(!submit_zone(&mut engine, "log", (1, 1, 2, 2), value, 2, 0).accepted);
        assert!(!submit_zone(&mut engine, "log", (1, 1, 2, 2), 3, value, 0).accepted);
        assert!(!submit_zone(&mut engine, "log", (1, 1, 2, 2), 3, 2, value).accepted);
        assert!(!submit_build(&mut engine, "log_house", (1, 1), value, "", 2, 4).accepted);
    }
    assert!(!submit_zone(&mut engine, "missing-resource", (1, 1, 2, 2), 3, 2, 0).accepted);
    assert!(!submit_zone(&mut engine, "log", (-1, 1, 2, 2), 3, 2, 0).accepted);
    assert!(!submit_build(&mut engine, "log_house", (-1, 1), 0, "", 2, 4).accepted);
    assert_eq!(save::save(&mut engine).unwrap(), before);
}

#[test]
fn collector_preserves_actual_admission_terms_deadlines_and_read_only_state() {
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    let (entity, id) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (entity, agent.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    // Controlled need fixture; the production admission function creates the decision.
    engine
        .world
        .insert(
            entity,
            (Sleep::new(60.5, 0.0), Mood::default(), Skills::default()),
        )
        .unwrap();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile,
    ));
    let held = engine.resources.chieftain.decisions[&(0, id)].clone();
    assert_eq!(held.evaluation().band, Band::Delay);
    assert_eq!(held.evaluation().score, 57375);
    assert_eq!(held.evaluation().top_terms()[0], (Term::Fatigue, -15125));
    let before = save::save(&mut engine).unwrap();
    let fingerprint = sim_test::probe::colony::colony_fingerprint(&engine);
    let view = collect_chieftain(&engine);
    assert_eq!(view.orders.len(), 1);
    let row = &view.orders[0].decisions[0];
    assert_eq!(row.agent_id, id);
    assert_eq!(row.held, held);
    assert!(
        !row.active,
        "held approval is not proof of an owned physical job"
    );
    let model = Model::authored().unwrap();
    for remedy in &row.remedies {
        assert_eq!(model.evaluate(remedy.inputs).unwrap(), remedy.evaluation);
        assert_eq!(
            remedy.delta,
            remedy.evaluation.score - held.evaluation().score
        );
    }
    assert_eq!(
        sim_test::probe::colony::colony_fingerprint(&engine),
        fingerprint
    );
    assert_eq!(save::save(&mut engine).unwrap(), before);
    let restored = save::load(&before).unwrap();
    let after = collect_chieftain(&restored);
    assert_eq!(after.orders[0].decisions[0].held, held);
}

#[test]
fn thirty_founders_same_danger_table_uses_real_temperaments_without_assignment_claims() {
    let seed = 100;
    let mut engine = sim_systems::worldgen::build_world_with(
        &sim_systems::worldgen::WorldGenConfig::colony_stress(seed, 30, 192),
        sim_core::rules::WorldRules::colony(seed),
    );
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 3, 2, 0).accepted);
    // One controlled predator gives every candidate the identical task-site danger.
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
    let mut residents: Vec<_> = engine
        .world
        .query::<(&Agent, &Temperament)>()
        .iter()
        .map(|(entity, (agent, temperament))| (agent.id, entity, temperament.ha))
        .collect();
    residents.sort_by_key(|row| row.0);
    assert_eq!(residents.len(), 30);
    let model = Model::authored().unwrap();
    let before = save::save(&mut engine).unwrap();
    let mut fears = std::collections::BTreeSet::new();
    let mut risks = std::collections::BTreeSet::new();
    println!("M2_W_TABLE scope=candidate_comparison seed={seed} founders=30 controlled_predator=Hunt assigned=false");
    for (id, entity, fear) in residents {
        let inputs = candidate_inputs(
            &engine.world,
            &engine.resources,
            &model,
            entity,
            SkillKind::Chop,
            tile,
            false,
        )
        .unwrap();
        assert_eq!(inputs.get(Term::Fear), fear);
        let evaluation = model.evaluate(inputs).unwrap();
        let neutral_fear = model
            .evaluate(inputs.with(Term::Fear, 500).unwrap())
            .unwrap();
        let risk_index = Term::Risk as usize;
        assert_eq!(
            evaluation.score - neutral_fear.score,
            evaluation.contributions[risk_index] - neutral_fear.contributions[risk_index]
        );
        fears.insert(fear);
        risks.insert(inputs.get(Term::Risk));
        println!("M2_W_ROW agent={id} fear={fear} risk={} fatigue={} discontent={} fit={} score_milli={} band={:?} risk_term={} fear_only_delta={}",
            inputs.get(Term::Risk), inputs.get(Term::Fatigue), inputs.get(Term::Discontent), inputs.get(Term::Fit),
            evaluation.score, evaluation.band, evaluation.contributions[risk_index], evaluation.score - neutral_fear.score);
    }
    assert!(fears.len() > 1);
    assert_eq!(risks, std::collections::BTreeSet::from([1000]));
    assert!(engine.resources.chieftain.decisions.is_empty());
    assert_eq!(save::save(&mut engine).unwrap(), before);
}

#[test]
fn bridge_rest_command_exposes_real_pending_state_and_rejects_stale_actions() {
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    let (entity, id) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (entity, agent.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    engine
        .world
        .insert(
            entity,
            (Sleep::new(60.5, 0.0), Mood::default(), Skills::default()),
        )
        .unwrap();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    let before = collect_chieftain(&engine);
    assert!(before.orders[0].decisions[0].rest_available);
    assert!(!before.orders[0].decisions[0].rest_pending);
    let bytes = save::save(&mut engine).unwrap();
    assert!(!submit_rest(&mut engine, -1, id as i64).accepted);
    assert!(!submit_rest(&mut engine, 0, -1).accepted);
    assert_eq!(save::save(&mut engine).unwrap(), bytes);
    assert!(submit_rest(&mut engine, 0, id as i64).accepted);
    assert_eq!(engine.world.get::<&Sleep>(entity).unwrap().fatigue, 60.5);
    let after = collect_chieftain(&engine);
    assert!(!after.orders[0].decisions[0].rest_available);
    assert!(after.orders[0].decisions[0].rest_pending);
    assert_eq!(after.orders[0].decisions[0].hold_reason, "rest_first");
    assert!(!submit_rest(&mut engine, 0, id as i64).accepted);
    let restored = save::load(&save::save(&mut engine).unwrap()).unwrap();
    assert_eq!(collect_chieftain(&restored), after);
}

#[test]
fn current_holds_are_separate_from_saved_will_and_clear_without_mutating_reads() {
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    let (entity, id) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (entity, agent.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    engine
        .world
        .insert(
            entity,
            (
                Sleep::new(60.5, 0.0),
                Mood::default(),
                Skills::default(),
                AgentState::Idle,
            ),
        )
        .unwrap();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    let held = engine.resources.chieftain.decisions[&(0, id)].clone();
    engine
        .world
        .insert(
            entity,
            (
                Sleep::new(0.0, 0.0),
                sim_core::components::Hunger::new(0.0, 0.0),
                sim_core::components::Thirst::new(0.0, 0.0),
            ),
        )
        .unwrap();
    for (target, reason) in [
        (TargetKind::Food, "food"),
        (TargetKind::Water, "water"),
        (TargetKind::Sleep, "sleep"),
        (TargetKind::GatherFood, "commitment"),
        (TargetKind::Activity, ""),
    ] {
        for state in [
            AgentState::Seeking { target },
            AgentState::Consuming { target },
        ] {
            engine.world.insert_one(entity, state).unwrap();
            let bytes = save::save(&mut engine).unwrap();
            let view = collect_chieftain(&engine);
            assert_eq!(view.orders[0].decisions[0].hold_reason, reason, "{state:?}");
            assert_eq!(view.orders[0].decisions[0].held, held);
            assert_eq!(save::save(&mut engine).unwrap(), bytes);
        }
    }
    engine.world.insert_one(entity, AgentState::Idle).unwrap();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
    engine.resources.combat_pairs.insert((id, id + 1));
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        "combat"
    );
    engine.resources.combat_pairs.clear();
    // Flight uses wildlife state, not the person-versus-person combat pair set.
    engine
        .world
        .insert_one(
            entity,
            sim_core::colony::people::Fleeing {
                until: 100,
                from: 1,
                to: tile,
                since: 0,
            },
        )
        .unwrap();
    for state in [
        AgentState::Idle,
        AgentState::Seeking {
            target: TargetKind::Job,
        },
        AgentState::Consuming {
            target: TargetKind::Job,
        },
    ] {
        engine.world.insert_one(entity, state).unwrap();
        let before = save::save(&mut engine).unwrap();
        let view = collect_chieftain(&engine);
        assert_eq!(view.orders[0].decisions[0].hold_reason, "combat");
        assert_eq!(view.orders[0].decisions[0].held, held);
        assert_eq!(save::save(&mut engine).unwrap(), before);
    }
    engine
        .world
        .insert_one(
            entity,
            sim_core::colony::chieftain::OrderRest {
                order: 0,
                slept: false,
            },
        )
        .unwrap();
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert!(view.orders[0].decisions[0].rest_pending);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "combat");
    assert_eq!(view.orders[0].decisions[0].held, held);
    assert_eq!(save::save(&mut engine).unwrap(), before);
    engine
        .world
        .remove_one::<sim_core::colony::people::Fleeing>(entity)
        .unwrap();
    engine.world.insert_one(entity, AgentState::Idle).unwrap();
    engine
        .world
        .insert_one(
            entity,
            sim_core::colony::people::Drafted {
                since: 0,
                order: sim_core::colony::people::DraftOrder::Hold,
                arming: None,
            },
        )
        .unwrap();
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "commitment");
    assert_eq!(view.orders[0].decisions[0].held, held);
    assert_eq!(save::save(&mut engine).unwrap(), before);
    engine
        .world
        .remove_one::<sim_core::colony::people::Drafted>(entity)
        .unwrap();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        "rest_first"
    );
    engine
        .world
        .remove_one::<sim_core::colony::chieftain::OrderRest>(entity)
        .unwrap();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
    let day = sim_systems::runtime::mood::today(&engine.resources);
    engine
        .world
        .get::<&mut Mood>(entity)
        .unwrap()
        .breakdown_until = day;
    assert!(sim_systems::runtime::mood::broken(
        &engine.world,
        &engine.resources,
        entity
    ));
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        "breakdown"
    );
    engine.world.insert_one(entity, Mood::default()).unwrap();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
    let mut job = Job {
        kind: JobKind::Chop { tree: tile },
        stage: JobStage::Working { ticks_left: 100 },
        taken_at: 0,
        amount: 0,
        item: ItemKind::role("tree_output"),
        material: None,
        fetch: None,
        best_distance: 0,
        progress_tick: 0,
    };
    engine
        .world
        .insert(
            entity,
            (
                job,
                AgentState::Consuming {
                    target: TargetKind::Job,
                },
            ),
        )
        .unwrap();
    let view = collect_chieftain(&engine);
    assert!(view.orders[0].decisions[0].active);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "");
    engine
        .world
        .insert_one(
            entity,
            AgentState::Consuming {
                target: TargetKind::Food,
            },
        )
        .unwrap();
    let view = collect_chieftain(&engine);
    assert!(view.orders[0].decisions[0].active);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "food");
    job.kind = JobKind::Chop {
        tree: (tile.0 + 1, tile.1),
    };
    engine
        .world
        .insert(
            entity,
            (
                job,
                AgentState::Consuming {
                    target: TargetKind::Job,
                },
            ),
        )
        .unwrap();
    let view = collect_chieftain(&engine);
    assert!(!view.orders[0].decisions[0].active);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "commitment");
}

#[test]
fn idle_need_holds_match_admission_without_changing_saved_decisions() {
    use sim_core::components::{Hunger, Thirst};
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    let (person, id) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (e, a.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    engine
        .world
        .insert(
            person,
            (
                Sleep::new(60.5, 0.0),
                Mood::default(),
                Skills::default(),
                AgentState::Idle,
                Hunger::new(0.0, 0.0),
                Thirst::new(0.0, 0.0),
            ),
        )
        .unwrap();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        person,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    let held = engine.resources.chieftain.decisions[&(0, id)].clone();
    engine
        .world
        .insert_one(person, Sleep::new(0.0, 0.0))
        .unwrap();
    for state in [
        AgentState::Idle,
        AgentState::Seeking {
            target: TargetKind::Activity,
        },
    ] {
        engine
            .world
            .insert(person, (state, Thirst::new(100.0, 0.0)))
            .unwrap();
        let bytes = save::save(&mut engine).unwrap();
        let view = collect_chieftain(&engine);
        assert_eq!(view.orders[0].decisions[0].hold_reason, "water");
        assert_eq!(view.orders[0].decisions[0].held, held);
        assert_eq!(save::save(&mut engine).unwrap(), bytes);
    }
    engine
        .world
        .insert(
            person,
            (
                AgentState::Idle,
                Thirst::new(0.0, 0.0),
                Sleep::new(100.0, 0.0),
            ),
        )
        .unwrap();
    engine.resources.sleep_tiles.insert((1, 1), 1);
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        "sleep"
    );
    engine.resources.sleep_tiles.clear();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
    // A hungry idle person can still forage if no reachable meal exists.
    engine
        .world
        .insert(person, (Sleep::new(0.0, 0.0), Hunger::new(100.0, 0.0)))
        .unwrap();
    engine.resources.colony.ground_items.clear();
    engine.resources.food.pots.clear();
    sim_systems::runtime::nav::ensure(&mut engine.resources);
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
    let pos = *engine
        .world
        .get::<&sim_core::components::Position>(person)
        .unwrap();
    sim_systems::runtime::food::items::create_ground(
        &mut engine.resources,
        (pos.x, pos.y),
        sim_core::colony::ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        2,
        0,
        sim_systems::runtime::food::items::FoodSource::Harvest,
    )
    .unwrap();
    let bytes = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert_eq!(view.orders[0].decisions[0].hold_reason, "food");
    assert_eq!(view.orders[0].decisions[0].held, held);
    assert_eq!(save::save(&mut engine).unwrap(), bytes);
    engine.resources.rules.colony.as_mut().unwrap().space = None;
    engine
        .world
        .insert_one(person, Thirst::new(100.0, 0.0))
        .unwrap();
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0].hold_reason,
        ""
    );
}

#[test]
fn ration_bridge_exposes_physical_availability_and_never_mutates_on_read() {
    use sim_core::colony::food::FoodOwner;
    use sim_core::components::{Hunger, Position};
    let mut engine = sim_test::colony_engine(100);
    engine.resources.colony.wildlife.animals.clear();
    let tile = tree(&engine);
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    let (entity, id) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (entity, agent.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    engine
        .world
        .insert(
            entity,
            (
                Sleep::new(40.0, 0.0),
                Mood::default(),
                Skills::default(),
                Hunger::new(0.0, 0.0),
            ),
        )
        .unwrap();
    let food_tile = (0..engine.resources.tile_grid.height)
        .flat_map(|y| (0..engine.resources.tile_grid.width).map(move |x| (x, y)))
        .find(|tile| {
            engine.resources.nav.passable(*tile)
                && !engine.resources.colony.ground_items.contains_key(tile)
        })
        .unwrap();
    let day = sim_systems::runtime::food::day(&engine.resources);
    sim_systems::runtime::food::items::create_ground(
        &mut engine.resources,
        food_tile,
        sim_core::colony::ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        2,
        day,
        sim_systems::runtime::food::items::FoodSource::Debug,
    )
    .unwrap();
    engine
        .world
        .insert_one(entity, Position::new(food_tile.0, food_tile.1))
        .unwrap();
    assert!(!admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert!(view.orders[0].decisions[0].ration_available);
    assert_eq!(save::save(&mut engine).unwrap(), before);
    assert!(!submit_ration(&mut engine, -1, id as i64).accepted);
    assert!(!submit_ration(&mut engine, 0, -1).accepted);
    assert_eq!(save::save(&mut engine).unwrap(), before);
    let owner = FoodOwner::Ground(food_tile);
    let pieces = sim_systems::runtime::food::items::stack(&engine.world, &engine.resources, owner)
        .unwrap()
        .count;
    assert!(submit_ration(&mut engine, 0, id as i64).accepted);
    assert_eq!(
        sim_systems::runtime::food::items::stack(&engine.world, &engine.resources, owner)
            .map_or(0, |stack| stack.count),
        pieces - 1
    );
    assert!(!collect_chieftain(&engine).orders[0].decisions[0].ration_available);
    assert!(admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    assert_eq!(
        collect_chieftain(&engine).orders[0].decisions[0]
            .held
            .evaluation()
            .band,
        Band::Accept
    );
    let after = collect_chieftain(&engine);
    let restored = save::load(&save::save(&mut engine).unwrap()).unwrap();
    assert_eq!(collect_chieftain(&restored), after);
}

#[test]
fn return_projection_survives_order_removal_and_save_without_inventing_decisions() {
    use sim_core::colony::chieftain::OrderReturn;
    let mut engine = sim_test::colony_engine(100);
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (agent.id, entity))
        .collect();
    people.sort_unstable_by_key(|row| row.0);
    let home = sim_systems::worldgen::colony::hearth(&engine.resources).unwrap();
    engine.resources.colony.wildlife.animals.clear();
    let start = tree(&engine);
    engine
        .world
        .insert_one(
            people[1].1,
            sim_core::components::Position::new(start.0, start.1),
        )
        .unwrap();
    for &(id, entity) in people.iter().take(2).rev() {
        engine
            .world
            .insert(
                entity,
                (OrderReturn { home }, AgentState::Idle, Sleep::new(0.0, 0.0)),
            )
            .unwrap();
        if id == people[0].0 {
            engine
                .world
                .insert_one(
                    entity,
                    AgentState::Consuming {
                        target: TargetKind::Sleep,
                    },
                )
                .unwrap();
        }
    }
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert!(view.orders.is_empty());
    assert_eq!(view.returns.len(), 2);
    assert_eq!(view.returns[0].agent_id, people[0].0);
    assert_eq!(view.returns[0].hold_reason, "sleep");
    assert_eq!(view.returns[1].agent_id, people[1].0);
    assert_eq!(view.returns[1].home, home);
    assert_eq!(save::save(&mut engine).unwrap(), before);
    assert_eq!(collect_chieftain(&save::load(&before).unwrap()), view);
    if let Ok(path) = std::env::var("M2_RETURN_FIXTURE") {
        std::fs::write(path, before).unwrap();
    }
    engine.world.remove_one::<OrderReturn>(people[0].1).unwrap();
    assert_eq!(collect_chieftain(&engine).returns.len(), 1);
}

#[test]
fn return_projection_marks_active_leisure_as_a_physical_commitment() {
    let mut engine = sim_test::colony_engine(100);
    let (entity, _) = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (e, a.id))
        .min_by_key(|(_, id)| *id)
        .unwrap();
    for state in [
        AgentState::Seeking {
            target: TargetKind::Activity,
        },
        AgentState::Consuming {
            target: TargetKind::Activity,
        },
    ] {
        engine
            .world
            .insert(
                entity,
                (
                    sim_core::colony::chieftain::OrderReturn { home: (1, 1) },
                    state,
                    Sleep::new(0.0, 0.0),
                ),
            )
            .unwrap();
        let before = save::save(&mut engine).unwrap();
        assert_eq!(
            collect_chieftain(&engine).returns[0].hold_reason,
            "commitment"
        );
        assert_eq!(save::save(&mut engine).unwrap(), before);
    }
}

#[test]
fn bridge_replacement_uses_exact_candidate_and_retains_source_history() {
    use sim_bridge::ffi::chieftain::submit_reassign;
    use sim_core::colony::chieftain::ReturnCondition;
    use sim_core::colony::obedience::Remedy;
    use sim_core::colony::{Command, WorkPriorities, WorkType};
    use sim_engine::RuntimeSystem;
    use sim_systems::runtime::jobs::JobAssignSystem;
    let mut engine = colony_support::job_world(30, 30);
    let source = colony_support::worker(&mut engine, 1, 1);
    let other = colony_support::worker(&mut engine, 2, 1);
    for (entity, fatigue) in [(source, 90.0), (other, 0.0)] {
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
    engine
        .world
        .insert_one(
            other,
            AgentState::Consuming {
                target: TargetKind::Water,
            },
        )
        .unwrap();
    colony_support::plant(&mut engine, (15, 15), 4);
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
    engine.world.insert_one(other, AgentState::Idle).unwrap();
    let agent = engine.world.get::<&Agent>(source).unwrap().id;
    let replacement = engine.world.get::<&Agent>(other).unwrap().id;
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    let prediction = view.orders[0]
        .decisions
        .iter()
        .find(|r| r.agent_id == agent)
        .unwrap()
        .remedies
        .iter()
        .find(|r| r.remedy == Remedy::PickSomeoneElse(replacement))
        .unwrap()
        .clone();
    assert_eq!(
        save::save(&mut engine).unwrap(),
        before,
        "preview must not mutate"
    );
    assert!(!submit_reassign(&mut engine, -1, agent as i64, replacement as i64).accepted);
    assert!(!submit_reassign(&mut engine, 0, -1, replacement as i64).accepted);
    assert!(!submit_reassign(&mut engine, 0, agent as i64, -1).accepted);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        before,
        "transport errors do not log"
    );
    assert!(submit_reassign(&mut engine, 0, agent as i64, replacement as i64).accepted);
    let view = collect_chieftain(&engine);
    let source_row = view.orders[0]
        .decisions
        .iter()
        .find(|r| r.agent_id == agent)
        .unwrap();
    assert_eq!(source_row.reassigned_to, Some(replacement));
    assert!(!source_row.active);
    assert!(source_row.remedies.is_empty());
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    let view = collect_chieftain(&engine);
    let actual = view.orders[0]
        .decisions
        .iter()
        .find(|r| r.agent_id == replacement)
        .unwrap();
    assert!(actual.active);
    assert_eq!(actual.held.evaluation().band, prediction.evaluation.band);
}

fn unassigned_scene() -> (SimEngine, Vec<(u64, hecs::Entity)>) {
    use sim_core::components::{Child, Hunger, Life, Thirst};
    let mut engine = sim_test::colony_engine(100);
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (agent.id, entity))
        .collect();
    people.sort_unstable_by_key(|row| row.0);
    let year = engine.resources.rules.life_year_ticks();
    for &(_, entity) in &people {
        engine
            .world
            .insert(
                entity,
                (
                    AgentState::Idle,
                    Hunger::new(0.0, 0.0),
                    Thirst::new(0.0, 0.0),
                    Sleep::new(0.0, 0.0),
                    Mood::default(),
                    Life {
                        born_tick: -(30 * year as i64),
                        lifespan_ticks: 80 * year,
                    },
                ),
            )
            .unwrap();
        let _ = engine.world.remove_one::<Child>(entity);
    }
    assert!(engine.resources.chieftain.decisions.is_empty());
    (engine, people)
}

#[test]
fn preassignment_holds_show_actual_states_without_inventing_decisions() {
    use sim_core::colony::people::{DraftOrder, Drafted, Fleeing};
    let (mut engine, people) = unassigned_scene();
    assert!(submit_food(&mut engine, 6, 3).accepted);
    let cases = [
        (TargetKind::Food, "food"),
        (TargetKind::Water, "water"),
        (TargetKind::Sleep, "sleep"),
        (TargetKind::GatherFood, "commitment"),
    ];
    for (index, (target, _)) in cases.iter().enumerate() {
        engine
            .world
            .insert_one(people[index].1, AgentState::Consuming { target: *target })
            .unwrap();
    }
    engine
        .world
        .insert_one(
            people[4].1,
            Fleeing {
                until: 100,
                from: 1,
                to: (1, 1),
                since: 0,
            },
        )
        .unwrap();
    engine
        .world
        .insert_one(
            people[5].1,
            Drafted {
                since: 0,
                order: DraftOrder::Hold,
                arming: None,
            },
        )
        .unwrap();
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    let actual: Vec<_> = view
        .resident_holds
        .iter()
        .map(|row| (row.agent_id, row.hold_reason))
        .collect();
    let expected: Vec<_> = [
        "food",
        "water",
        "sleep",
        "commitment",
        "combat",
        "commitment",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, hold)| (people[i].0, hold))
    .collect();
    assert_eq!(actual, expected);
    assert!(view.orders.iter().all(|order| order.decisions.is_empty()));
    assert!(engine.resources.chieftain.decisions.is_empty());
    assert_eq!(save::save(&mut engine).unwrap(), before);
    assert_eq!(collect_chieftain(&save::load(&before).unwrap()), view);
    if let Ok(path) = std::env::var("M2_PREASSIGN_FIXTURE_OUT") {
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(std::path::Path::new(&path).join("before.wsave"), &before).unwrap();
    }
    for &(_, entity) in people.iter().take(6) {
        engine.world.insert_one(entity, AgentState::Idle).unwrap();
    }
    engine.world.remove_one::<Fleeing>(people[4].1).unwrap();
    engine.world.remove_one::<Drafted>(people[5].1).unwrap();
    let cleared = collect_chieftain(&engine);
    assert!(cleared.resident_holds.is_empty());
    let bytes = save::save(&mut engine).unwrap();
    assert_eq!(collect_chieftain(&save::load(&bytes).unwrap()), cleared);
    if let Ok(path) = std::env::var("M2_PREASSIGN_FIXTURE_OUT") {
        std::fs::write(std::path::Path::new(&path).join("cleared.wsave"), bytes).unwrap();
    }
}

#[test]
fn preassignment_idle_needs_reuse_real_food_availability_and_sleep_guards() {
    use sim_core::components::{Hunger, Position, Thirst};
    let (mut engine, people) = unassigned_scene();
    let (id, person) = people[0];
    assert!(submit_food(&mut engine, 6, 3).accepted);
    engine.resources.colony.ground_items.clear();
    engine.resources.food.pots.clear();
    sim_systems::runtime::nav::ensure(&mut engine.resources);
    engine
        .world
        .insert_one(person, Hunger::new(100.0, 0.0))
        .unwrap();
    assert!(
        collect_chieftain(&engine).resident_holds.is_empty(),
        "no meal means hungry people may forage"
    );
    let pos = *engine.world.get::<&Position>(person).unwrap();
    sim_systems::runtime::food::items::create_ground(
        &mut engine.resources,
        (pos.x, pos.y),
        sim_core::colony::ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        2,
        0,
        sim_systems::runtime::food::items::FoodSource::Harvest,
    )
    .unwrap();
    let before = save::save(&mut engine).unwrap();
    let view = collect_chieftain(&engine);
    assert_eq!(view.resident_holds.len(), 1);
    assert_eq!(
        (
            view.resident_holds[0].agent_id,
            view.resident_holds[0].hold_reason
        ),
        (id, "food")
    );
    assert_eq!(save::save(&mut engine).unwrap(), before);
    engine
        .world
        .insert(person, (Hunger::new(0.0, 0.0), Thirst::new(100.0, 0.0)))
        .unwrap();
    assert_eq!(
        collect_chieftain(&engine).resident_holds[0].hold_reason,
        "water"
    );
    engine
        .world
        .insert(person, (Thirst::new(0.0, 0.0), Sleep::new(100.0, 0.0)))
        .unwrap();
    engine.resources.sleep_tiles.clear();
    assert!(collect_chieftain(&engine).resident_holds.is_empty());
    engine.resources.sleep_tiles.insert((1, 1), 1);
    assert_eq!(
        collect_chieftain(&engine).resident_holds[0].hold_reason,
        "sleep"
    );
    engine
        .world
        .insert_one(person, Sleep::new(0.0, 0.0))
        .unwrap();
    assert!(collect_chieftain(&engine).resident_holds.is_empty());
    assert!(engine.resources.chieftain.decisions.is_empty());
}

#[test]
fn preassignment_holds_require_live_orders_and_omit_decisions_returns_and_children() {
    use sim_core::colony::chieftain::{OrderKind, OrderReturn};
    use sim_core::components::{Child, Life};
    let (mut engine, people) = unassigned_scene();
    let tile = tree(&engine);
    for &(_, entity) in people.iter().take(4) {
        engine
            .world
            .insert_one(
                entity,
                AgentState::Consuming {
                    target: TargetKind::Water,
                },
            )
            .unwrap();
    }
    assert!(collect_chieftain(&engine).resident_holds.is_empty());
    assert!(submit_zone(&mut engine, "log", rectangle(tile), 1, 2, 0).accepted);
    assert_eq!(collect_chieftain(&engine).resident_holds.len(), 4);
    let order = *engine.resources.chieftain.orders.keys().next().unwrap();
    let until = match engine.resources.chieftain.orders[&order].kind {
        OrderKind::WorkZone { until, .. } => until,
        _ => panic!("expected expedition"),
    };
    engine.resources.current_tick = until;
    assert!(
        collect_chieftain(&engine).resident_holds.is_empty(),
        "elapsed expedition is not live before retirement tick"
    );
    engine.resources.current_tick = 0;
    let _ = admit(
        &mut engine.world,
        &mut engine.resources,
        people[0].1,
        order,
        JobKind::Chop { tree: tile },
        tile,
    );
    assert!(engine
        .resources
        .chieftain
        .decisions
        .contains_key(&(order, people[0].0)));
    engine
        .world
        .insert_one(people[1].1, OrderReturn { home: tile })
        .unwrap();
    let year = engine.resources.rules.life_year_ticks();
    engine
        .world
        .insert(
            people[2].1,
            (
                Child { born_tick: 0 },
                Life {
                    born_tick: 0,
                    lifespan_ticks: 80 * year,
                },
            ),
        )
        .unwrap();
    let age = u64::from(engine.resources.rules.life().unwrap().child_until_years);
    engine
        .world
        .insert(
            people[3].1,
            (
                Child { born_tick: 0 },
                Life {
                    born_tick: -(age as i64 * year as i64),
                    lifespan_ticks: 80 * year,
                },
            ),
        )
        .unwrap();
    assert!(sim_systems::runtime::agent::aging::apprentice(
        &engine.world,
        &engine.resources,
        people[3].1
    ));
    let view = collect_chieftain(&engine);
    assert_eq!(view.resident_holds.len(), 1);
    assert_eq!(view.resident_holds[0].agent_id, people[3].0);
    assert_eq!(view.resident_holds[0].hold_reason, "water");
}
