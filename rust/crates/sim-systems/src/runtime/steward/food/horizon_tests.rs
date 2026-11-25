//! Winter horizons and food-cap procurement boundaries.
use hecs::World;
use sim_core::colony::food::PlantState;
use sim_core::colony::steward::{Action, FoodPlan};
use sim_core::colony::{Command, ItemKind, ItemSpec, RecipeKind};
use sim_core::components::{Agent, Position, Settlement};
use sim_core::rules::WorldRules;
use sim_engine::SimResources;

fn fixture() -> (World, SimResources, FoodPlan) {
    let mut world = World::new();
    let mut res = SimResources::new(16, 16, sim_core::MaterialRegistry::new());
    res.rules = WorldRules::colony(1);
    res.rules.clock_offset_ticks = 0;
    res.ticks_per_day = res.rules.calendar.ticks_per_day;
    res.current_tick = 14 * res.ticks_per_day;
    let mut settlement = Settlement::new_with_id(1, 0);
    settlement.formation_tile = (8, 8);
    res.settlements.insert(1, settlement);
    world.spawn((Agent { id: 1 }, Position::new(8, 8)));
    assert!(
        crate::commands::apply_command(
            &mut world,
            &mut res,
            Command::AddStockpile {
                x0: 7,
                y0: 7,
                x1: 8,
                y1: 7
            }
        )
        .accepted
    );
    let mut policy = sim_core::colony::steward::rules()
        .expect("rules")
        .rules
        .iter()
        .find_map(|rule| match &rule.action {
            Action::FoodPlan(p) => Some(p.clone()),
            _ => None,
        })
        .expect("food policy");
    // Pre-CONTENT1 winter-target mechanics; the lean-season reserve has its own tests (lean_tests.rs).
    policy.lean = None;
    policy.winter_keep_days = 6;
    policy.recipes.clear();
    policy.vessel_recipes.clear();
    (world, res, policy)
}

#[test]
fn winter_horizon_counts_expiry_at_end_but_not_the_previous_day() {
    let (world, mut res, policy) = fixture();
    let roots = ItemKind::from_name("roots").expect("roots");
    for (tile, born, count) in [((7, 7), 13, 3), ((8, 7), 14, 5)] {
        crate::runtime::food::items::create_ground(
            &mut res,
            tile,
            ItemSpec::raw(roots, None),
            count,
            born,
            crate::runtime::food::items::FoodSource::Harvest,
        )
        .expect("actual stock");
    }
    let facts = super::summary(&world, &res, &policy);
    assert_eq!(facts.stored_units, 8);
    assert_eq!(
        facts.winter_units, 5,
        "expiry23 does not cover [18,24), expiry24 does"
    );
}

#[test]
fn winter_horizon_harvest_accepts_same_expiry_boundary_as_stored_food() {
    let (world, mut res, policy) = fixture();
    let catalog = sim_core::colony::content::installed_or_bundled();
    let species = catalog.plant_by_name("wild_root").expect("root plant");
    res.food.plants.insert(
        (9, 8),
        PlantState {
            species,
            units_left: 5,
            next_regrow_day: u32::MAX,
        },
    );
    crate::runtime::food::items::create_ground(
        &mut res,
        (7, 7),
        ItemSpec::raw(ItemKind::from_name("roots").unwrap(), None),
        5,
        13,
        crate::runtime::food::items::FoodSource::Harvest,
    )
    .unwrap();
    let facts = super::summary(&world, &res, &policy);
    assert_eq!((facts.usable_units, facts.winter_units), (5, 0));
    assert!(facts.usable_units >= super::harvest::targets(&policy, &facts).0);
    assert!(super::cooking::food_headroom(&world, &res, &policy, &facts) > 0);
    let commands = super::harvest::plan(&world, &res, &policy, &facts);
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::DesignateHarvest { .. })),
        "fresh day14 roots expire24 and must fill the winter-only gap: {commands:?}"
    );
}

fn food_cap_fixture(stored: u16, reserve_roots: bool) -> (World, SimResources, FoodPlan) {
    let (mut world, mut res, mut policy) = fixture();
    res.current_tick = 6 * res.ticks_per_day;
    policy.reserve_days = 2;
    let roots = ItemKind::from_name("roots").expect("roots");
    if stored > 0 {
        crate::runtime::food::items::create_ground(
            &mut res,
            (7, 7),
            ItemSpec::raw(roots, None),
            stored,
            6,
            crate::runtime::food::items::FoodSource::Debug,
        )
        .expect("physical fresh stock");
    }
    let catalog = sim_core::colony::content::installed_or_bundled();
    let berry = catalog.plant_by_name("berry_bush").expect("berry plant");
    res.food.plants.insert(
        (9, 8),
        PlantState {
            species: berry,
            units_left: 4,
            next_regrow_day: u32::MAX,
        },
    );
    assert!(crate::runtime::food::plants::harvestable(&res, (9, 8)));
    if reserve_roots {
        let species = catalog.plant_by_name("wild_root").expect("root plant");
        res.food.plants.insert(
            (10, 8),
            PlantState {
                species,
                units_left: 5,
                next_regrow_day: u32::MAX,
            },
        );
        assert!(
            crate::commands::apply_command(
                &mut world,
                &mut res,
                Command::DesignateHarvest {
                    x0: 10,
                    y0: 8,
                    x1: 10,
                    y1: 8
                },
            )
            .accepted
        );
    }
    let facts = super::summary(&world, &res, &policy);
    assert_eq!(facts.adults, 1);
    assert_eq!(facts.daily_milli, 2400);
    assert_eq!(facts.usable_units, u64::from(stored));
    assert!(
        !facts.preparing,
        "day6 precedes the winter preparation window"
    );
    assert_eq!(facts.groups.contains("root"), stored > 0);
    assert!(!facts.groups.contains("fruit"));
    assert!(super::dependencies::ingredient_deficits(&world, &res, &policy, &facts).is_empty());
    (world, res, policy)
}

#[test]
fn winter_only_gap_does_not_admit_non_durable_diversity_forage() {
    for stored in [0, 5] {
        let (world, mut res, mut policy) = fixture();
        policy.reserve_days = 2;
        policy.cultivation = None;
        let roots = ItemKind::from_name("roots").expect("roots");
        if stored > 0 {
            crate::runtime::food::items::create_ground(
                &mut res,
                (7, 7),
                ItemSpec::raw(roots, None),
                stored,
                14,
                crate::runtime::food::items::FoodSource::Debug,
            )
            .expect("physical fresh food");
        }
        let catalog = sim_core::colony::content::installed_or_bundled();
        let species = catalog.plant_by_name("berry_bush").expect("berry plant");
        res.food.plants.insert(
            (9, 8),
            PlantState {
                species,
                units_left: 4,
                next_regrow_day: u32::MAX,
            },
        );
        assert!(crate::runtime::food::plants::harvestable(&res, (9, 8)));
        let facts = super::summary(&world, &res, &policy);
        assert_eq!(super::harvest::targets(&policy, &facts), (5, 22));
        assert_eq!(facts.usable_units, u64::from(stored));
        assert_eq!(facts.winter_units, u64::from(stored));
        assert!(!facts.groups.contains("fruit"));
        assert!(super::dependencies::ingredient_deficits(&world, &res, &policy, &facts).is_empty());
        assert!(super::dependencies::seed_inputs(&world, &res, &policy, &facts).is_empty());
        let expected = if stored == 0 {
            vec![Command::DesignateHarvest {
                x0: 9,
                y0: 8,
                x1: 9,
                y1: 8,
            }]
        } else {
            Vec::new()
        };
        assert_eq!(
            super::harvest::plan(&world, &res, &policy, &facts),
            expected,
            "stored={stored}; winter-only demand must not admit berries solely for fruit diversity"
        );
        res.steward.vetoes.insert(
            sim_core::colony::steward::Target::Tile(9, 8),
            res.current_tick + res.ticks_per_day,
        );
        assert!(super::harvest::plan(&world, &res, &policy, &facts).is_empty());
    }
}

#[test]
fn food_cap_stops_diversity_at_target_but_keeps_a_real_whole_plant_gap() {
    // One warm adult's two-day target is ceil(2.4 * 2) = 5 food units.
    for stored in [5, 4] {
        let (world, res, policy) = food_cap_fixture(stored, false);
        let facts = super::summary(&world, &res, &policy);
        let commands = super::harvest::plan(&world, &res, &policy, &facts);
        let expected = if stored == 5 {
            Vec::new()
        } else {
            // A one-unit gap permits one indivisible four-berry harvest.
            vec![Command::DesignateHarvest {
                x0: 9,
                y0: 8,
                x1: 9,
                y1: 8,
            }]
        };
        assert_eq!(
            commands, expected,
            "stored={stored}; target=5; berry yield=4"
        );
    }
}

#[test]
fn food_cap_counts_reserved_harvest_before_admitting_diversity() {
    let (world, res, policy) = food_cap_fixture(3, true);
    assert_eq!(
        res.colony.designations.get(&(10, 8)),
        Some(&sim_core::colony::Designation::Harvest),
    );
    // 3 fresh units + one already ordered 5-root plant = 8, covering target5.
    // Its existing whole-plant residual does not justify another 4-berry order.
    assert_eq!(res.food.plants[&(10, 8)].units_left, 5);
    let facts = super::summary(&world, &res, &policy);
    let commands = super::harvest::plan(&world, &res, &policy, &facts);
    assert!(
        commands.is_empty(),
        "stored3 + reserved5 >= target5: {commands:?}"
    );
}

#[test]
fn replacement_area_has_a_floor_even_when_wild_stores_are_full() {
    let catalog = sim_core::colony::content::installed_or_bundled();
    let crop = catalog.crop_by_name("emmer").expect("emmer data");
    let policy = sim_core::colony::steward::CultivationPlan {
        crop,
        replacement_permille: 300,
        net_units_per_tile: 12,
        area_cap_permille: 1250,
        batch: 4,
    };
    let (world, res, food_policy) = fixture();
    for (daily, annual, target, cap) in [
        (24000, 648000, 17, 21),
        (48000, 1296000, 33, 41),
        (96000, 2592000, 65, 81),
    ] {
        let mut facts = super::summary(&world, &res, &food_policy);
        facts.warm_daily_milli = daily;
        for current_daily in [daily, daily * 3 / 2] {
            facts.daily_milli = current_daily;
            assert_eq!(
                super::annual_food_milli(&res, &food_policy, &facts, 24),
                annual,
                "current Cold does not resize the yearly replacement target"
            );
            assert_eq!(super::cultivation_area(&policy, annual), (target, cap));
            assert!(cap * 1000 <= target * 1250);
        }
    }
}

#[test]
fn full_wild_food_store_still_accepts_replacement_fields_once() {
    let (mut world, mut res, policy) = food_cap_fixture(5, false);
    let facts = super::summary(&world, &res, &policy);
    assert_eq!(facts.usable_units, 5);
    let commands = super::field_orders(&world, &res, &policy, &facts);
    assert_eq!(commands.len(), 2, "one adult needs ceil(64.8*0.3/12) tiles");
    for command in commands {
        assert!(crate::commands::apply_command(&mut world, &mut res, command).accepted);
    }
    assert_eq!(res.cultivation.fields.len(), 2);
    assert!(super::field_orders(&world, &res, &policy, &facts).is_empty());
}

#[test]
fn seed_bootstrap_uses_real_grain_harvest_despite_full_food_budget() {
    let (world, mut res, policy) = food_cap_fixture(5, false);
    res.current_tick = 9 * res.ticks_per_day;
    let catalog = sim_core::colony::content::installed_or_bundled();
    let grain = catalog.plant_by_name("wild_grain").expect("grain plant");
    res.food.plants.insert(
        (10, 8),
        PlantState {
            species: grain,
            units_left: 6,
            next_regrow_day: u32::MAX,
        },
    );
    assert!(crate::runtime::food::plants::harvestable(&res, (10, 8)));
    let mut facts = super::summary(&world, &res, &policy);
    facts.preparing = false;
    let seed = ItemKind::from_name("emmer_seed").expect("seed");
    assert_eq!(super::seed_reserve(&res, &policy, &facts), Some((seed, 4)));
    assert_eq!(
        super::harvest::plan(&world, &res, &policy, &facts),
        vec![Command::DesignateHarvest {
            x0: 10,
            y0: 8,
            x1: 10,
            y1: 8,
        }]
    );
    assert_eq!(
        facts.pieces.get(&seed),
        None,
        "planner never invents seed stock"
    );
}

#[test]
fn cooking_shares_the_raw_food_reserve_without_double_counting_cooked_stock() {
    use sim_core::colony::knowledge::{self, Knowledge, KnowledgeEntry, Source};
    use sim_core::colony::{BillMode, Workshop};
    let recipe = RecipeKind::from_name("porridge").expect("recipe");
    for raw in [5, 4, 0] {
        let (mut world, mut res, mut policy) = food_cap_fixture(raw, false);
        let person = world.query::<&Agent>().iter().next().expect("adult").0;
        world
            .insert_one(
                person,
                Knowledge::from_entries(
                    knowledge::defs()
                        .nodes
                        .iter()
                        .map(|node| KnowledgeEntry::new(node.id, Source::Oral, 1000, 0))
                        .collect(),
                ),
            )
            .expect("real cooking practitioner");
        policy.cultivation = None;
        policy.recipes = vec![recipe];
        res.rules.colony.as_mut().expect("colony").knowledge = None;
        res.fires.insert(1, sim_engine::FireState { lit: true });
        res.colony.workshops.insert(
            1,
            Workshop {
                id: 1,
                kind: recipe.recipe().expect("recipe").workshop,
                top_left: (8, 8),
                size: (1, 1),
                bills: vec![],
                shelf: vec![],
                active: None,
            },
        );
        let grain = ItemKind::from_name("wild_grain").expect("grain");
        crate::runtime::food::items::create_ground(
            &mut res,
            (6, 7),
            ItemSpec::raw(grain, None),
            4,
            6,
            crate::runtime::food::items::FoodSource::Harvest,
        )
        .expect("actual grain");
        if raw == 0 {
            crate::runtime::food::items::create_ground(
                &mut res,
                (7, 7),
                ItemSpec::raw(recipe.recipe().expect("recipe").output.0, None),
                3,
                6,
                crate::runtime::food::items::FoodSource::Harvest,
            )
            .expect("actual cooked stock");
        }
        let facts = super::summary(&world, &res, &policy);
        assert_eq!(facts.cooked_units, if raw == 0 { 3 } else { 0 });
        let commands = super::cooking::plan(&world, &res, &policy, &facts);
        let target = commands.iter().find_map(|command| match command {
            Command::AddBill {
                recipe: found,
                mode: BillMode::Maintain(n),
                ..
            } if *found == recipe => Some(*n),
            _ => None,
        });
        if raw == 0 {
            assert_eq!(
                crate::runtime::jobs::bills::bill_count(
                    &world,
                    &res,
                    recipe.recipe().expect("recipe").output.0,
                ),
                3,
                "Maintain3 is already satisfied by physical meals"
            );
        }
        let expected = match raw {
            0 => Some(3),
            4 => Some(1),
            _ => None,
        };
        assert_eq!(target, expected,
            "real shared allocation: raw{raw}; existing cooked stock fills its quota once: {commands:?}");
    }
}

#[test]
fn nonfood_seed_bootstrap_harvest_has_no_edible_credit_and_stops_with_physical_input() {
    let (mut world, mut res, mut policy) = food_cap_fixture(5, false);
    let catalog = sim_core::colony::content::installed_or_bundled();
    policy
        .cultivation
        .as_mut()
        .expect("cultivation policy")
        .crop = catalog.crop_by_name("flax").expect("flax");
    res.current_tick = 9 * res.ticks_per_day;
    let species = catalog.plant_by_name("wild_flax").expect("wild flax");
    let item = catalog.plant(species).expect("plant").yield_item;
    assert!(item.definition().food.is_none());
    res.food.plants.insert(
        (10, 8),
        PlantState {
            species,
            units_left: 4,
            next_regrow_day: u32::MAX,
        },
    );
    assert!(crate::runtime::food::plants::harvestable(&res, (10, 8)));
    let mut facts = super::summary(&world, &res, &policy);
    facts.preparing = false;
    let discovery_grain =
        ItemKind::from_name("wild_grain").expect("authored cultivation discovery");
    let reserved = super::dependencies::seed_inputs(&world, &res, &policy, &facts);
    assert_eq!(
        reserved.get(&discovery_grain),
        Some(&6),
        "flax conversion inputs must not erase the separate cultivation discovery floor"
    );
    let commands = super::harvest::plan(&world, &res, &policy, &facts);
    assert_eq!(
        commands,
        vec![Command::DesignateHarvest {
            x0: 10,
            y0: 8,
            x1: 10,
            y1: 8
        }]
    );
    assert!(crate::commands::apply_command(&mut world, &mut res, commands[0].clone()).accepted);
    assert!(
        super::harvest::plan(&world, &res, &policy, &facts).is_empty(),
        "accepted input harvest counts once"
    );
    res.colony.designations.clear();
    res.colony.ground_items.insert(
        (10, 7),
        sim_core::colony::ItemStack::of(ItemSpec::raw(item, None), 100),
    );
    let after = super::summary(&world, &res, &policy);
    assert_eq!(after.usable_units, facts.usable_units);
    let mut after = after;
    after.preparing = false;
    assert!(
        super::harvest::plan(&world, &res, &policy, &after).is_empty(),
        "physical stalks end bootstrap harvesting"
    );
}

#[test]
fn durable_wild_harvest_keeps_capacity_for_executable_grain() {
    use sim_core::colony::knowledge::{self, Knowledge, KnowledgeEntry, Source};
    use sim_core::colony::{Bill, BillMode, Workshop};
    for stored in [213u16, 211, 203] {
        let (mut world, mut res, mut policy) = fixture();
        for id in 2..=10 {
            world.spawn((Agent { id }, Position::new(8, 8)));
        }
        let person = world.query::<&Agent>().iter().next().unwrap().0;
        world
            .insert_one(
                person,
                Knowledge::from_entries(
                    knowledge::defs()
                        .nodes
                        .iter()
                        .map(|n| KnowledgeEntry::new(n.id, Source::Oral, 1000, 0))
                        .collect(),
                ),
            )
            .unwrap();
        res.rules.colony.as_mut().unwrap().knowledge = None;
        res.fires.insert(1, sim_engine::FireState { lit: true });
        policy.cultivation = None;
        let recipe = RecipeKind::from_name("porridge").unwrap();
        policy.recipes = vec![recipe];
        res.colony.workshops.insert(
            1,
            Workshop {
                id: 1,
                kind: recipe.recipe().unwrap().workshop,
                top_left: (8, 8),
                size: (1, 1),
                bills: vec![Bill {
                    id: 1,
                    recipe,
                    mode: BillMode::Maintain(3),
                    done: 0,
                    suspended: false,
                    auto: true,
                }],
                shelf: vec![],
                active: Some(1),
            },
        );
        let roots = ItemKind::from_name("roots").unwrap();
        for i in 0..8u16 {
            let count = stored.saturating_sub(i * 30).min(30);
            if count > 0 {
                crate::runtime::food::items::create_ground(
                    &mut res,
                    (u32::from(i), 2),
                    ItemSpec::raw(roots, None),
                    count,
                    14,
                    crate::runtime::food::items::FoodSource::Harvest,
                )
                .unwrap();
            }
        }
        crate::runtime::food::items::create_ground(
            &mut res,
            (6, 7),
            ItemSpec::raw(ItemKind::from_name("wild_grain").unwrap(), None),
            2,
            14,
            crate::runtime::food::items::FoodSource::Harvest,
        )
        .unwrap();
        let species = sim_core::colony::content::installed_or_bundled()
            .plant_by_name("hazel")
            .unwrap();
        for tile in [(9, 8), (10, 8)] {
            res.food.plants.insert(
                tile,
                PlantState {
                    species,
                    units_left: 8,
                    next_regrow_day: u32::MAX,
                },
            );
            assert!(crate::runtime::food::plants::harvestable(&res, tile));
        }
        let facts = super::summary(&world, &res, &policy);
        assert_eq!(
            (facts.usable_units, facts.winter_units),
            (u64::from(stored), 0)
        );
        assert_eq!(super::harvest::targets(&policy, &facts).1, 216);
        assert_eq!(
            super::cooking::convertible_immediate(&world, &res, &policy, &facts),
            3
        );
        let commands = super::harvest::plan(&world, &res, &policy, &facts);
        assert_eq!(
            commands.len(),
            match stored {
                213 => 0,
                211 => 1,
                _ => 2,
            },
            "stored{stored}: {commands:?}"
        );
        if stored == 203 {
            let job = sim_core::colony::Job {
                kind: sim_core::colony::JobKind::Harvest { plant: (9, 8) },
                stage: sim_core::colony::JobStage::Working { ticks_left: 1 },
                taken_at: res.current_tick,
                amount: 8,
                item: ItemKind::from_name("hazelnuts").unwrap(),
                material: None,
                fetch: None,
                best_distance: 0,
                progress_tick: res.current_tick,
            };
            world.insert_one(person, job).unwrap();
            for marked in [false, true] {
                if marked {
                    res.colony
                        .designations
                        .insert((9, 8), sim_core::colony::Designation::Harvest);
                }
                let commands = super::harvest::plan(&world, &res, &policy, &facts);
                assert_eq!(
                    commands.len(),
                    1,
                    "capacity10 minus accepted8 leaves2, once; marked={marked}: {commands:?}"
                );
                assert!(matches!(
                    commands[0],
                    Command::DesignateHarvest { x0: 10, y0: 8, .. }
                ));
            }
            res.colony.designations.clear();
            let plant = res.food.plants.remove(&(9, 8)).unwrap();
            res.food.plants.insert((15, 8), plant);
            res.food.plants.insert(
                (11, 8),
                PlantState {
                    species,
                    units_left: 8,
                    next_regrow_day: u32::MAX,
                },
            );
            world
                .get::<&mut sim_core::colony::Job>(person)
                .unwrap()
                .kind = sim_core::colony::JobKind::Harvest { plant: (15, 8) };
            policy.forage_radius = 5;
            assert_eq!(
                super::harvest::plan(&world, &res, &policy, &facts).len(),
                1,
                "outside-radius accepted work still uses shared capacity"
            );
        }
    }
}

/// D-CONTENT1-9: a migrant wave that gathers more than it eats does not make a sufficient spring
/// horizon short; the same wave as pure eaters does.
#[test]
fn joiners_net_contribution_decides_the_spring_horizon() {
    let (world, mut res, policy) = fixture();
    res.current_tick = 2 * res.ticks_per_day;
    let roots = ItemKind::from_name("roots").expect("roots");
    crate::runtime::food::items::create_ground(
        &mut res,
        (7, 7),
        ItemSpec::raw(roots, None),
        8,
        2,
        crate::runtime::food::items::FoodSource::Harvest,
    )
    .expect("actual stock");
    assert!(
        !super::horizon_short(&world, &res, &policy, 0),
        "the village alone is fed"
    );
    assert!(
        super::horizon_short(&world, &res, &policy, 4),
        "4 eaters make it short"
    );
    let mut joiners = super::Joiners::eaters(4, &policy);
    assert_eq!(joiners.net_milli, 4 * 2400);
    joiners.net_milli = -100;
    assert!(
        !super::horizon_short_with(&world, &res, &policy, joiners),
        "4 gatherers who bring in more than they eat keep it"
    );
}
