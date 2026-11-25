//! Passive production ownership, wet-time and capacity regressions.
use super::{craft, processing};
use hecs::{Entity, World};
use sim_core::colony::workshop::{recipes, Recipe};
use sim_core::colony::{
    Bill, BillMode, CancelReason, ItemKind, ItemSpec, ItemStack, Job, JobKind, JobStage, Workshop,
};
use sim_core::components::{Agent, Position};
use sim_engine::SimResources;

fn scene(recipe: &'static Recipe) -> (World, SimResources, Entity, Job) {
    let mut world = World::new();
    let mut res = SimResources::new(6, 6, sim_core::MaterialRegistry::new());
    res.rules = sim_core::rules::WorldRules::colony(0);
    res.rules.colony.as_mut().expect("colony").knowledge = None;
    let mut shelf = Vec::new();
    for &(kind, count) in &recipe.inputs {
        shelf.push(ItemStack::of(ItemSpec::raw(kind, None), count));
        res.colony.item_ledger.create(kind, u64::from(count));
    }
    res.colony.workshops.insert(
        1,
        Workshop {
            id: 1,
            kind: recipe.workshop,
            top_left: (2, 2),
            size: (1, 1),
            bills: vec![Bill {
                id: 1,
                recipe: recipe.id,
                mode: BillMode::Make(2),
                done: 0,
                suspended: false,
                auto: false,
            }],
            shelf,
            active: Some(1),
        },
    );
    let index = res.tile_grid.idx(1, 2);
    res.tile_grid.terrain_type[index] = sim_core::TerrainType::River;
    let job = Job {
        kind: JobKind::Craft {
            workshop: 1,
            bill: 1,
            at: (2, 3),
        },
        stage: JobStage::Working { ticks_left: 0 },
        taken_at: 0,
        amount: 0,
        item: recipe.output.0,
        material: None,
        fetch: None,
        best_distance: 0,
        progress_tick: 0,
    };
    let person = world.spawn((Agent { id: 1 }, Position::new(2, 3)));
    (world, res, person, job)
}

fn passive_recipe() -> &'static Recipe {
    recipes()
        .iter()
        .find(|recipe| recipe.process.is_some())
        .expect("passive recipe")
}

fn start_and_finish(world: &mut World, res: &mut SimResources, person: Entity, job: &mut Job) {
    assert!(craft::start(world, res, person, job, 1, 1).is_some());
    assert!(craft::finish_craft(world, res, 1, person, job));
}

#[test]
fn wet_time_pauses_without_double_consumption_and_owns_its_slot() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    start_and_finish(&mut world, &mut res, person, &mut job);
    assert_eq!(res.processing.pending.len(), 1);
    assert_eq!(res.colony.item_ledger.created_of(recipe.output.0), 0);
    let input = recipe.inputs[0];
    assert_eq!(
        res.colony.item_ledger.consumed_of(input.0),
        u64::from(input.1)
    );
    assert!(!processing::permitted(
        &res,
        &res.colony.workshops[&1],
        recipe
    ));
    let remaining = res.processing.pending[0].remaining_ticks;
    processing::advance(&mut res);
    assert_eq!(res.processing.pending[0].remaining_ticks, remaining - 1);
    let index = res.tile_grid.idx(1, 2);
    res.tile_grid.terrain_type[index] = sim_core::TerrainType::Plain;
    res.current_tick += 1_000_000;
    processing::advance(&mut res);
    assert_eq!(res.processing.pending[0].remaining_ticks, remaining - 1);
    res.tile_grid.terrain_type[index] = sim_core::TerrainType::River;
    for _ in 1..remaining {
        processing::advance(&mut res);
    }
    assert!(res.processing.pending.is_empty());
    assert_eq!(
        res.colony.ground_total(recipe.output.0),
        u64::from(recipe.output.1)
    );
    assert_eq!(
        res.colony.item_ledger.created_of(recipe.output.0),
        u64::from(recipe.output.1)
    );
    assert_eq!(
        res.colony.item_ledger.consumed_of(input.0),
        u64::from(input.1)
    );
    super::invariants::check(&world, &res).expect("exact ledger");
}

#[test]
fn dry_pit_and_missing_spindle_cannot_consume_inputs() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    let index = res.tile_grid.idx(1, 2);
    res.tile_grid.terrain_type[index] = sim_core::TerrainType::Plain;
    assert!(craft::start(&mut world, &mut res, person, &mut job, 1, 1).is_none());
    assert_eq!(res.colony.item_ledger.transforms, 0);
    let recipe = recipes()
        .iter()
        .find(|recipe| {
            recipe
                .tool
                .as_ref()
                .is_some_and(|tool| tool.capability != "cutter")
        })
        .expect("spinning recipe");
    let (mut world, mut res, person, mut job) = scene(recipe);
    assert!(craft::start(&mut world, &mut res, person, &mut job, 1, 1).is_none());
    let tool = recipe.tool.as_ref().expect("tool").preferred_item;
    res.colony
        .workshops
        .get_mut(&1)
        .expect("shop")
        .shelf
        .push(ItemStack::of(ItemSpec::raw(tool, None), 1));
    res.colony.item_ledger.create(tool, 1);
    start_and_finish(&mut world, &mut res, person, &mut job);
    assert_eq!(res.colony.workshops[&1].shelved(tool), 1);
    assert_eq!(res.colony.item_ledger.consumed_of(tool), 0);
    assert_eq!(res.colony.wildlife.tallies.knife_uses, 0);
    super::invariants::check(&world, &res).expect("exact ledger");
}

#[test]
fn ready_output_retries_atomically_and_removed_workshop_loses_inputs_once() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    start_and_finish(&mut world, &mut res, person, &mut job);
    res.processing.pending[0].remaining_ticks = 0;
    for y in 0..6 {
        for x in 0..6 {
            if !super::items::can_hold_items(&res, (x, y)) {
                continue;
            }
            res.colony
                .ground_items
                .insert((x, y), ItemStack::of(ItemSpec::raw(ItemKind::Log, None), 1));
            res.colony.item_ledger.create(ItemKind::Log, 1);
        }
    }
    for _ in 0..2 {
        processing::advance(&mut res);
    }
    assert_eq!(res.processing.pending.len(), 1);
    assert_eq!(res.colony.item_ledger.created_of(recipe.output.0), 0);
    res.colony.ground_items.remove(&(5, 5));
    res.colony.item_ledger.consume(ItemKind::Log, 1);
    processing::advance(&mut res);
    assert!(res.processing.pending.is_empty());
    assert_eq!(
        res.colony.item_ledger.created_of(recipe.output.0),
        u64::from(recipe.output.1)
    );
    super::invariants::check(&world, &res).expect("exact ledger");

    let (mut world, mut res, person, mut job) = scene(recipe);
    start_and_finish(&mut world, &mut res, person, &mut job);
    res.colony.workshops.remove(&1);
    processing::advance(&mut res);
    processing::advance(&mut res);
    assert!(res.processing.pending.is_empty());
    assert_eq!(res.colony.tallies.crafts_lost, 1);
    assert_eq!(res.colony.item_ledger.created_of(recipe.output.0), 0);
    super::invariants::check(&world, &res).expect("exact ledger");
}

#[test]
fn cancelling_active_retting_parks_consumed_inputs_once_and_a_crafter_resumes_them() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    let ticks = craft::start(&mut world, &mut res, person, &mut job, 1, 1).expect("start");
    job.stage = JobStage::Working {
        ticks_left: ticks.saturating_sub(1),
    };
    world.insert_one(person, job).expect("active craft");
    super::cancel::cancel(&mut world, &mut res, person, CancelReason::Interrupted);
    super::cancel::cancel(&mut world, &mut res, person, CancelReason::Interrupted);
    // D-CONTENT1-7: the charge stays in the workshop; nothing is lost or created.
    assert_eq!(res.colony.tallies.crafts_lost, 0);
    assert_eq!(res.processing.wip.len(), 1);
    assert_eq!(
        res.processing.wip[0].ticks_left,
        ticks.saturating_sub(1).max(1)
    );
    assert!(res.processing.pending.is_empty());
    assert_eq!(res.colony.item_ledger.created_of(recipe.output.0), 0);
    let input = recipe.inputs[0];
    let consumed = || u64::from(input.1);
    assert_eq!(res.colony.item_ledger.consumed_of(input.0), consumed());
    super::invariants::check(&world, &res).expect("exact ledger");
    // The shelf is empty, yet the bill is ready: the parked craft resumes without new inputs.
    assert!(craft::next_ready(&world, &res, 1, 1));
    let resumed = craft::start(&mut world, &mut res, person, &mut job, 1, 1).expect("resume");
    assert_eq!(resumed, ticks.saturating_sub(1).max(1));
    assert!(res.processing.wip.is_empty());
    assert_eq!(res.colony.item_ledger.consumed_of(input.0), consumed());
    assert!(craft::finish_craft(&mut world, &mut res, 1, person, &job));
    assert_eq!(res.processing.pending.len(), 1);
    super::invariants::check(&world, &res).expect("exact ledger");
}

#[test]
fn a_parked_craft_whose_bill_is_removed_loses_its_inputs_once() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    let ticks = craft::start(&mut world, &mut res, person, &mut job, 1, 1).expect("start");
    job.stage = JobStage::Working { ticks_left: ticks };
    world.insert_one(person, job).expect("active craft");
    super::cancel::cancel(&mut world, &mut res, person, CancelReason::Needs);
    assert_eq!(res.processing.wip.len(), 1);
    res.colony
        .workshops
        .get_mut(&1)
        .expect("shop")
        .bills
        .clear();
    processing::advance(&mut res);
    processing::advance(&mut res);
    assert!(res.processing.wip.is_empty());
    assert_eq!(res.colony.tallies.crafts_lost, 1);
    assert_eq!(res.colony.item_ledger.created_of(recipe.output.0), 0);
    super::invariants::check(&world, &res).expect("exact ledger");
}

#[test]
fn authored_garment_condition_is_created_once_and_wrap_is_not_first_tunic() {
    let recipe = recipes()
        .iter()
        .find(|recipe| {
            recipe
                .output
                .0
                .definition()
                .apparel
                .as_ref()
                .is_some_and(|apparel| apparel.wear_days == Some(24))
        })
        .expect("wrap recipe");
    let (mut world, mut res, person, mut job) = scene(recipe);
    if let Some(tool) = &recipe.tool {
        res.colony
            .workshops
            .get_mut(&1)
            .expect("shop")
            .shelf
            .push(ItemStack::of(ItemSpec::raw(tool.preferred_item, None), 1));
        res.colony.item_ledger.create(tool.preferred_item, 1);
    }
    start_and_finish(&mut world, &mut res, person, &mut job);
    let output = res
        .colony
        .ground_items
        .values()
        .find(|stack| stack.kind == recipe.output.0)
        .expect("physical wrap");
    assert_eq!(output.wear_remaining_hours, Some(576));
    assert!(!res
        .chronicle
        .entries()
        .iter()
        .any(|entry| entry.kind == sim_core::chronicle::ChronicleKind::FirstTunic));
    super::invariants::check(&world, &res).expect("exact ledger");
}

fn smelt_recipe() -> &'static Recipe {
    recipes()
        .iter()
        .find(|recipe| recipe.identity.id == "smelt_copper")
        .expect("smelt_copper")
}

/// Start a craft for `person` and park it with `left` work ticks (its crafter is called away).
fn park_after_start(
    world: &mut World,
    res: &mut SimResources,
    person: Entity,
    job: &mut Job,
    left: u32,
) {
    craft::start(world, res, person, job, 1, 1).expect("start");
    job.stage = JobStage::Working { ticks_left: left };
    world.insert_one(person, *job).expect("active craft");
    super::cancel::cancel(world, res, person, CancelReason::Interrupted);
    assert_eq!(res.processing.wip.len(), 1);
}

fn last_resumed(res: &SimResources) -> i64 {
    res.chronicle
        .entries()
        .iter()
        .rev()
        .find(|e| e.kind == sim_core::chronicle::ChronicleKind::CraftResumed)
        .expect("CraftResumed entry")
        .value
}

/// D-CONTENT1-10: the crafter resumes their own interrupted work (why-chain: own work + cause).
#[test]
fn the_owner_resumes_their_parked_craft() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    park_after_start(&mut world, &mut res, person, &mut job, 5);
    assert_eq!(
        processing::may_resume(&world, &res, 1, 1, 1),
        Some(processing::Handover::Own)
    );
    assert_eq!(
        craft::start(&mut world, &mut res, person, &mut job, 1, 1),
        Some(5)
    );
    assert_eq!(
        last_resumed(&res),
        processing::Handover::Own as i64 | (CancelReason::Interrupted as i64) << 8
    );
}

/// D-CONTENT1-10: another person takes the parked craft only after its reserve time or once its
/// crafter is gone.
#[test]
fn another_person_takes_over_only_after_the_reserve_or_the_owners_death() {
    let recipe = passive_recipe();
    for owner_dies in [false, true] {
        let (mut world, mut res, person, mut job) = scene(recipe);
        let other = world.spawn((Agent { id: 2 }, Position::new(2, 3)));
        park_after_start(&mut world, &mut res, person, &mut job, 5);
        assert_eq!(
            craft::start(&mut world, &mut res, other, &mut job, 1, 1),
            None
        );
        assert_eq!(res.processing.wip.len(), 1, "still the owner's");
        let expected = if owner_dies {
            world.despawn(person).expect("owner gone");
            processing::Handover::OwnerGone
        } else {
            let hour = res.rules.calendar.ticks_per_day / 24;
            res.current_tick += u64::from(recipe.wip.reserve_hours) * hour - 1;
            assert_eq!(
                craft::start(&mut world, &mut res, other, &mut job, 1, 1),
                None
            );
            res.current_tick += 1;
            processing::Handover::Reserve
        };
        assert!(craft::start(&mut world, &mut res, other, &mut job, 1, 1).is_some());
        assert_eq!(last_resumed(&res) & 0xFF, expected as i64);
        assert!(res.processing.wip.is_empty());
    }
}

/// D-CONTENT1-10: with the knowledge rule on, a person who does not practise the recipe's
/// know-how never starts (or resumes) a flagged craft.
#[test]
fn a_person_without_the_know_how_never_takes_a_flagged_craft() {
    let recipe = smelt_recipe();
    assert!(
        !recipe.wip.fail_permille.is_empty(),
        "flagged in recipes.ron"
    );
    let (mut world, mut res, person, mut job) = scene(recipe);
    res.rules = sim_core::rules::WorldRules::colony(0);
    assert!(res
        .rules
        .colony
        .as_ref()
        .expect("colony")
        .knowledge
        .is_some());
    assert_eq!(
        craft::start(&mut world, &mut res, person, &mut job, 1, 1),
        None
    );
    assert_eq!(res.colony.item_ledger.consumed_of(recipe.inputs[0].0), 0);
}

/// D-CONTENT1-10: failure is a keyed draw (same world, crafter, bill and tick -> same outcome),
/// and a cooled charge costs decay_permille_per_hour of the work per hour parked.
#[test]
fn know_how_failure_and_cooling_are_deterministic() {
    let recipe = smelt_recipe();
    let outcomes = || {
        (0..40u64)
            .map(|tick| {
                let (mut world, mut res, person, mut job) = scene(recipe);
                res.current_tick = tick;
                craft::start(&mut world, &mut res, person, &mut job, 1, 1).expect("start");
                assert!(craft::finish_craft(&mut world, &mut res, 1, person, &job));
                res.colony.item_ledger.created_of(recipe.output.0) > 0
            })
            .collect::<Vec<bool>>()
    };
    let first = outcomes();
    assert_eq!(first, outcomes());
    assert!(first.contains(&true) && first.contains(&false), "{first:?}");
    let (mut world, mut res, person, mut job) = scene(recipe);
    park_after_start(&mut world, &mut res, person, &mut job, 50);
    res.current_tick += 2 * res.rules.calendar.ticks_per_day / 24;
    let extra = recipe.work_ticks * u32::from(recipe.wip.decay_permille_per_hour) * 2 / 1000;
    assert!(extra > 0);
    assert_eq!(
        craft::start(&mut world, &mut res, person, &mut job, 1, 1),
        Some((50 + extra).min(recipe.work_ticks.max(50)))
    );
}

/// D-CONTENT1-10: a failed alloy gives its metal back (remelt); only the fuel is lost.
#[test]
fn a_failed_alloy_returns_its_metal() {
    let recipe = recipes()
        .iter()
        .find(|recipe| recipe.identity.id == "alloy_bronze")
        .expect("alloy_bronze");
    assert!(recipe.wip.fail_returns_inputs);
    let failed = (0..200u64).find_map(|tick| {
        let (mut world, mut res, person, mut job) = scene(recipe);
        res.current_tick = tick;
        craft::start(&mut world, &mut res, person, &mut job, 1, 1).expect("start");
        assert!(craft::finish_craft(&mut world, &mut res, 1, person, &job));
        (res.colony.item_ledger.created_of(recipe.output.0) == 0).then_some(res)
    });
    let res = failed.expect("a novice alloy fails within 200 draws");
    for &(kind, n) in &recipe.inputs {
        let back = res.colony.ground_total(kind);
        if kind.definition().fuel_units.is_some()
            || kind.definition().tags.iter().any(|t| t == "fuel")
        {
            assert_eq!(back, 0, "fuel is spent");
        } else {
            assert_eq!(back, u64::from(n), "metal returned");
        }
    }
}

/// D-CONTENT1-13 option A: the permanent steward veto a player's bill sets lasts only while that
/// Make order runs; finishing it lifts the veto.
#[test]
fn finishing_a_player_make_bill_lifts_its_steward_veto() {
    let recipe = passive_recipe();
    let (mut world, mut res, person, mut job) = scene(recipe);
    res.colony.workshops.get_mut(&1).expect("shop").bills[0].mode = BillMode::Make(1);
    let target = sim_core::colony::steward::Target::Bill(1, recipe.id.code());
    res.steward.vetoes.insert(target.clone(), u64::MAX);
    start_and_finish(&mut world, &mut res, person, &mut job);
    assert!(!res.steward.vetoes.contains_key(&target));
}
