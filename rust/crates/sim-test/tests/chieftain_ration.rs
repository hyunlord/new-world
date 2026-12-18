//! One physical local bonus meal grants an order-specific replayable will reward.
use sim_core::colony::chieftain::{OrderRation, ReturnCondition};
use sim_core::colony::food::FoodOwner;
use sim_core::colony::obedience::{Band, Model, Remedy, Term};
use sim_core::colony::{
    people::Mood, Command, ItemKind, ItemSpec, Job, Skills, WorkPriorities, WorkType,
};
use sim_core::components::{Agent, AgentState, Child, Hunger, Position, Sleep, Thirst};
use sim_engine::{RuntimeSystem, SimEngine};
use sim_systems::commands::submit;
use sim_systems::runtime::food::{
    self,
    items::{self, FoodSource},
};
use sim_systems::runtime::jobs::{invariants, order_ration, JobAssignSystem};
use sim_systems::save;

fn assign(engine: &mut SimEngine) {
    JobAssignSystem::new().tick(&mut engine.world, &mut engine.resources);
    invariants::check(&engine.world, &engine.resources).unwrap();
}

fn fixture() -> (SimEngine, hecs::Entity, u64, (u32, u32)) {
    let mut engine = sim_test::colony_engine(100);
    let (agent, entity) = engine
        .world
        .query::<&Agent>()
        .without::<&Child>()
        .iter()
        .map(|(entity, a)| (a.id, entity))
        .min()
        .unwrap();
    let mut people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect();
    people.sort_unstable_by_key(|row| row.0);
    for (id, person) in people {
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        if id == agent {
            priorities.levels[WorkType::Chop.code() as usize] = 1;
        }
        engine.world.insert_one(person, priorities).unwrap();
    }
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 40.0;
    engine.world.get::<&mut Hunger>(entity).unwrap().value = 0.0;
    engine.world.get::<&mut Thirst>(entity).unwrap().value = 0.0;
    engine
        .world
        .insert_one(
            entity,
            Mood {
                value: 500,
                ..Mood::default()
            },
        )
        .unwrap();
    engine.world.insert_one(entity, Skills::default()).unwrap();
    engine.world.insert_one(entity, AgentState::Idle).unwrap();
    let tree = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .unwrap();
    let tile = (0..engine.resources.tile_grid.height)
        .flat_map(|y| (0..engine.resources.tile_grid.width).map(move |x| (x, y)))
        .find(|tile| {
            engine.resources.nav.reachable(*tile, tree)
                && tile.0.abs_diff(tree.0).max(tile.1.abs_diff(tree.1)) <= 2
                && !engine.resources.colony.ground_items.contains_key(tile)
        })
        .unwrap();
    {
        let mut position = engine.world.get::<&mut Position>(entity).unwrap();
        position.x = tile.0;
        position.y = tile.1;
    }
    let day = food::day(&engine.resources);
    items::create_ground(
        &mut engine.resources,
        tile,
        ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        2,
        day,
        FoodSource::Debug,
    )
    .unwrap();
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
    assign(&mut engine);
    let held = &engine.resources.chieftain.decisions[&(0, agent)];
    assert_eq!(held.evaluation().band, Band::Delay);
    assert_eq!(held.evaluation().score, 62500);
    assert!(order_ration::available(
        &engine.world,
        &engine.resources,
        0,
        agent
    ));
    (engine, entity, agent, tile)
}

#[test]
fn actual_local_bonus_meal_debits_once_then_assignment_matches_predicted_band() {
    let (mut engine, entity, agent, tile) = fixture();
    let held = engine.resources.chieftain.decisions[&(0, agent)].clone();
    let prediction = Model::authored()
        .unwrap()
        .remedies(held.inputs(), &[], false)
        .unwrap()
        .into_iter()
        .find(|p| p.remedy == Remedy::ExtraRation)
        .unwrap();
    assert_eq!(prediction.evaluation.band, Band::Accept);
    let before = engine.resources.colony.ground_items[&tile].count;
    let meals = engine.resources.food.tallies.meals;
    assert!(submit(&mut engine, Command::OrderExtraRation { order: 0, agent }).accepted);
    assert_eq!(
        engine.resources.colony.ground_items[&tile].count,
        before - 1
    );
    assert_eq!(engine.resources.food.tallies.meals, meals + 1);
    assert!(order_ration::granted(&engine.world, entity, 0));
    assert!(!order_ration::granted(&engine.world, entity, 1));
    assert_eq!(engine.resources.chieftain.decisions[&(0, agent)], held);
    assert!(!submit(&mut engine, Command::OrderExtraRation { order: 0, agent }).accepted);
    assert_eq!(
        engine.resources.colony.ground_items[&tile].count,
        before - 1
    );
    assign(&mut engine);
    let actual = engine.resources.chieftain.decisions[&(0, agent)].evaluation();
    assert_eq!(actual.band, prediction.evaluation.band);
    assert_eq!(actual.score, prediction.evaluation.score);
    assert!(engine.world.get::<&Job>(entity).is_ok());
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .inputs()
            .get(Term::Reward),
        500
    );
}

#[test]
fn invalid_stale_or_remote_rations_leave_food_and_reward_unchanged() {
    for case in [
        "unknown_order",
        "unknown_agent",
        "expired_order",
        "remote",
        "future_food",
        "missing_age",
        "accepted",
    ] {
        let (mut engine, entity, agent, tile) = fixture();
        let mut order = 0;
        let mut target = agent;
        match case {
            "unknown_order" => order = 99,
            "unknown_agent" => target = u64::MAX,
            "expired_order" => engine.resources.current_tick = u64::MAX,
            "remote" => {
                let mut pos = engine.world.get::<&mut Position>(entity).unwrap();
                pos.x = (pos.x + 8) % engine.resources.tile_grid.width;
            }
            "future_food" => {
                engine
                    .resources
                    .food
                    .ages
                    .get_mut(&FoodOwner::Ground(tile))
                    .unwrap()
                    .born_day = u32::MAX;
            }
            "missing_age" => {
                engine.resources.food.ages.remove(&FoodOwner::Ground(tile));
            }
            "accepted" => {
                engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 0.0;
                assign(&mut engine);
            }
            _ => unreachable!(),
        }
        let count = engine.resources.colony.ground_items[&tile].count;
        let meals = engine.resources.food.tallies.meals;
        assert!(
            !submit(
                &mut engine,
                Command::OrderExtraRation {
                    order,
                    agent: target
                }
            )
            .accepted,
            "{case}"
        );
        assert_eq!(
            engine.resources.colony.ground_items[&tile].count, count,
            "{case}"
        );
        assert_eq!(engine.resources.food.tallies.meals, meals, "{case}");
        assert!(!order_ration::granted(&engine.world, entity, 0), "{case}");
    }
}

#[test]
fn own_carried_food_is_consumed_without_remote_debit() {
    let (mut engine, entity, agent, tile) = fixture();
    let day = food::day(&engine.resources);
    items::transfer(
        &mut engine.world,
        &mut engine.resources,
        FoodOwner::Ground(tile),
        FoodOwner::Carried(agent),
        2,
        day,
    )
    .unwrap();
    // Own food remains local even when there is no public owner at this tile.
    assert!(submit(&mut engine, Command::OrderExtraRation { order: 0, agent }).accepted);
    assert_eq!(
        items::stack(&engine.world, &engine.resources, FoodOwner::Carried(agent))
            .unwrap()
            .count,
        1
    );
    assert!(order_ration::granted(&engine.world, entity, 0));
    invariants::check(&engine.world, &engine.resources).unwrap();
}

#[test]
fn ration_replay_and_save_continue_byte_identically_and_hash_the_grant() {
    let (mut engine, entity, agent, _) = fixture();
    let start = save::save(&mut engine).unwrap();
    // Raw capture reserves free IDs; inspect a disposable copy, never the live engine.
    let inspected = save::load(&start).unwrap();
    let untouched = save::encode(&save::world::capture(&inspected.world).unwrap()).unwrap();
    assert!(!untouched.windows(11).any(|w| w == b"OrderRation"));
    let mut replay = save::load(&start).unwrap();
    let command = Command::OrderExtraRation { order: 0, agent };
    let json = sim_test::probe::colony::command_json(0, &command);
    assert_eq!(
        sim_test::probe::colony::resolve(&engine, &json, &mut Vec::new()).unwrap(),
        vec![command.clone()]
    );
    assert!(submit(&mut engine, command.clone()).accepted);
    assert!(submit(&mut replay, command).accepted);
    let saved = save::save(&mut engine).unwrap();
    assert_eq!(saved, save::save(&mut replay).unwrap());
    let mut resumed = save::load(&saved).unwrap();
    assert_eq!(saved, save::save(&mut resumed).unwrap());
    for _ in 0..40 {
        engine.tick();
        resumed.tick();
        assert_eq!(
            save::save(&mut engine).unwrap(),
            save::save(&mut resumed).unwrap()
        );
    }
    let mut first = Vec::new();
    save::world::write_entities(&engine.world, &mut first).unwrap();
    engine
        .world
        .get::<&mut OrderRation>(entity)
        .unwrap()
        .orders
        .insert(99);
    let mut second = Vec::new();
    save::world::write_entities(&engine.world, &mut second).unwrap();
    assert_ne!(first, second);
    engine.world.remove_one::<OrderRation>(entity).unwrap();
    let removed = save::save(&mut engine).unwrap();
    let mut reload = save::load(&removed).unwrap();
    assert_eq!(removed, save::save(&mut reload).unwrap());
}

#[test]
fn write_optional_native_ration_fixture() {
    let Ok(path) = std::env::var("M2_RATION_FIXTURE_OUT") else {
        return;
    };
    let (mut engine, _, agent, _) = fixture();
    std::fs::write(&path, save::save(&mut engine).unwrap()).unwrap();
    println!("RATION_FIXTURE order=0 agent={agent} path={path}");
}
