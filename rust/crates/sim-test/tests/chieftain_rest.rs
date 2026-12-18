//! Rest-first is a replayable work exemption fulfilled only by ordinary sleep.
use sim_core::colony::chieftain::{OrderRest, ReturnCondition};
use sim_core::colony::obedience::{Band, Model, Remedy};
use sim_core::colony::{Command, ItemKind, Job, JobKind, WorkPriorities};
use sim_core::components::{Agent, AgentState, Child, Sleep, TargetKind};
use sim_engine::SimEngine;
use sim_systems::commands::submit;
use sim_systems::runtime::jobs::{obedience, order_rest};
use sim_systems::save;

fn fixture() -> (SimEngine, hecs::Entity, u64, (u32, u32)) {
    let mut engine = sim_test::colony_engine(0);
    let (agent, entity) = engine
        .world
        .query::<&Agent>()
        .without::<&Child>()
        .iter()
        .map(|(entity, agent)| (agent.id, entity))
        .min()
        .unwrap();
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue = 90.0;
    let mut others: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .filter(|(_, a)| a.id != agent)
        .map(|(e, a)| (a.id, e))
        .collect();
    others.sort_unstable_by_key(|row| row.0);
    for (_, other) in others {
        let mut priorities = WorkPriorities::defaults(false);
        priorities.levels.fill(0);
        engine.world.insert_one(other, priorities).unwrap();
    }
    let tile = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .unwrap();
    assert!(
        submit(
            &mut engine,
            Command::OrderWorkZone {
                resource: ItemKind::Log,
                min: tile,
                max: tile,
                workers: 1,
                days: 4,
                return_when: ReturnCondition::DaysElapsed,
            }
        )
        .accepted
    );
    assert!(!obedience::admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    assert_ne!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        Band::Accept
    );
    (engine, entity, agent, tile)
}

#[test]
fn stock_complete_expedition_rejects_rest_before_assignment_retires_its_record() {
    let (mut engine, entity, agent, _) = fixture();
    let stock = engine.resources.colony.ground_total(ItemKind::Log);
    // Use a resource already physically present; the order remains until assignment.
    let target = u32::try_from(stock).unwrap().max(1);
    if stock == 0 {
        engine.resources.colony.item_ledger.create(ItemKind::Log, 1);
        sim_systems::runtime::jobs::items::put_items(
            &mut engine.resources,
            (1, 1),
            sim_core::colony::ItemSpec::raw(ItemKind::Log, None),
            1,
        );
    }
    let order = engine.resources.chieftain.orders.get_mut(&0).unwrap();
    let sim_core::colony::chieftain::OrderKind::WorkZone { return_when, .. } = &mut order.kind
    else {
        panic!("fixture expedition");
    };
    *return_when = ReturnCondition::StockReached(target);
    let before = *engine.world.get::<&Sleep>(entity).unwrap();
    let held = engine.resources.chieftain.decisions[&(0, agent)].clone();
    assert!(!order_rest::available(
        &engine.world,
        &engine.resources,
        0,
        agent
    ));
    let saved = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&saved).unwrap();
    let view = sim_bridge::ffi::chieftain::collect_chieftain(&loaded);
    assert!(!view.orders[0].decisions[0].rest_available);
    assert_eq!(save::save(&mut loaded).unwrap(), saved);
    assert!(!submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    assert!(!submit(&mut loaded, Command::OrderRestFirst { order: 0, agent }).accepted);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut loaded).unwrap()
    );
    assert!(!order_rest::pending(&engine.world, entity));
    assert_eq!(*engine.world.get::<&Sleep>(entity).unwrap(), before);
    assert_eq!(engine.resources.chieftain.decisions[&(0, agent)], held);
    assert!(engine.resources.chieftain.orders.contains_key(&0));
}

#[test]
fn rest_is_logged_without_changing_fatigue_and_rejects_invalid_requests() {
    let (mut engine, entity, agent, _) = fixture();
    let before = *engine.world.get::<&Sleep>(entity).unwrap();
    assert!(!submit(&mut engine, Command::OrderRestFirst { order: 99, agent }).accepted);
    assert!(
        !submit(
            &mut engine,
            Command::OrderRestFirst {
                order: 0,
                agent: u64::MAX
            }
        )
        .accepted
    );
    assert!(order_rest::available(
        &engine.world,
        &engine.resources,
        0,
        agent
    ));
    assert!(submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    assert_eq!(*engine.world.get::<&Sleep>(entity).unwrap(), before);
    assert_eq!(
        *engine.world.get::<&OrderRest>(entity).unwrap(),
        OrderRest {
            order: 0,
            slept: false
        }
    );
    assert!(!submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    assert!(engine.resources.colony.command_log.iter().any(|row| {
        row.command == Command::OrderRestFirst { order: 0, agent } && row.result.accepted
    }));
}

#[test]
fn rest_command_replay_and_mid_rest_save_continue_byte_identically() {
    let (mut engine, entity, agent, _) = fixture();
    let (mut replay, _, replay_agent, _) = fixture();
    assert_eq!(agent, replay_agent);
    let command = Command::OrderRestFirst { order: 0, agent };
    let json = sim_test::probe::colony::command_json(0, &command);
    assert_eq!(
        sim_test::probe::colony::resolve(&engine, &json, &mut Vec::new()).unwrap(),
        vec![command.clone()]
    );
    assert!(submit(&mut engine, command.clone()).accepted);
    assert!(submit(&mut replay, command).accepted);
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut replay).unwrap()
    );
    assert!(order_rest::pending(&engine.world, entity));
    let saved = save::save(&mut engine).unwrap();
    let mut resumed = save::load(&saved).unwrap();
    assert_eq!(saved, save::save(&mut resumed).unwrap());
    for _ in 0..150 {
        engine.tick();
        resumed.tick();
    }
    assert_eq!(
        save::save(&mut engine).unwrap(),
        save::save(&mut resumed).unwrap()
    );
}

#[test]
fn ordinary_sleep_fulfills_rest_then_order_work_resumes() {
    let (mut engine, entity, agent, tile) = fixture();
    if let Ok(path) = std::env::var("M2_REST_FIXTURE_OUT") {
        std::fs::write(path, save::save(&mut engine).unwrap()).unwrap();
    }
    let prediction = Model::authored()
        .unwrap()
        .remedies(
            engine.resources.chieftain.decisions[&(0, agent)].inputs(),
            &[],
            false,
        )
        .unwrap()
        .into_iter()
        .find(|prediction| prediction.remedy == Remedy::RestFirst)
        .unwrap();
    assert!(submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    let mut slept = false;
    let mut recovered = false;
    let mut resumed = false;
    for _ in 0..engine.resources.rules.calendar.ticks_per_day * 2 {
        engine.tick();
        slept |= engine.world.get::<&AgentState>(entity).is_ok_and(|state| {
            *state
                == AgentState::Consuming {
                    target: TargetKind::Sleep,
                }
        });
        let working = engine
            .world
            .get::<&Job>(entity)
            .is_ok_and(|job| job.kind == JobKind::Chop { tree: tile });
        if order_rest::pending(&engine.world, entity) {
            assert!(!working, "ordered work must wait for actual rest");
        } else {
            recovered = true;
            if working {
                resumed = true;
                break;
            }
        }
    }
    assert!(slept, "the real colony sleep lifecycle must run");
    assert!(
        recovered,
        "normal sleep must reach the authored fatigue target"
    );
    assert!(
        resumed,
        "actual post-sleep inputs must admit and assign the ordered work"
    );
    assert_eq!(
        engine.resources.chieftain.decisions[&(0, agent)]
            .evaluation()
            .band,
        Band::Accept
    );
    let actual = engine.resources.chieftain.decisions[&(0, agent)].evaluation();
    assert_eq!(
        actual.band, prediction.evaluation.band,
        "PLANNER D-M2-2: predicted and actual band must agree after real sleep"
    );
    if let Ok(out) = std::env::var("M2_DECISIONS_OUT") {
        std::fs::write(
            std::path::Path::new(&out).join("rest-predicted-actual.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "scope": "controlled fixture, ordinary live sleep and job resumption",
                "agent": agent, "order": 0, "resumed_tick": engine.current_tick(),
                "predicted_score_milli": prediction.evaluation.score,
                "predicted_band": prediction.evaluation.band,
                "actual_score_milli": actual.score, "actual_band": actual.band,
                "band_matches": actual.band == prediction.evaluation.band
            }))
            .unwrap(),
        )
        .unwrap();
    }
    let saved = save::save(&mut engine).unwrap();
    let mut loaded = save::load(&saved).unwrap();
    assert_eq!(
        saved,
        save::save(&mut loaded).unwrap(),
        "completed rest empty archetypes roundtrip"
    );
}

#[test]
fn cancellation_releases_rest_without_rewriting_a_historical_refusal() {
    let (mut engine, entity, agent, tile) = fixture();
    assert!(submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    assert!(
        submit(
            &mut engine,
            Command::CancelArea {
                x0: tile.0,
                y0: tile.1,
                x1: tile.0,
                y1: tile.1
            }
        )
        .accepted
    );
    engine.tick();
    assert!(!order_rest::pending(&engine.world, entity));
    assert!(!engine.resources.chieftain.orders.contains_key(&0));
}

#[test]
fn rest_prediction_is_same_evaluator_as_recovered_fatigue_input() {
    let (mut engine, entity, agent, tile) = fixture();
    let model = Model::authored().unwrap();
    let held = &engine.resources.chieftain.decisions[&(0, agent)];
    let prediction = model
        .remedies(held.inputs(), &[], false)
        .unwrap()
        .into_iter()
        .find(|p| p.remedy == Remedy::RestFirst)
        .unwrap();
    // Adapter-only arithmetic; the live-sleep test above proves recovery.
    engine.world.get::<&mut Sleep>(entity).unwrap().fatigue =
        f64::from(model.rested_fatigue()) / 10.0;
    assert!(obedience::admit(
        &mut engine.world,
        &mut engine.resources,
        entity,
        0,
        JobKind::Chop { tree: tile },
        tile
    ));
    assert_eq!(
        *engine.resources.chieftain.decisions[&(0, agent)].evaluation(),
        prediction.evaluation
    );
}

#[test]
fn untouched_world_registry_and_rest_hash_presence_are_explicit() {
    let (mut engine, entity, agent, _) = fixture();
    let before = save::world::capture(&engine.world).unwrap();
    assert!(!save::encode(&before)
        .unwrap()
        .windows(9)
        .any(|window| window == b"OrderRest"));
    assert!(submit(&mut engine, Command::OrderRestFirst { order: 0, agent }).accepted);
    let after = save::world::capture(&engine.world).unwrap();
    assert!(save::encode(&after)
        .unwrap()
        .windows(9)
        .any(|window| window == b"OrderRest"));
    let mut first = Vec::new();
    save::world::write_entities(&engine.world, &mut first).unwrap();
    engine.world.get::<&mut OrderRest>(entity).unwrap().slept = true;
    let mut second = Vec::new();
    save::world::write_entities(&engine.world, &mut second).unwrap();
    assert_ne!(
        first, second,
        "rest fulfillment history is authoritative hash state"
    );
}
