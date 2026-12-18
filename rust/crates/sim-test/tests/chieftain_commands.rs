//! Chieftain commands use real physical work, one replay log, and an append-only save tail.
mod spine_support;
use sim_core::colony::chieftain::{OrderFamily, OrderKind, ReturnCondition};
use sim_core::colony::obedience::{HeldDecision, Model};
use sim_core::colony::{Command, ItemKind};
use sim_systems::{commands::submit, save};

#[test]
fn chieftain_orders_replay_and_save_with_held_decisions() {
    let mut original = sim_test::colony_engine(0);
    assert!(original.resources.chieftain.enabled);
    assert!(!sim_test::baseline_engine(0).resources.chieftain.enabled);
    for command in [
        Command::OrderFoodStock {
            days: 6,
            min_workers: 3,
        },
        Command::SetChieftainMode { enabled: false },
        Command::SetChieftainMode { enabled: true },
    ] {
        assert!(submit(&mut original, command).accepted);
    }
    let mut replay = sim_test::colony_engine(0);
    for record in &original.resources.colony.command_log {
        assert_eq!(submit(&mut replay, record.command.clone()), record.result);
    }
    assert_eq!(
        save::save(&mut original).unwrap(),
        save::save(&mut replay).unwrap()
    );
    let model = Model::authored().unwrap();
    let id = original
        .world
        .query::<&sim_core::components::Agent>()
        .iter()
        .map(|(_, a)| a.id)
        .min()
        .unwrap();
    original.resources.chieftain.decisions.insert(
        (0, id),
        HeldDecision::new(&model, model.defaults(), 0).unwrap(),
    );
    let bytes = save::save(&mut original).unwrap();
    assert_eq!(&bytes[8..12], &32u32.to_le_bytes());
    let mut restored = save::load(&bytes).unwrap();
    assert_eq!(restored.resources.chieftain, original.resources.chieftain);
    for _ in 0..120 {
        original.tick();
        restored.tick();
    }
    assert_eq!(
        save::save(&mut original).unwrap(),
        save::save(&mut restored).unwrap()
    );
}

#[test]
fn invalid_orders_never_claim_categories_or_allocate_ids() {
    let mut engine = sim_test::colony_engine(0);
    let initial = engine.resources.chieftain.clone();
    for command in [
        Command::OrderFoodStock {
            days: 1,
            min_workers: 3,
        },
        Command::OrderFoodStock {
            days: 13,
            min_workers: 3,
        },
        Command::OrderFoodStock {
            days: 6,
            min_workers: 11,
        },
        Command::OrderBuild {
            id: "log_house".into(),
            anchor: (1, 1),
            rotation: 0,
            station: None,
            priority: 0,
            max_workers: 1,
        },
        Command::OrderWorkZone {
            resource: ItemKind::Log,
            min: (0, 0),
            max: (10, 10),
            workers: 0,
            days: 2,
            return_when: ReturnCondition::DaysElapsed,
        },
    ] {
        assert!(!submit(&mut engine, command).accepted);
        assert_eq!(engine.resources.chieftain, initial);
    }
    let nested = Command::Steward {
        rule: 1,
        command: Box::new(Command::OrderFoodStock {
            days: 6,
            min_workers: 3,
        }),
    };
    assert!(!submit(&mut engine, nested).accepted);
    assert_eq!(engine.resources.chieftain, initial);
}

#[test]
fn build_order_reuses_template_sites_and_survives_provenance_validation() {
    let mut engine = spine_support::scene();
    let anchor = spine_support::anchor(&engine, "log_house");
    let site = engine.resources.colony.buildings.next_site_id;
    assert!(
        submit(
            &mut engine,
            Command::OrderBuild {
                id: "log_house".into(),
                anchor,
                rotation: 0,
                station: None,
                priority: 2,
                max_workers: 3
            }
        )
        .accepted
    );
    assert!(engine.resources.colony.buildings.sites.contains_key(&site));
    assert!(engine.resources.chieftain.suppresses(OrderFamily::Build));
    assert_eq!(
        engine.resources.chieftain.orders[&0].kind,
        OrderKind::Build {
            site,
            priority: 2,
            max_workers: 3
        }
    );
    let bytes = save::save(&mut engine).unwrap();
    let restored = save::load(&bytes).unwrap();
    assert_eq!(restored.resources.chieftain, engine.resources.chieftain);
}

#[test]
fn zone_order_marks_only_the_requested_existing_resource() {
    let mut engine = sim_test::colony_engine(0);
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
                workers: 3,
                days: 2,
                return_when: ReturnCondition::StockReached(12)
            }
        )
        .accepted
    );
    assert_eq!(
        engine.resources.colony.designations.get(&tile),
        Some(&sim_core::colony::Designation::Chop)
    );
    assert!(engine.resources.chieftain.suppresses(OrderFamily::WorkZone));
    assert!(
        matches!(&engine.resources.chieftain.orders[&0].kind, OrderKind::WorkZone { tiles, until, .. } if tiles == &vec![tile] && *until == 2 * engine.resources.rules.calendar.ticks_per_day)
    );
}

#[test]
fn exported_commands_resolve_without_losing_parameters() {
    let engine = sim_test::colony_engine(0);
    for command in [
        Command::SetChieftainMode { enabled: false },
        Command::OrderFoodStock {
            days: 6,
            min_workers: 3,
        },
        Command::OrderBuild {
            id: "log_house".into(),
            anchor: (7, 9),
            rotation: 2,
            station: None,
            priority: 3,
            max_workers: 8,
        },
        Command::OrderWorkZone {
            resource: ItemKind::Log,
            min: (1, 2),
            max: (8, 9),
            workers: 6,
            days: 4,
            return_when: ReturnCondition::StockReached(32),
        },
        Command::OrderWorkZone {
            resource: ItemKind::Stone,
            min: (1, 2),
            max: (8, 9),
            workers: 1,
            days: 1,
            return_when: ReturnCondition::DaysElapsed,
        },
    ] {
        let json = sim_test::probe::colony::command_json(120, &command);
        let resolved = sim_test::probe::colony::resolve(&engine, &json, &mut Vec::new()).unwrap();
        assert_eq!(resolved, vec![command]);
    }
}

#[test]
fn command_discriminants_before_m2_are_unchanged() {
    let _engine = sim_test::colony_engine(0);
    assert_eq!(save::encode(&Command::DivineOmen).unwrap(), vec![54]);
    assert_eq!(
        save::encode(&Command::SetChieftainMode { enabled: true }).unwrap(),
        vec![55, 1]
    );
}

#[test]
#[ignore = "requires the genuine format31 fixture path in M2_FORMAT31_FIXTURE"]
fn genuine_format31_loads_autonomous_without_orders() {
    sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
        .expect("bundled content before decoding item identities");
    let path = std::env::var("M2_FORMAT31_FIXTURE").expect("set genuine fixture path");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[8..12], &31u32.to_le_bytes());
    let mut engine = save::load(&bytes).unwrap();
    assert_eq!(engine.current_tick(), 120);
    assert_eq!(engine.resources.chieftain, Default::default());
    let current = save::save(&mut engine).unwrap();
    assert_eq!(
        save::load(&current).unwrap().resources.chieftain,
        Default::default()
    );
}

#[test]
fn cancelled_zone_relinquishes_tiles_before_ordinary_or_ordered_reissue() {
    let mut engine = sim_test::colony_engine(0);
    let tile = engine
        .resources
        .colony
        .trees
        .keys()
        .copied()
        .find(|tile| sim_systems::commands::camp_reaches(&engine.resources, *tile))
        .unwrap();
    let order = Command::OrderWorkZone {
        resource: ItemKind::Log,
        min: tile,
        max: tile,
        workers: 1,
        days: 1,
        return_when: ReturnCondition::DaysElapsed,
    };
    assert!(submit(&mut engine, order.clone()).accepted);
    assert!(
        submit(
            &mut engine,
            Command::CancelArea {
                x0: tile.0,
                y0: tile.1,
                x1: tile.0,
                y1: tile.1,
            }
        )
        .accepted
    );
    assert!(engine.resources.chieftain.orders.is_empty());
    assert!(engine.resources.chieftain.suppresses(OrderFamily::WorkZone));
    assert!(
        submit(
            &mut engine,
            Command::DesignateChopTiles { tiles: vec![tile] }
        )
        .accepted
    );
    assert_eq!(
        sim_systems::runtime::jobs::player_orders::order_for(
            &engine.resources,
            sim_core::colony::JobKind::Chop { tree: tile }
        ),
        None
    );
    assert!(
        submit(
            &mut engine,
            Command::CancelArea {
                x0: tile.0,
                y0: tile.1,
                x1: tile.0,
                y1: tile.1,
            }
        )
        .accepted
    );
    assert!(submit(&mut engine, order).accepted);
    assert_eq!(
        sim_systems::runtime::jobs::player_orders::order_for(
            &engine.resources,
            sim_core::colony::JobKind::Chop { tree: tile }
        ),
        Some(1)
    );
    engine.resources.chieftain.validate().unwrap();
}

#[test]
fn cancel_zone_with_completed_marks_still_reports_ownership_change() {
    let mut engine = sim_test::colony_engine(0);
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
                days: 1,
                return_when: ReturnCondition::DaysElapsed,
            }
        )
        .accepted
    );
    engine.resources.colony.designations.remove(&tile);
    assert!(
        submit(
            &mut engine,
            Command::CancelArea {
                x0: tile.0,
                y0: tile.1,
                x1: tile.0,
                y1: tile.1,
            }
        )
        .accepted
    );
    assert!(engine.resources.chieftain.orders.is_empty());
}
