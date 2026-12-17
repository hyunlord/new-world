//! M5.5 bridge reads (`ffi/neighbours.rs`): the neighbours, a waiting wave's people, a caravan's goods with the
//! colony's stock, the snapshot's `fleeing` column — content and order — and their empty forms in the baseline world.

use sim_bridge::ffi::{collect_caravan, collect_fleeing_column, collect_neighbours, collect_wave};
use sim_core::colony::knowledge::defs;
use sim_core::colony::neighbours::VisitState;
use sim_engine::SimEngine;

const DAY: u64 = 1_200;

#[test]
fn caravan_available_stock_obeys_native_admission_without_changing_world() {
    use sim_core::colony::neighbours::Caravan;
    use sim_core::colony::{ItemKind, ItemSpec, ItemStack};
    use sim_core::rules::WorldRules;
    use sim_engine::SimResources;
    use sim_systems::runtime::neighbours::trade;

    let world = hecs::World::new();
    let mut res = SimResources::new(20, 20, sim_core::MaterialRegistry::new());
    res.rules = WorldRules::colony(0);
    let logs = ItemKind::from_name("log").unwrap();
    let roots = ItemKind::from_name("roots").unwrap();
    for (tile, kind) in [
        ((4, 3), logs),
        ((2, 3), logs),
        ((3, 3), roots),
        ((1, 3), logs),
    ] {
        res.colony
            .ground_items
            .insert(tile, ItemStack::of(ItemSpec::raw(kind, None), 10));
        if tile != (1, 3) {
            res.colony.zone_of_tile.insert(tile, 1);
        }
    }
    let caravan = Caravan {
        id: 1,
        neighbour: 0,
        goods: Vec::new(),
        pos: (0, 0),
        path: Vec::new(),
        state: VisitState::Waiting { since: 0 },
        day: 0,
        spot: Some((0, 0)),
        owed: vec![((2, 3), logs, 2), ((2, 3), logs, 4), ((4, 3), logs, 10)],
        trades: 0,
    };
    res.colony.neighbours.caravans.push(caravan.clone());
    let items_before = res.colony.ground_items.clone();
    let commands_before = res.colony.command_log.clone();
    let view = collect_caravan(&world, &res, 1);
    assert_eq!(
        view.stock.iter().map(|row| row.0).collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
    assert!(
        view.stock.iter().all(|row| row.3 == 10),
        "raw amounts remain compatible"
    );
    assert_eq!(
        view.stock_available_count,
        vec![4, 0, 0],
        "owed and unaged food are unavailable"
    );
    for (row, &available) in view.stock.iter().zip(&view.stock_available_count) {
        let tile = (row.0, row.1);
        if available > 0 {
            assert!(trade::values_of(&res, &caravan, &[(tile, available)], &[]).is_some());
        }
        assert!(trade::values_of(&res, &caravan, &[(tile, available + 1)], &[]).is_none());
    }
    assert_eq!(res.colony.ground_items, items_before);
    assert_eq!(res.colony.command_log, commands_before);
    assert_eq!(res.colony.neighbours.caravans, vec![caravan]);
}

fn until(engine: &mut SimEngine, limit: u64, done: impl Fn(&SimEngine) -> bool) {
    while !done(engine) && engine.current_tick() < limit {
        engine.tick();
    }
}

#[test]
fn the_neighbour_reads_follow_the_world() {
    let mut engine = sim_test::colony_engine(3);
    until(&mut engine, 13 * DAY, |e| {
        e.resources.colony.neighbours.waiting_wave().is_some()
    });
    let v = collect_neighbours(&engine.world, &engine.resources);
    assert_eq!(v.neighbours.len(), 2);
    assert_eq!((v.neighbours[0].0, v.neighbours[1].0), (0, 1), "by id");
    assert_ne!(v.neighbours[0].2, v.neighbours[1].2, "different edges");
    let w = engine
        .resources
        .colony
        .neighbours
        .waiting_wave()
        .cloned()
        .expect("a wave waits");
    let row = v
        .waves
        .iter()
        .find(|r| r.0 == w.id)
        .expect("the wave's row");
    assert_eq!(row.2, 1, "waiting");
    assert_eq!(row.5 as usize, w.people.len());
    let VisitState::Waiting { since } = w.state else {
        panic!("waiting")
    };
    assert_eq!(row.6, (since + DAY) as i64, "deadline = arrival + one day");
    // The wave's people: reserved ids, top three knowledge by ‰ with the practitioner mark.
    let wv = collect_wave(&engine.resources, i64::from(w.id));
    assert!(wv.found);
    assert_eq!(wv.people.len(), w.people.len());
    let d = defs();
    for (p, spec) in wv.people.iter().zip(&w.people) {
        assert_eq!(p.0, spec.agent);
        assert!(p.0 > 0, "an id was reserved");
        let best = spec.knowledge.iter().map(|k| k.1).max().unwrap_or(0);
        assert_eq!(p.4[0].1, i32::from(best), "the first slot is the best");
        assert!(p.4[0].1 >= p.4[1].1 && p.4[1].1 >= p.4[2].1, "ordered by ‰");
        // The worn top comes from the data's `migrant_top` (a hide wrap, code 1) for those who arrive in one.
        assert_eq!(p.5, if spec.wrap { 1 } else { 0 }, "the top code");
        for (node, pm, practice) in p.4 {
            if node >= 0 {
                assert_eq!(practice, pm as u16 >= d.threshold(node as u8));
            }
        }
    }
    // Accepting gives the people the reserved ids.
    let r = sim_systems::commands::submit(
        &mut engine,
        sim_core::colony::Command::AcceptMigrants { wave: w.id },
    );
    assert!(r.accepted);
    let joined = engine.resources.colony.neighbours.waves[0].joined.clone();
    let reserved: Vec<u64> = w.people.iter().map(|p| p.agent).collect();
    assert_eq!(joined, reserved);
    // The fleeing column has one row per person.
    let rows = engine
        .world
        .query::<(
            &sim_core::components::Agent,
            &sim_core::components::Position,
        )>()
        .iter()
        .count();
    assert_eq!(collect_fleeing_column(&engine.world).len(), rows);
    // A caravan: its goods in order with values, the stock in (y, x) order.
    until(&mut engine, 30 * DAY, |e| {
        e.resources.colony.neighbours.trading_caravan().is_some()
    });
    let c = engine
        .resources
        .colony
        .neighbours
        .trading_caravan()
        .cloned()
        .expect("a caravan trades");
    let cv = collect_caravan(&engine.world, &engine.resources, i64::from(c.id));
    assert!(cv.found);
    assert_eq!(cv.goods.len(), c.goods.len());
    for (g, row) in c.goods.iter().zip(&cv.goods) {
        assert_eq!((row.0, row.1, row.2), (g.kind.code(), g.count, g.quality));
        assert_eq!(row.3, sim_core::colony::values::value(g.kind, g.quality));
    }
    assert!(
        cv.stock
            .windows(2)
            .all(|w| (w[0].1, w[0].0) < (w[1].1, w[1].0)),
        "stock in (y, x) order"
    );
    assert_eq!((cv.buy_permille, cv.sell_permille), (800, 1_200));
    assert!(!collect_wave(&engine.resources, 999).found);
    assert!(!collect_caravan(&engine.world, &engine.resources, -1).found);
}

#[test]
fn the_baseline_world_has_no_neighbours() {
    let engine = sim_test::baseline_engine(0);
    let v = collect_neighbours(&engine.world, &engine.resources);
    assert!(
        v.neighbours.is_empty()
            && v.waves.is_empty()
            && v.caravans.is_empty()
            && v.clues.is_empty()
    );
    assert!(!collect_wave(&engine.resources, 1).found);
    assert!(!collect_caravan(&engine.world, &engine.resources, 1).found);
    assert!(collect_fleeing_column(&engine.world)
        .iter()
        .all(|f| *f == 0));
}

#[test]
fn wave_initial_food_demand_scales_with_people_and_calendar_without_mutation() {
    use sim_core::colony::neighbours::{MigrantSpec, Wave};
    use sim_core::rules::WorldRules;
    use sim_engine::SimResources;

    let mut res = SimResources::new(20, 20, sim_core::MaterialRegistry::new());
    res.rules = WorldRules::colony(0);
    res.colony.neighbours.waves.push(Wave {
        id: 7,
        neighbour: 0,
        people: vec![
            MigrantSpec {
                agent: 20,
                key: 1,
                female: false,
                age_years: 20,
                knowledge: Vec::new(),
                wrap: false,
            };
            4
        ],
        pos: (2, 2),
        path: Vec::new(),
        state: VisitState::Waiting { since: 0 },
        day: 0,
        answer: None,
        joined: Vec::new(),
    });
    let commands = res.colony.command_log.clone();
    // Need rates are per minute (v5 M1b): a day of any tick length needs the same food.
    for (ticks_per_day, expected) in [(1_440, 9.6), (720, 9.6)] {
        res.ticks_per_day = ticks_per_day;
        let waves = res.colony.neighbours.waves.clone();
        let view = collect_wave(&res, 7);
        assert!(view.found);
        assert_eq!(view.people.len(), 4);
        assert!((view.food_need_per_day - expected).abs() < 1e-9);
        assert_eq!(res.colony.neighbours.waves, waves);
        assert_eq!(res.colony.command_log, commands);
    }
    res.colony.neighbours.waves[0].people.clear();
    assert_eq!(collect_wave(&res, 7).food_need_per_day, 0.0);
    assert!(!collect_wave(&res, 99).found);
    assert_eq!(collect_wave(&res, 99).food_need_per_day, 0.0);
    res.rules = WorldRules::baseline(0);
    assert!(!collect_wave(&res, 7).found);
    assert_eq!(collect_wave(&res, 7).food_need_per_day, 0.0);
}

#[test]
fn wave_roofed_capacity_excludes_disconnected_beds_and_fails_closed() {
    use sim_core::colony::materials::OAK;
    use sim_core::colony::neighbours::{MigrantSpec, Wave};
    use sim_core::components::Settlement;
    use sim_core::nav::{CostMap, COST_PLAIN};
    use sim_core::rooms::{Room, RoomRole};
    use sim_core::rules::WorldRules;
    use sim_engine::SimResources;

    let mut res = SimResources::new(12, 6, sim_core::MaterialRegistry::new());
    res.rules = WorldRules::colony(0);
    let mut settlement = Settlement::new_with_id(1, 0);
    settlement.formation_tile = (1, 2);
    res.settlements.insert(1, settlement);
    let mut map = CostMap::new(12, 6);
    for y in 0..6 {
        map.set((5, y), 0);
    }
    res.nav.install(map);
    for (id, bed, roofed) in [(1, (2, 2), true), (2, (8, 2), true), (3, (3, 2), false)] {
        res.colony.beds.insert(bed, OAK);
        res.colony.room_of_tile.insert(bed, id);
        res.colony.rooms.insert(
            id,
            Room {
                dwelling_kind: None,
                id,
                tiles: [bed].into(),
                doors: [(bed.0, bed.1 - 1)].into(),
                roofed,
                role: RoomRole::Bedroom,
                dug: false,
            },
        );
    }
    res.colony.neighbours.waves.push(Wave {
        id: 7,
        neighbour: 0,
        people: vec![MigrantSpec {
            agent: 20,
            key: 1,
            female: false,
            age_years: 20,
            knowledge: Vec::new(),
            wrap: false,
        }],
        pos: (1, 2),
        path: Vec::new(),
        state: VisitState::Waiting { since: 0 },
        day: 0,
        answer: None,
        joined: Vec::new(),
    });
    let rooms = res.colony.rooms.clone();
    let beds = res.colony.beds.clone();
    let commands = res.colony.command_log.clone();
    let version = res.nav.version;
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, 1);
    assert_eq!(res.colony.rooms, rooms);
    assert_eq!(res.colony.beds, beds);
    assert_eq!(res.colony.command_log, commands);
    assert_eq!(res.nav.version, version);
    res.nav.set_cost((5, 2), COST_PLAIN);
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, 2);
    res.settlements.insert(2, Settlement::new_with_id(2, 0));
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, -1);
    res.settlements.remove(&2);
    assert_eq!(collect_wave(&res, 999).reachable_roofed_beds, -1);
    let settlement = res.settlements.remove(&1).unwrap();
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, -1);
    res.settlements.insert(1, settlement);
    res.nav.install(CostMap::default());
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, -1);
    res.nav.install(CostMap::new(12, 6));
    res.colony.neighbours.waves[0].people.clear();
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, -1);
    res.settlements.clear();
    assert_eq!(collect_wave(&res, 7).reachable_roofed_beds, -1);
}
