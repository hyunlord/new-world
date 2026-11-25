//! Production bootstrap inputs, derived from registered workshop and recipe requirements.
use crate::runtime::jobs::bills::maintain_count;
use hecs::World;
use sim_core::colony::{steward::Target, ColonySite, Command, ItemKind, MaterialNeeds, RecipeKind};
use sim_engine::SimResources;
use std::collections::BTreeMap;
#[path = "production_profile.rs"]
mod profile;
use profile::{InputProfile, Phase};

/// Quarry only the nearest unmarked nodes needed by planned production.
pub(super) fn inputs(
    world: &World,
    res: &SimResources,
    hearth: (u32, u32),
    recipes: &[(RecipeKind, u16)],
) -> Vec<Command> {
    inputs_with_discovery(world, res, hearth, recipes, BTreeMap::new())
}

/// Food production may request authored discovery materials before a recipe is known; a CONTENT1
/// `Gather` rule passes its need's raw-material floors the same way (quarry and harvest orders).
pub(super) fn inputs_with_discovery(
    world: &World,
    res: &SimResources,
    hearth: (u32, u32),
    recipes: &[(RecipeKind, u16)],
    discovery: BTreeMap<ItemKind, u32>,
) -> Vec<Command> {
    let mut profile = InputProfile::new(res.current_tick, recipes.len(), res.colony.nodes.len());
    let profiling = profile.enabled();
    let Some(colony_rule) = res.rules.colony else {
        return Vec::new();
    };
    let mut need: BTreeMap<ItemKind, u32> = discovery;
    let mut workshops = std::collections::BTreeSet::new();
    profile.phase(Phase::Recipes);
    for &(recipe, target) in recipes {
        let Some(recipe) = recipe.recipe() else {
            continue;
        };
        profile.phase(Phase::Knowledge);
        let known = crate::runtime::knowledge::anyone_practises(
            world,
            sim_core::colony::knowledge::gates().recipe(recipe.id),
        );
        profile.phase(Phase::Recipes);
        if !known {
            continue;
        }
        profile.known();
        let crafts = u32::from(target).div_ceil(u32::from(recipe.output.1).max(1));
        for (kind, count) in recipe.needs() {
            *need.entry(kind).or_default() += u32::from(count).saturating_mul(crafts);
        }
        if workshops.insert(recipe.workshop)
            && !res
                .colony
                .workshops
                .values()
                .any(|s| recipe.supports_workshop(s.kind))
            && !world
                .query::<&ColonySite>()
                .iter()
                .any(|(_, s)| recipe.supports_workshop(s.kind))
        {
            let (_, materials, _) = recipe.workshop.plan(&colony_rule);
            for line in materials.used() {
                *need.entry(line.kind).or_default() += u32::from(line.needed);
            }
        }
    }
    profile.phase(Phase::Materials);
    for (_, materials) in world.query::<&MaterialNeeds>().iter() {
        profile.material_entity();
        for line in materials.used() {
            profile.material_line();
            *need.entry(line.kind).or_default() +=
                u32::from(line.needed.saturating_sub(line.delivered));
        }
    }
    profile.phase(Phase::Other);
    let mut camp_region: Option<Option<u32>> = None;
    let mut camp_reaches = |tile| {
        let region = camp_region.get_or_insert_with(|| {
            if colony_rule.space.is_some() && res.nav.is_built() {
                crate::worldgen::colony::hearth(res)
                    .map(|hearth| res.nav.region_of(hearth))
                    .filter(|&region| region != 0)
            } else {
                None
            }
        });
        region.is_none_or(|region| res.nav.reaches(region, tile))
    };
    // Each node's yield once per call, in node order (the content lookup dominated the per-kind scans).
    let mut yield_of: Vec<(sim_core::colony::NodeKind, ItemKind)> = Vec::new();
    let node_yields: Vec<_> = res
        .colony
        .nodes
        .iter()
        .map(|(tile, node)| {
            let yields = match yield_of.iter().find(|(k, _)| *k == node.kind) {
                Some(&(_, item)) => item,
                None => {
                    let item = node.kind.yields();
                    yield_of.push((node.kind, item));
                    item
                }
            };
            (tile, node, yields)
        })
        .collect();
    let mut commands = Vec::new();
    let mut practice = None;
    for (kind, wanted) in need {
        profile.begin_kind(kind, wanted, &res.nav);
        profile.phase(Phase::Marked);
        let marked: u32 = node_yields
            .iter()
            .filter(|(tile, _, yields)| {
                *yields == kind && res.colony.designations.contains_key(*tile)
            })
            .map(|(_, node, _)| u32::from(node.left))
            .sum();
        profile.phase(Phase::Count);
        // CONTENT1: plants of this yield already marked for harvest count as on their way.
        let plant_marked: u32 = res
            .food
            .plants
            .iter()
            .filter(|(tile, plant)| {
                res.colony.designations.get(*tile) == Some(&sim_core::colony::Designation::Harvest)
                    && plant_yield(plant.species) == Some(kind)
            })
            .map(|(_, plant)| u32::from(plant.units_left))
            .sum();
        let available = maintain_count(world, res, kind);
        let mut deficit = wanted.saturating_sub(
            available
                .saturating_add(marked)
                .saturating_add(plant_marked),
        );
        profile.demand(marked, available, deficit);
        profile.phase(Phase::Filter);
        let mut scanned = 0usize;
        let mut reaches = 0usize;
        let mut eligible = node_yields.iter().filter(|(tile, _, yields)| {
            if profiling {
                scanned += 1;
            }
            *yields == kind
                && !res.colony.designations.contains_key(*tile)
                && !res
                    .steward
                    .vetoed(&Target::Tile(tile.0, tile.1), res.current_tick)
        });
        if deficit == 0 {
            // The old discarded scan could build lazy nav regions on its first eligible node.
            if let Some(&(&tile, _, _)) = eligible.next() {
                if profiling {
                    reaches += 1;
                }
                camp_reaches(tile);
            }
            profile.finish_kind([scanned, reaches, 0, 0], &res.nav);
            continue;
        }
        let mut nodes: Vec<_> = eligible
            .filter(|(tile, _, _)| {
                if profiling {
                    reaches += 1;
                }
                camp_reaches(**tile)
            })
            .map(|&(tile, node, _)| (tile, node))
            .collect();
        let candidates = nodes.len();
        profile.phase(Phase::Sort);
        nodes.sort_by_key(|(tile, _)| {
            (
                tile.0.abs_diff(hearth.0).max(tile.1.abs_diff(hearth.1)),
                tile.1,
                tile.0,
            )
        });
        profile.phase(Phase::Emit);
        let emitted_before = commands.len();
        for (&(x, y), node) in nodes {
            if deficit == 0 {
                break;
            }
            let clay = node.kind == sim_core::colony::NodeKind::ClayBank;
            let designation = if clay {
                sim_core::colony::Designation::ClayPit
            } else {
                sim_core::colony::Designation::Quarry
            };
            if !crate::runtime::knowledge::anyone_practises(
                world,
                sim_core::colony::knowledge::gates().designation(designation),
            ) {
                continue;
            }
            commands.push(if clay {
                Command::DesignateClay {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                }
            } else {
                Command::DesignateQuarry {
                    x0: x,
                    y0: y,
                    x1: x,
                    y1: y,
                }
            });
            deficit = deficit.saturating_sub(u32::from(node.left));
        }
        // CONTENT1: a plant yield (flax stalks, grain, berries) is harvested where it grows, nearest first.
        if deficit > 0 {
            let practice = *practice.get_or_insert_with(|| {
                world
                    .query::<&sim_core::colony::knowledge::Knowledge>()
                    .iter()
                    .fold(
                        sim_core::colony::knowledge::KnowledgeMask::ZERO,
                        |mask, (_, k)| mask | k.practice(),
                    )
            });
            let mut plants: Vec<((u32, u32), u16)> = res
                .food
                .plants
                .iter()
                .filter(|(tile, plant)| {
                    plant.units_left > 0
                        && plant_yield(plant.species) == Some(kind)
                        && plant_known(plant.species, practice)
                        && !res.colony.designations.contains_key(*tile)
                        && !res
                            .steward
                            .vetoed(&Target::Tile(tile.0, tile.1), res.current_tick)
                        && crate::runtime::food::plants::harvestable(res, **tile)
                })
                .map(|(&tile, plant)| (tile, plant.units_left))
                .collect();
            plants.sort_by_key(|&(tile, _)| {
                (
                    tile.0.abs_diff(hearth.0).max(tile.1.abs_diff(hearth.1)),
                    tile.1,
                    tile.0,
                )
            });
            for (tile, units) in plants {
                if deficit == 0 {
                    break;
                }
                if !camp_reaches(tile) {
                    continue;
                }
                commands.push(Command::DesignateHarvest {
                    x0: tile.0,
                    y0: tile.1,
                    x1: tile.0,
                    y1: tile.1,
                });
                deficit = deficit.saturating_sub(u32::from(units));
            }
        }
        profile.finish_kind(
            [
                scanned,
                reaches,
                candidates,
                commands.len() - emitted_before,
            ],
            &res.nav,
        );
    }
    commands
}

/// The item a plant species yields (CONTENT1 plant inputs).
fn plant_yield(species: sim_core::colony::content::PlantKind) -> Option<ItemKind> {
    sim_core::colony::content::installed_or_bundled()
        .plant(species)
        .map(|def| def.yield_item)
}

/// Whether someone practises the harvest knowledge of a plant species (none needed: true).
fn plant_known(
    species: sim_core::colony::content::PlantKind,
    practice: sim_core::colony::knowledge::KnowledgeMask,
) -> bool {
    sim_core::colony::content::installed_or_bundled()
        .plant(species)
        .and_then(|def| def.knowledge)
        .is_none_or(|id| practice & sim_core::colony::knowledge::bit(id) != 0)
}

/// Old OFF sessions retain player ownership in the ordinary command log.
pub(super) fn player_edited_bill(res: &SimResources, workshop: u32, bill: u32) -> bool {
    res.colony.command_log.iter().any(|record| {
        record.result.accepted
            && match record.command {
                Command::SetBillMode {
                    workshop: w,
                    bill: b,
                    ..
                }
                | Command::SetBillSuspended {
                    workshop: w,
                    bill: b,
                    ..
                }
                | Command::MoveBill {
                    workshop: w,
                    bill: b,
                    ..
                } => w == workshop && b == bill,
                _ => false,
            }
    })
}

/// Restore one adjacent authored preference without replacing bills or interrupting work.
pub(super) fn preferred_bill_move(
    world: &World,
    res: &SimResources,
    recipes: &[RecipeKind],
) -> Option<Command> {
    use sim_core::colony::{Job, JobKind};
    for (&workshop, shop) in &res.colony.workshops {
        for pair in shop.bills.windows(2) {
            let (earlier, later) = (&pair[0], &pair[1]);
            let Some(earlier_rank) = recipes.iter().position(|recipe| *recipe == earlier.recipe)
            else {
                continue;
            };
            let Some(later_rank) = recipes.iter().position(|recipe| *recipe == later.recipe) else {
                continue;
            };
            if later_rank >= earlier_rank {
                continue;
            }
            let owner = |bill: &sim_core::colony::Bill| {
                if bill.suspended
                    || player_edited_bill(res, workshop, bill.id)
                    || res.steward.vetoed(
                        &Target::Bill(workshop, bill.recipe.code()),
                        res.current_tick,
                    ) || res.colony.command_log.iter().any(|record| {
                    record.result.accepted
                        && matches!(record.command, Command::AddBill { workshop: id, recipe, .. }
                                if id == workshop && recipe == bill.recipe)
                }) {
                    return None;
                }
                res.steward.owned.iter().find_map(|order| {
                    matches!(order.command, Command::AddBill { workshop: id, recipe, .. }
                        if id == workshop && recipe == bill.recipe)
                    .then_some(order.rule)
                })
            };
            let Some(source) = owner(earlier) else {
                continue;
            };
            if owner(later) != Some(source) {
                continue;
            }
            let busy = world.query::<&Job>().iter().any(|(_, job)| match job.kind {
                JobKind::Supply { workshop: id, .. } => id == workshop,
                JobKind::Craft {
                    workshop: id, bill, ..
                } => id == workshop && (bill == earlier.id || bill == later.id),
                _ => false,
            }) || res.food.pending_drying.iter().any(|batch| {
                batch.workshop == workshop && (batch.bill == earlier.id || batch.bill == later.id)
            });
            if !busy {
                return Some(Command::MoveBill {
                    workshop,
                    bill: later.id,
                    up: true,
                });
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "production_optimization_tests.rs"]
mod optimization_tests;

/// C2-b: colonists (not children) holding a chopping tool whose item carries `tag`.
pub(super) fn tool_holders(world: &hecs::World, tag: &str) -> u32 {
    world
        .query::<&sim_core::colony::Tool>()
        .without::<&sim_core::components::Child>()
        .iter()
        .filter(|(_, tool)| {
            let def = tool.item.kind.definition();
            def.chop.is_some() && def.tags.iter().any(|t| t == tag)
        })
        .fold(0u32, |n, _| n.saturating_add(1))
}

/// Whether someone practises both the recipe's workshop and recipe knowledge gates.
pub(super) fn recipe_practised(world: &hecs::World, recipe: sim_core::colony::RecipeKind) -> bool {
    let gates = sim_core::colony::knowledge::gates();
    recipe.recipe().is_some_and(|def| {
        crate::runtime::knowledge::anyone_practises(world, gates.build(def.workshop))
            && crate::runtime::knowledge::anyone_practises(world, gates.recipe(recipe))
    })
}

/// CONTENT1 (D-CONTENT1-13 §2): suspend the steward's own bills of `recipes` while the village
/// practises `alloy` and holds any of `while_stocked`; resume them (unless the player suspended
/// them) once it does not. Pure planning.
pub(super) fn hold_for_alloy(
    world: &World,
    res: &SimResources,
    alloy: sim_core::colony::RecipeKind,
    recipes: &[sim_core::colony::RecipeKind],
    while_stocked: &[ItemKind],
) -> Vec<Command> {
    let knows = crate::runtime::knowledge::rule(res).is_none()
        || crate::runtime::knowledge::anyone_practises(
            world,
            sim_core::colony::knowledge::gates().recipe(alloy),
        );
    let on_hand = while_stocked.iter().any(|&kind| {
        crate::runtime::jobs::bills::stockpiled(res, kind) > 0
            || res
                .colony
                .workshops
                .values()
                .any(|shop| shop.shelved(kind) > 0)
    });
    let hold = knows && on_hand;
    let mut out = Vec::new();
    for (&id, shop) in &res.colony.workshops {
        for bill in shop
            .bills
            .iter()
            .filter(|bill| recipes.contains(&bill.recipe))
        {
            let owned = res.steward.owned.iter().any(|owned| {
                matches!(&owned.command, Command::AddBill { workshop, recipe, .. }
                    if *workshop == id && *recipe == bill.recipe)
            });
            if !owned || player_edited_bill(res, id, bill.id) || bill.suspended == hold {
                continue;
            }
            out.push(Command::SetBillSuspended {
                workshop: id,
                bill: bill.id,
                suspended: hold,
            });
        }
    }
    out
}

/// CONTENT1 (D-CONTENT1-13 option A): whether the player's bills for a recipe at `workshop` keep
/// the steward from adding its own. A finished, unedited, unsuspended `Make` bill no longer does
/// (the player's order is done); a bill still working, a `Maintain` bill or one the player edited
/// or suspended still does.
pub(super) fn player_bills_block(
    res: &SimResources,
    workshop: u32,
    bills: &[&sim_core::colony::Bill],
) -> bool {
    bills.iter().any(|bill| {
        bill.remaining() != Some(0) || bill.suspended || player_edited_bill(res, workshop, bill.id)
    })
}

#[cfg(test)]
mod player_bill_tests {
    use sim_core::colony::{Bill, BillMode, RecipeKind};

    fn bill(mode: BillMode, done: u32) -> Bill {
        Bill {
            id: 1,
            recipe: RecipeKind::from_name("burn_charcoal").expect("recipe"),
            mode,
            done,
            suspended: false,
            auto: false,
        }
    }

    #[test]
    fn a_finished_player_make_bill_no_longer_blocks_the_steward() {
        let res = sim_engine::SimResources::new(4, 4, sim_core::MaterialRegistry::new());
        let finished = bill(BillMode::Make(4), 4);
        let active = bill(BillMode::Make(4), 1);
        let kept = bill(BillMode::Maintain(4), 0);
        assert!(!super::player_bills_block(&res, 1, &[&finished]));
        assert!(super::player_bills_block(&res, 1, &[&active]));
        assert!(super::player_bills_block(&res, 1, &[&kept]));
        assert!(super::player_bills_block(&res, 1, &[&finished, &active]));
    }
}

#[cfg(test)]
mod alloy_hold_tests {
    use sim_core::colony::steward::OwnedOrder;
    use sim_core::colony::{
        Bill, BillMode, Command, ItemKind, ItemSpec, ItemStack, RecipeKind, Workshop,
    };

    #[test]
    fn copper_axe_bills_pause_while_tin_is_on_hand_and_resume_after() {
        let world = hecs::World::new();
        let mut res = sim_engine::SimResources::new(4, 4, sim_core::MaterialRegistry::new());
        let axe = RecipeKind::from_name("cast_copper_axe").expect("recipe");
        let alloy = RecipeKind::from_name("alloy_bronze").expect("alloy");
        let tin = ItemKind::from_name("tin_ingot").expect("tin");
        res.colony.workshops.insert(
            1,
            Workshop {
                id: 1,
                kind: axe.recipe().expect("def").workshop,
                top_left: (1, 1),
                size: (1, 1),
                bills: vec![Bill {
                    id: 7,
                    recipe: axe,
                    mode: BillMode::Maintain(1),
                    done: 0,
                    suspended: false,
                    auto: false,
                }],
                shelf: vec![ItemStack::of(ItemSpec::raw(tin, None), 1)],
                active: Some(7),
            },
        );
        res.steward.owned.push(OwnedOrder {
            rule: 13,
            command: Command::AddBill {
                workshop: 1,
                recipe: axe,
                mode: BillMode::Maintain(1),
            },
            targets: Vec::new(),
        });
        let held = super::hold_for_alloy(&world, &res, alloy, &[axe], &[tin]);
        assert_eq!(
            held,
            vec![Command::SetBillSuspended {
                workshop: 1,
                bill: 7,
                suspended: true
            }]
        );
        let shop = res.colony.workshops.get_mut(&1).expect("shop");
        shop.shelf.clear();
        shop.bills[0].suspended = true;
        let resumed = super::hold_for_alloy(&world, &res, alloy, &[axe], &[tin]);
        assert_eq!(
            resumed,
            vec![Command::SetBillSuspended {
                workshop: 1,
                bill: 7,
                suspended: false
            }]
        );
    }
}
