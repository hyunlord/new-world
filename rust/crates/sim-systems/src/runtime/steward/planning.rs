//! Pure integer planners for ordered data rules; all effects are ordinary commands.
use crate::commands::{camp_reaches, check_blueprint};
use crate::runtime::jobs::{bills::maintain_count, hearth::hearth_tiles, items::can_hold_items};
use hecs::World;
use sim_core::colony::{
    knowledge::{self, Knowledge, TechStatus},
    steward::{Action, Rule, Target},
    BillMode, ColonySite, Command,
};
use sim_core::components::{Agent, Child, Life, Position, Temperament};
use sim_engine::SimResources;
use std::{cmp::Reverse, collections::BTreeSet};
#[cfg(test)]
#[path = "house_preparation_tests.rs"]
mod house_preparation_tests;
#[cfg(test)]
#[path = "housing_tests.rs"]
mod housing_tests;
#[path = "template_housing.rs"]
mod template_housing;
#[cfg(test)]
#[path = "template_housing_tests.rs"]
mod template_housing_tests;
#[path = "template_selection.rs"]
mod template_selection;
type Tile = (u32, u32);
fn distance(a: Tile, b: Tile) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}
pub(super) fn reserved_house_tiles(
    world: &World,
    res: &SimResources,
    hearth: Tile,
) -> BTreeSet<Tile> {
    let mut tiles = future_house(world, res, hearth).reserved;
    tiles.extend(template_housing::pending_tiles(res));
    tiles
}

/// Future roof and boundary excluded from fields; workshop reservations remain separate.
pub(super) fn reserved_field_house_tiles(
    world: &World,
    res: &SimResources,
    hearth: Tile,
) -> BTreeSet<Tile> {
    let mut tiles = future_house(world, res, hearth).covered;
    tiles.extend(template_housing::pending_tiles(res));
    tiles
}

fn future_house(world: &World, res: &SimResources, hearth: Tile) -> HousePlan {
    sim_core::colony::steward::rules()
        .ok()
        .and_then(|data| {
            data.rules.iter().find(|rule| {
                matches!(rule.action, Action::House { .. }) && res.steward.scope.permits(rule.scope)
            })
        })
        .map(|rule| house(world, res, hearth, &rule.action, true))
        .unwrap_or_default()
}

fn interior_tiles(res: &SimResources) -> Vec<Tile> {
    (1..res.tile_grid.height.saturating_sub(1))
        .flat_map(|y| (1..res.tile_grid.width.saturating_sub(1)).map(move |x| (x, y)))
        .collect()
}
fn candidates(res: &SimResources, hearth: Tile) -> Vec<Tile> {
    let mut tiles = interior_tiles(res);
    tiles.sort_by_key(|&(x, y)| (distance((x, y), hearth), y, x));
    tiles
}

fn bills_locations(
    res: &SimResources,
    hearth: Tile,
    footprint_size: Option<Tile>,
    locations: Vec<Tile>,
) -> impl Iterator<Item = Tile> {
    let mut locations = locations.into_iter();
    let mut ranked = footprint_size.map(|size| {
        let decorated: Vec<_> = locations
            .by_ref()
            .map(|(x, y)| {
                let key = {
                    let work = sim_core::colony::workshop::work_tile_of((x, y), size);
                    let work_distance = distance(work, hearth);
                    let usable = res.colony.zone_of_tile.contains_key(&work)
                        || work_distance <= crate::runtime::jobs::hearth::HEARTH_PILE_REACH;
                    (
                        !usable,
                        !crate::runtime::rooms::roofed(res, work),
                        work_distance,
                        distance((x, y), hearth),
                        y,
                        x,
                    )
                };
                Reverse(key)
            })
            .collect();
        std::collections::BinaryHeap::from(decorated)
    });
    std::iter::from_fn(move || match ranked.as_mut() {
        Some(heap) => heap.pop().map(|Reverse((_, _, _, _, y, x))| (x, y)),
        None => locations.next(),
    })
}

fn permitted(res: &SimResources, tile: Tile) -> bool {
    !res.steward
        .vetoed(&Target::Tile(tile.0, tile.1), res.current_tick)
        && camp_reaches(res, tile)
}
fn wood_supply(
    world: &World,
    res: &SimResources,
    items: &[sim_core::colony::ItemKind],
    capped: bool,
) -> (u32, u32) {
    let have: u32 = items
        .iter()
        .filter(|kind| !capped || kind.definition().fuel_units.is_none())
        .map(|&k| {
            let counted = maintain_count(world, res, k);
            if !capped || k.definition().food.is_some() {
                return counted;
            }
            // Nonfood Maintain counts only Haul carriers and no shelves. Wood
            // admission must retain those inputs while delivery/supply owns them.
            let carried: u32 = world
                .query::<(&sim_core::colony::Carry, Option<&sim_core::colony::Job>)>()
                .iter()
                .filter(|(_, (carry, job))| {
                    carry.kind == k
                        && !job.is_some_and(|job| {
                            matches!(job.kind, sim_core::colony::JobKind::Haul { .. })
                        })
                })
                .map(|(_, (carry, _))| u32::from(carry.count))
                .sum();
            let stored: u32 = res
                .colony
                .workshops
                .values()
                .flat_map(|shop| shop.shelf.iter())
                .chain(res.food.pots.values().flat_map(|pot| pot.contents.iter()))
                .filter(|stack| stack.kind == k)
                .map(|stack| u32::from(stack.count))
                .sum();
            counted.saturating_add(carried).saturating_add(stored)
        })
        .sum::<u32>()
        .saturating_add(if !capped {
            crate::runtime::jobs::hearth::settlement_wood(res)
        } else {
            0
        });
    let marked: u32 = res
        .colony
        .trees
        .iter()
        .filter(|(t, _)| res.colony.designations.contains_key(t))
        .map(|(_, t)| u32::from(t.logs))
        .sum();
    (have, marked)
}

fn building_log_need(world: &World, items: &[sim_core::colony::ItemKind]) -> u32 {
    world
        .query::<&sim_core::colony::MaterialNeeds>()
        .iter()
        .map(|(_, n)| {
            n.used()
                .filter(|l| items.contains(&l.kind))
                .map(|l| u32::from(l.needed.saturating_sub(l.delivered)))
                .sum::<u32>()
        })
        .sum()
}

/// Evaluate one rule without mutating simulation state.
pub fn plan(world: &World, res: &SimResources, rule: &Rule) -> Vec<Command> {
    if !super::chieftain::permits_rule(res, rule) {
        return Vec::new();
    }
    plan_unfiltered(world, res, rule)
        .into_iter()
        .filter(|command| super::chieftain::permits_command(res, command))
        .collect()
}

fn plan_unfiltered(world: &World, res: &SimResources, rule: &Rule) -> Vec<Command> {
    let Some(hearth) = hearth_tiles(res).first().copied() else {
        return Vec::new();
    };
    // CONTENT1: a need-keyed rule acts only while its need is perceived.
    if rule.condition == sim_core::colony::steward::Condition::Cold
        && world
            .query::<&sim_core::components::Cold>()
            .iter()
            .next()
            .is_none()
    {
        return Vec::new();
    }
    if rule.condition == sim_core::colony::steward::Condition::WinterComing
        && !super::food::winter_near(res)
    {
        return Vec::new();
    }
    if let sim_core::colony::steward::Condition::EraReached(order) = rule.condition {
        if res.colony.tech.current_era.0 < order {
            return Vec::new();
        }
    }
    let adults = world.query::<&Agent>().without::<&Child>().iter().count() as u32;
    match &rule.action {
        Action::FoodPlan(policy) => super::food::plan(world, res, policy),
        Action::Livestock => super::livestock::plan(world, res),
        Action::Migrants {
            food_days,
            daily_milli,
            gather_days,
            labour_seasons,
        } => super::visitors::migrants(
            world,
            res,
            *food_days,
            *daily_milli,
            *gather_days,
            labour_seasons,
        ),
        Action::Barter(barter) => super::visitors::barter(world, res, barter),
        Action::HoldForAlloy {
            alloy,
            recipes,
            while_stocked,
        } => super::production::hold_for_alloy(world, res, *alloy, recipes, while_stocked),
        Action::Gather { items } => super::production::inputs_with_discovery(
            world,
            res,
            hearth,
            &[],
            items.iter().copied().collect(),
        ),
        Action::Defence { .. } => Vec::new(),
        Action::Stockpile {
            base_cells,
            divisor,
        } => {
            if !res.colony.zones.is_empty() {
                return Vec::new();
            }
            let area = base_cells.saturating_add(adults / divisor);
            let mut side = 1u32;
            while side.saturating_mul(side) < area {
                side += 1;
            }
            let locations = candidates(res, hearth);
            for side in super::zone_growth::stockpile_sides(res, side).rev() {
                for &(x, y) in &locations {
                    if x.saturating_add(side) >= res.tile_grid.width
                        || y.saturating_add(side) >= res.tile_grid.height
                    {
                        continue;
                    }
                    if !super::zone_growth::allows_stockpile(res, (x, y), (side, side)) {
                        continue;
                    }
                    if (y..y + side).all(|yy| {
                        (x..x + side).all(|xx| {
                            can_hold_items(res, (xx, yy))
                                && !res.colony.zone_of_tile.contains_key(&(xx, yy))
                                && permitted(res, (xx, yy))
                        })
                    }) {
                        return vec![Command::AddStockpile {
                            x0: x,
                            y0: y,
                            x1: x + side - 1,
                            y1: y + side - 1,
                        }];
                    }
                }
            }
            super::zone_growth::prepare_stockpile_zone(world, res)
        }
        Action::Wood {
            items,
            days,
            camp_radius,
            batch,
            cap_log_margin,
        } => {
            let (have, marked) = wood_supply(world, res, items, cap_log_margin.is_some());
            let building_need = building_log_need(world, items);
            // LOOP-CAL-9: when a log cap is set, the target is the larger
            // of the existing building need and the pending shelter estimate
            // (the house the steward is about to place but hasn't yet), plus
            // the margin.  The 12 × daily_fuel floor is removed — firewood
            // is capped separately (winter_need × 1.25).  The pending shelter
            // estimate funds the first house at tick 0, before its blueprints
            // exist, preventing the 304-log over-production while still
            // designating enough trees for the house.
            let target = if let Some(margin) = cap_log_margin {
                let pending = pending_shelter_logs(world, res, items);
                building_need
                    .max(pending)
                    .saturating_add(*margin)
                    .saturating_add(fuel_input_need(world, res, items))
            } else {
                days.saturating_mul(daily_fuel(res))
                    .saturating_add(building_need)
            };
            let mut need = target.saturating_sub(have.saturating_add(marked));
            if need == 0 {
                return Vec::new();
            }
            let mut trees: Vec<_> = res
                .colony
                .trees
                .iter()
                .filter(|(t, _)| {
                    distance(**t, hearth) > *camp_radius
                        && !res.colony.designations.contains_key(t)
                        && permitted(res, **t)
                })
                .collect();
            trees.sort_by_key(|(t, _)| (distance(**t, hearth), t.1, t.0));
            let mut tiles = Vec::new();
            for (&tile, tree) in trees.into_iter().take(*batch as usize) {
                if need == 0 {
                    break;
                }
                tiles.push(tile);
                need = need.saturating_sub(u32::from(tree.logs));
            }
            if tiles.is_empty() {
                Vec::new()
            } else {
                vec![Command::DesignateChopTiles { tiles }]
            }
        }
        action @ Action::House { .. } => {
            // Optional call-local telemetry (WORLDSIM_MUX2_PROFILE=1); never read by decisions.
            let profile = std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1");
            let t0 = std::time::Instant::now();
            let completion = super::completion::plan(res, rule);
            let completion_ns = t0.elapsed().as_nanos();
            if let Some(command) = completion {
                return vec![command];
            }
            let t1 = std::time::Instant::now();
            let report = |what: &str, ns: u128| {
                if profile {
                    eprintln!(
                        "MUX2_STEWARD_HOUSE_RULE {{\"tick\":{},\"rule\":{},\"completion_ns\":{},\"{}_ns\":{}}}",
                        res.current_tick, rule.id, completion_ns, what, ns
                    );
                }
            };
            if matches!(
                action,
                Action::House {
                    completion_role: Some(sim_core::rooms::RoomRole::Bedroom),
                    ..
                }
            ) {
                let upgrade = crate::runtime::house_growth::upgrade_candidate(world, res);
                report("upgrade", t1.elapsed().as_nanos());
                if let Some(site) = upgrade {
                    return vec![Command::UpgradeBuilding { site }];
                }
            }
            let t2 = std::time::Instant::now();
            let commands = house(world, res, hearth, action, false).commands;
            report("house", t2.elapsed().as_nanos());
            commands
        }
        Action::Bills {
            recipes, stocked, ..
        } => {
            if stocked
                .iter()
                .any(|&kind| crate::runtime::jobs::bills::stockpiled(res, kind) == 0)
            {
                return Vec::new();
            }
            // FRAME1 F5: an era rule asks for its stations, not stock: products already on hand
            // (pots, meat) must not zero the target and skip the missing-workshop placement (p55: 1/8 seeds).
            let wanted = if matches!(
                rule.condition,
                sim_core::colony::steward::Condition::EraReached(_)
            ) {
                recipes.clone()
            } else {
                wanted_bills(world, res, &rule.action)
            };
            let mut profile = BillsProfile::new(res.current_tick);
            let mut reserved_house = None;
            profile.phase(1);
            let mut out = super::production::inputs(world, res, hearth, &wanted);
            profile.phase(0);
            let mut pending = BTreeSet::new();
            // FRAME1 F5: an era rule builds the era's own station: only that exact station counts (p58: a drying
            // rack or hearth "supports" smoking/firing, so no new building appeared). Its knowledge comes from the
            // era's `reveals` (eras.ron), so the ordinary practise gates still apply.
            let era_rule = matches!(
                rule.condition,
                sim_core::colony::steward::Condition::EraReached(_)
            );
            for (recipe, target) in wanted {
                let Some(def) = recipe.recipe() else {
                    continue;
                };
                let fits = |kind| {
                    if era_rule {
                        kind == def.workshop
                    } else {
                        def.supports_workshop(kind)
                    }
                };
                if !crate::runtime::knowledge::anyone_practises(
                    world,
                    knowledge::gates().build(def.workshop),
                ) || !crate::runtime::knowledge::anyone_practises(
                    world,
                    knowledge::gates().recipe(recipe),
                ) {
                    continue;
                }
                if let Some((&id, shop)) = res.colony.workshops.iter().find(|(_, s)| fits(s.kind)) {
                    // FRAME1 F5: a station entry (target 1) of an era rule only builds the station; a standing
                    // Maintain(1) bill there competed for inputs (c3_chain_iron: forge_nails ate the wrought iron
                    // meant for iron axes). Stock entries (mud brick, dressed stone) keep their bills.
                    if era_rule && target <= 1 {
                        continue;
                    }
                    if res
                        .steward
                        .vetoed(&Target::Bill(id, recipe.code()), res.current_tick)
                    {
                        continue;
                    }
                    let same: Vec<&sim_core::colony::Bill> = shop
                        .bills
                        .iter()
                        .filter(|bill| bill.recipe == recipe)
                        .collect();
                    let owned = res.steward.owned.iter().any(|owned| {
                        matches!(&owned.command, Command::AddBill { workshop, recipe: kind, .. }
                            if *workshop == id && *kind == recipe)
                    });
                    // The steward's own bill is the last one it added for this recipe here.
                    let own = if owned {
                        same.last().copied()
                    } else {
                        same.iter().find(|bill| bill.auto).copied()
                    };
                    if own.is_none() && super::production::player_bills_block(res, id, &same) {
                        continue;
                    }
                    if let Some(bill) = own {
                        if bill.suspended || super::production::player_edited_bill(res, id, bill.id)
                        {
                            continue;
                        }
                        let mode = BillMode::Maintain(target);
                        if bill.mode != mode {
                            out.push(Command::SetBillMode {
                                workshop: id,
                                bill: bill.id,
                                mode,
                            });
                        }
                        continue;
                    }
                    if target == 0 {
                        continue;
                    }
                    out.push(Command::AddBill {
                        workshop: id,
                        recipe,
                        mode: BillMode::Maintain(target),
                    });
                } else if target > 0
                    && !world
                        .query::<&ColonySite>()
                        .iter()
                        .any(|(_, s)| fits(s.kind))
                    && pending.insert(def.workshop)
                {
                    profile.attempt();
                    profile.phase(2);
                    let reserved_house = reserved_house
                        .get_or_insert_with(|| reserved_house_tiles(world, res, hearth));
                    profile.phase(3);
                    let footprint_size = res.rules.colony.map(|rule| def.workshop.plan(&rule).0);
                    let locations = if footprint_size.is_some() {
                        interior_tiles(res)
                    } else {
                        candidates(res, hearth)
                    };
                    profile.candidates(locations.len());
                    profile.phase(4);
                    let mut locations = bills_locations(res, hearth, footprint_size, locations);
                    profile.phase(5);
                    let location = locations.find(|&t| {
                        profile.visit();
                        let avoids_house = footprint_size.is_some_and(|size| {
                            !reserved_house
                                .contains(&sim_core::colony::workshop::work_tile_of(t, size))
                                && (t.1..t.1 + size.1).all(|y| {
                                    (t.0..t.0 + size.0).all(|x| !reserved_house.contains(&(x, y)))
                                })
                        });
                        let avoids_fields = footprint_size.is_some_and(|size| {
                            !crate::runtime::cultivation::occupies(
                                res,
                                sim_core::colony::workshop::work_tile_of(t, size),
                            ) && (t.1..t.1 + size.1).all(|y| {
                                (t.0..t.0 + size.0)
                                    .all(|x| !crate::runtime::cultivation::occupies(res, (x, y)))
                            })
                        });
                        // D-CONTENT1-7: a water process (retting) needs its pit at water.
                        let watered = def.process.as_ref().is_none_or(|process| {
                            crate::runtime::jobs::processing::wet_for(res, t, process)
                        });
                        avoids_house
                            && avoids_fields
                            && watered
                            && footprint_size.is_some_and(|size| {
                                super::zone_growth::allows(
                                    res,
                                    sim_core::colony::zones::ZoneUse::Workshop,
                                    t,
                                    size,
                                )
                            })
                            && permitted(res, t)
                            && {
                                profile.check();
                                check_blueprint(res, def.workshop, t.0, t.1).is_ok()
                            }
                    });
                    profile.phase(0);
                    if let Some((x, y)) = location {
                        // One missing workshop per interval avoids overlapping speculative footprints.
                        out.push(Command::PlaceBlueprint {
                            kind: def.workshop,
                            x,
                            y,
                        });
                        break;
                    }
                }
            }
            let preference: Vec<_> = recipes.iter().map(|(recipe, _)| *recipe).collect();
            if let Some(command) = super::production::preferred_bill_move(world, res, &preference) {
                out.push(command);
            }
            out
        }
        Action::Hunt {
            item: _,
            animal,
            knowledge,
            days,
            radius,
        } => {
            let Some(policy) = sim_core::colony::steward::rules().ok().and_then(|data| {
                data.rules.iter().find_map(|rule| match &rule.action {
                    Action::FoodPlan(policy) => Some(policy),
                    _ => None,
                })
            }) else {
                return Vec::new();
            };
            let food = super::food::summary(world, res, policy);
            if food.usable_units.saturating_mul(1000)
                >= food.daily_milli.saturating_mul(u64::from(*days))
            {
                return Vec::new();
            }
            let Some(node) = knowledge::id(knowledge) else {
                return Vec::new();
            };
            if !crate::runtime::knowledge::anyone_practises(
                world,
                sim_core::colony::knowledge::bit(node),
            ) {
                return Vec::new();
            }
            let zone_around = |t: (u32, u32)| {
                (
                    t.0.saturating_sub(*radius),
                    t.1.saturating_sub(*radius),
                    t.0.saturating_add(*radius).min(res.tile_grid.width - 1),
                    t.1.saturating_add(*radius).min(res.tile_grid.height - 1),
                )
            };
            // SIMFIX1 (F12): a deer that strayed from its home is unhuntable while its home zone exists;
            // proposing that zone again is always rejected (873 re-issues in SIMAUDIT1), so skip it.
            let Some(target) = res
                .colony
                .wildlife
                .animals
                .values()
                .filter(|a| a.kind == *animal && a.hp > 0 && !res.colony.wildlife.huntable(a))
                .map(|a| a.home.unwrap_or(a.pos))
                .filter(|&t| permitted(res, t))
                .filter(|&t| !res.colony.wildlife.zones.contains(&zone_around(t)))
                .min_by_key(|&t| (distance(t, hearth), t.1, t.0))
            else {
                return Vec::new();
            };
            let (x0, y0, x1, y1) = zone_around(target);
            vec![Command::AddHuntZone { x0, y0, x1, y1 }]
        }
        Action::Teach => teach(world, res),
    }
}
#[derive(Default)]
struct HousePlan {
    commands: Vec<Command>,
    reserved: BTreeSet<Tile>,
    covered: BTreeSet<Tile>,
}
fn house_capacity(
    res: &SimResources,
    bed: sim_core::colony::BlueprintKind,
    store: bool,
) -> (Vec<usize>, Vec<usize>) {
    let stride = res.tile_grid.width as usize + 1;
    let size = stride * (res.tile_grid.height as usize + 1);
    let mut capacity = vec![0usize; size];
    let mut stock_capacity = vec![0usize; size];
    let floor = bed.definition().completion == sim_core::colony::content::CompletionCategory::Floor;
    const BLOCKED: u8 = 1;
    const STOCKED: u8 = 2;
    const VETOED: u8 = 4;
    let mut flags = vec![0u8; res.tile_grid.len()];
    // With no people, cleared trees, and can_hold_items below, these are exactly
    // the remaining placement-preview blockers. Only Work reservations block.
    for tile in res
        .colony
        .nodes
        .keys()
        .copied()
        .chain(res.colony.workshops.values().map(|shop| shop.work_tile()))
        .chain(res.colony.site_work_tiles.values().copied())
        .chain(res.colony.reservations.keys().filter_map(|key| match key {
            sim_core::colony::ReserveKey::Work(tile) => Some(*tile),
            _ => None,
        }))
        .chain(res.colony.beds.keys().copied().filter(|_| !floor))
        .chain(res.building_kinds.keys().copied())
        .chain(res.colony.occupied.keys().copied())
    {
        if tile.0 < res.tile_grid.width && tile.1 < res.tile_grid.height {
            flags[res.tile_grid.idx(tile.0, tile.1)] |= BLOCKED;
        }
    }
    for &(x, y) in res.colony.zone_of_tile.keys() {
        if x < res.tile_grid.width && y < res.tile_grid.height {
            flags[res.tile_grid.idx(x, y)] |= STOCKED;
        }
    }
    for (target, &until) in &res.steward.vetoes {
        if let Target::Tile(x, y) = *target {
            if res.current_tick < until && x < res.tile_grid.width && y < res.tile_grid.height {
                flags[res.tile_grid.idx(x, y)] |= VETOED;
            }
        }
    }
    // Exactly camp_reaches' invariant gate; use the building hearth, not the settlement anchor.
    let camp_region = if res.rules.colony.and_then(|r| r.space).is_some() && res.nav.is_built() {
        crate::worldgen::colony::hearth(res)
            .map(|hearth| res.nav.region_of(hearth))
            .filter(|&region| region != 0)
    } else {
        None
    };
    // D-SIMFIX1-24: whole-map masks (one look at the nav regions and the path stages), not a
    // reachability query and a cost lookup per tile; the same predicates as before.
    let grid = &res.tile_grid;
    let camp_reach = camp_region.map(|region| res.nav.reach_mask(region, grid.width, grid.height));
    let passable = crate::runtime::nav::passable_mask(res);
    for yy in 0..grid.height {
        let mut row = 0usize;
        let mut stock_row = 0usize;
        for xx in 0..grid.width {
            let i = yy as usize * grid.width as usize + xx as usize;
            let tile_flags = flags[i];
            stock_row += usize::from(tile_flags & STOCKED != 0);
            // = unoccupied_tile_can_hold_items.
            let holds = !matches!(
                grid.terrain_type[i],
                sim_core::TerrainType::River | sim_core::TerrainType::Mountain
            ) && (res.rules.colony.is_none()
                || (passable[i] && grid.wall_material[i].is_none()));
            row += usize::from(
                (tile_flags & if store { !STOCKED } else { u8::MAX }) == 0
                    && (!floor || grid.floor_material[i].is_none())
                    && holds
                    && camp_reach.as_ref().is_none_or(|mask| mask[i]),
            );
            let i = (yy as usize + 1) * stride + xx as usize + 1;
            capacity[i] = capacity[i - stride] + row;
            stock_capacity[i] = stock_capacity[i - stride] + stock_row;
        }
    }
    (capacity, stock_capacity)
}

fn rectangle_count(
    prefix: &[usize],
    stride: usize,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> usize {
    let left = x as usize + 1;
    let top = y as usize + 1;
    let right = left + width as usize;
    let bottom = top + height as usize;
    prefix[bottom * stride + right] + prefix[top * stride + left]
        - prefix[top * stride + right]
        - prefix[bottom * stride + left]
}

fn house_origins<'a>(
    res: &'a SimResources,
    width: u32,
    local: &'a BTreeSet<(u32, u32, u32)>,
) -> impl Iterator<Item = ((u32, u32, u32), bool)> + 'a {
    let mut global = (1..res.tile_grid.width.saturating_sub(1))
        .flat_map(move |x| (1..res.tile_grid.height.saturating_sub(1)).map(move |y| (x, y, width)))
        .peekable();
    let mut local = local.iter().copied().peekable();
    std::iter::from_fn(move || match (global.peek(), local.peek()) {
        (Some(a), Some(b)) => match a.cmp(b) {
            std::cmp::Ordering::Less => global.next().map(|origin| (origin, false)),
            std::cmp::Ordering::Greater => local.next().map(|origin| (origin, true)),
            std::cmp::Ordering::Equal => {
                local.next();
                global.next().map(|origin| (origin, true))
            }
        },
        (Some(_), None) => global.next().map(|origin| (origin, false)),
        (None, Some(_)) => local.next().map(|origin| (origin, true)),
        (None, None) => None,
    })
}

type HouseRank = (Reverse<usize>, bool, u32, u32, u32, u32, u32);
fn house_rank(
    stock_capacity: &[usize],
    stride: usize,
    hearth: Tile,
    location: (u32, u32, u32, u32),
) -> HouseRank {
    let (x, y, width, height) = location;
    (
        Reverse(rectangle_count(stock_capacity, stride, x, y, width, height)),
        !(hearth.0 > x && hearth.0 <= x + width && hearth.1 > y && hearth.1 <= y + height),
        width * height,
        distance((x + width / 2, y + height / 2), hearth),
        y,
        x,
        width,
    )
}

fn house_locations(
    locations: Vec<(u32, u32, u32, u32)>,
    stock_capacity: &[usize],
    stride: usize,
    hearth: Tile,
) -> impl Iterator<Item = (u32, u32, u32, u32)> {
    let decorated: Vec<_> = locations
        .into_iter()
        .enumerate()
        .map(|(ordinal, location)| {
            Reverse((
                house_rank(stock_capacity, stride, hearth, location),
                ordinal,
                location,
            ))
        })
        .collect();
    let mut ranked = std::collections::BinaryHeap::from(decorated);
    std::iter::from_fn(move || ranked.pop().map(|Reverse((_, _, location))| location))
}

// A candidate can close a second room outside its rectangle by joining existing walls.
// Start at the few protected outdoor fields, not every map tile; an open/oversize
// component stops at the map edge or max + 1 discovered cells, as it cannot be a room.
fn roofs_outdoor_fields(
    res: &SimResources,
    boundary: &BTreeSet<Tile>,
    fields: &[Tile],
    max: u32,
) -> bool {
    let grid = &res.tile_grid;
    fields.iter().copied().any(|start| {
        if boundary.contains(&start) || crate::runtime::rooms::bounds(res, start) {
            return false;
        }
        let mut seen = BTreeSet::from([start]);
        let mut queue = std::collections::VecDeque::from([start]);
        let mut touches_new_wall = false;
        while let Some((x, y)) = queue.pop_front() {
            if x == 0 || y == 0 || x + 1 == grid.width || y + 1 == grid.height {
                return false;
            }
            for tile in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if boundary.contains(&tile) {
                    touches_new_wall = true;
                } else if !crate::runtime::rooms::bounds(res, tile) && seen.insert(tile) {
                    if seen.len() > max as usize {
                        return false;
                    }
                    queue.push_back(tile);
                }
            }
        }
        // Protect even sub-minimum pockets: partial construction can first close
        // a larger roofed region before the final dividing wall is completed.
        // A new wall supplies the built criterion; no door or dug soil is needed.
        touches_new_wall
    })
}

fn house(
    world: &World,
    res: &SimResources,
    hearth: Tile,
    action: &Action,
    reserve_only: bool,
) -> HousePlan {
    let Action::House {
        completion_role, ..
    } = *action
    else {
        return HousePlan::default();
    };
    if completion_role == Some(sim_core::rooms::RoomRole::Storehouse) {
        return house_geometry(world, res, hearth, action, reserve_only, None, false);
    }
    if template_housing::pending(res) {
        return HousePlan::default();
    }
    let catalog = sim_core::colony::content::installed_or_bundled();
    // Optional call-local telemetry (WORLDSIM_MUX2_PROFILE=1); never read by decisions.
    let profile = std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1");
    let t0 = std::time::Instant::now();
    let ranked = template_selection::ranked(world, res, catalog);
    let ranked_ns = t0.elapsed().as_nanos();
    let mut steps: Vec<String> = Vec::new();
    // Try every legal envelope for a tier before falling back to the next tier.
    // FRAME1 F1: if nothing fits under the wood cap while people lack a home, retry letting tree clearing pass the cap
    // (else growth stalls once only wooded sites remain); a tree-free site still wins on the first pass.
    let overflow_pass = !reserve_only && template_housing::unhoused(world, res) > 0;
    for (template, overflow) in ranked
        .iter()
        .map(|t| (*t, false))
        .chain(ranked.iter().map(|t| (*t, true)).filter(|_| overflow_pass))
    {
        let t = std::time::Instant::now();
        let ring = template_housing::ring_action(template, action);
        let kind = if ring.is_some() { "ring" } else { "anchor" };
        let plan = if let Some(action) = ring {
            house_geometry(
                world,
                res,
                hearth,
                &action,
                reserve_only,
                Some(template),
                overflow,
            )
        } else {
            template_housing::anchor_house(world, res, hearth, template, reserve_only, overflow)
        };
        if profile {
            steps.push(format!("[\"{}\",{}]", kind, t.elapsed().as_nanos()));
        }
        if !plan.reserved.is_empty() {
            if profile {
                eprintln!("MUX2_HOUSE_TEMPLATES {{\"tick\":{},\"reserve_only\":{},\"ranked_ns\":{},\"steps\":[{}]}}", res.current_tick, reserve_only, ranked_ns, steps.join(","));
            }
            return plan;
        }
    }
    if profile {
        eprintln!("MUX2_HOUSE_TEMPLATES {{\"tick\":{},\"reserve_only\":{},\"ranked_ns\":{},\"steps\":[{}]}}", res.current_tick, reserve_only, ranked_ns, steps.join(","));
    }
    HousePlan::default()
}

fn house_geometry(
    world: &World,
    res: &SimResources,
    hearth: Tile,
    action: &Action,
    reserve_only: bool,
    template: Option<&sim_core::colony::building_template::BuildingTemplate>,
    overflow: bool,
) -> HousePlan {
    let mut profile = super::house_profile::HouseProfile::new(res.current_tick, reserve_only);
    let Action::House {
        wall,
        door,
        bed,
        max_beds,
        service_cells,
        completion_role,
    } = *action
    else {
        return HousePlan::default();
    };
    if !res.colony.space_sites.is_empty()
        || (!reserve_only && world.query::<&ColonySite>().iter().next().is_some())
    {
        return HousePlan::default();
    }
    let store = completion_role == Some(sim_core::rooms::RoomRole::Storehouse);
    if [wall, door, bed]
        .iter()
        .filter(|&&kind| !store || kind != bed)
        .any(|&kind| {
            !crate::runtime::knowledge::anyone_practises(world, knowledge::gates().build(kind))
        })
    {
        return HousePlan::default();
    }
    let beds = if store {
        0
    } else {
        template_housing::unhoused(world, res).min(max_beds)
    };
    if (store
        && res.colony.rooms.values().any(|room| {
            room.role == sim_core::rooms::RoomRole::Storehouse
                && super::housing::constructed(res, room)
        }))
        || (!store && beds == 0)
    {
        return HousePlan::default();
    }
    let stock: Vec<_> = res.colony.zone_of_tile.keys().copied().collect();
    let area = beds
        .saturating_add(service_cells)
        .saturating_add((stock.len() as u32).min(beds.saturating_add(service_cells)));
    let mut width = 1u32;
    while width.saturating_mul(width) < area {
        width += 1;
    }
    let Some(space) = res.rules.colony.and_then(|rule| rule.space) else {
        return HousePlan::default();
    };
    let fixed = template
        .and_then(|template| {
            Some((
                template.footprint.0.checked_sub(2)?,
                template.footprint.1.checked_sub(2)?,
            ))
        })
        .filter(|(w, h)| *w > 0 && *h > 0);
    if template.is_some() && fixed.is_none() {
        return HousePlan::default();
    }
    if let Some((fixed_width, _)) = fixed {
        width = fixed_width;
    }
    let minimum_height = fixed.map_or_else(|| area.div_ceil(width).max(2), |(_, height)| height);
    if width.saturating_mul(minimum_height) > space.room_max_tiles {
        return HousePlan::default();
    }
    let actual_people: BTreeSet<_> = world
        .query::<&Position>()
        .iter()
        .map(|(_, pos)| (pos.x, pos.y))
        .collect();
    let people = BTreeSet::new();
    let mut placement = Vec::<u8>::new();
    // Per-call, pure placement checks: wall, door and bed have separate known/value bits.
    let mut placeable = |slot: usize, tile: Tile| {
        let grid = &res.tile_grid;
        if tile.0 >= grid.width || tile.1 >= grid.height {
            return false;
        }
        if placement.is_empty() {
            placement.resize(grid.terrain_type.len(), 0);
        }
        let i = grid.idx(tile.0, tile.1);
        let known = 1u8 << (slot * 2);
        let value = known << 1;
        if placement[i] & known == 0 {
            let checked = crate::commands::check_space_after_tree_clear(
                res,
                &people,
                [wall, door, bed][slot],
                tile,
                res.colony.trees.contains_key(&tile),
            );
            // Optional telemetry (WORLDSIM_MUX2_PROFILE=1): why a house piece does not fit; never read by decisions.
            if let Err(error) = &checked {
                if std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() == Ok("1") {
                    eprintln!(
                        "MUX2_HOUSE_PLACE {{\"tick\":{},\"slot\":{slot},\"x\":{},\"y\":{},\"why\":\"{error:?}\"}}",
                        res.current_tick, tile.0, tile.1
                    );
                }
            }
            let valid = checked.is_ok();
            placement[i] |= known | if valid { value } else { 0 };
        }
        placement[i] & value != 0
    };
    const KNOWN: u16 = 1;
    const BOUNDS: u16 = 2;
    const WALL: u16 = 4;
    const TREE: u16 = 8;
    const NODE: u16 = 16;
    const OCCUPIED: u16 = 32;
    const HOLDS_ITEMS: u16 = 64;
    const STOCK: u16 = 128;
    let mut geometry = Vec::<u16>::new();
    let mut tile_facts = |tile: Tile| {
        let grid = &res.tile_grid;
        if geometry.is_empty() {
            geometry.resize(grid.len(), 0);
        }
        // Candidate envelopes were checked in bounds before their tiles are visited.
        let i = grid.idx(tile.0, tile.1);
        if geometry[i] & KNOWN == 0 {
            geometry[i] = KNOWN
                | (u16::from(crate::runtime::rooms::bounds(res, tile)) * BOUNDS)
                | (u16::from(crate::runtime::jobs::items::has_wall(res, tile)) * WALL)
                | (u16::from(res.colony.trees.contains_key(&tile)) * TREE)
                | (u16::from(res.colony.nodes.contains_key(&tile)) * NODE)
                | (u16::from(
                    crate::runtime::jobs::items::under_building(res, tile)
                        || res.colony.beds.contains_key(&tile),
                ) * OCCUPIED)
                | (u16::from(can_hold_items(res, tile)) * HOLDS_ITEMS)
                | (u16::from(res.colony.zone_of_tile.contains_key(&tile)) * STOCK);
        }
        geometry[i]
    };
    let inside = |tile: Tile, x: u32, y: u32, width: u32, height: u32| {
        tile.0 > x && tile.0 <= x + width && tile.1 > y && tile.1 <= y + height
    };
    profile.phase(1);
    // Prefix counts make candidate capacity checks constant-time, independent of envelope area.
    let stride = res.tile_grid.width as usize + 1;
    let (capacity, stock_capacity) = house_capacity(res, bed, store);
    let free_cells = |x: u32, y: u32, width: u32, height: u32| {
        rectangle_count(&capacity, stride, x, y, width, height)
    };
    profile.phase(2);
    let mut local_origins = BTreeSet::new();
    // Adjacent aspect ratios search around service anchors; the original ratio retains its global fallback.
    let candidate_widths = if fixed.is_some() {
        vec![width]
    } else {
        vec![width.saturating_sub(1).max(2), width, width + 1]
    };
    for candidate_width in candidate_widths {
        for anchor in stock.iter().copied().chain(std::iter::once(hearth)) {
            for y in anchor
                .1
                .saturating_sub(space.room_max_tiles / candidate_width)
                .max(1)..anchor.1
            {
                for x in anchor.0.saturating_sub(candidate_width).max(1)..anchor.0 {
                    local_origins.insert((x, y, candidate_width));
                }
            }
        }
    }
    let housing_bounds = template
        .is_some()
        .then(|| super::zone_growth::allowed_bounds(res, sim_core::colony::zones::ZoneUse::Housing))
        .flatten();
    let storage_bounds = store
        .then(|| super::zone_growth::allowed_bounds(res, sim_core::colony::zones::ZoneUse::Storage))
        .flatten();
    let mut locations = Vec::new();
    for ((x, y, width), is_local) in house_origins(res, width, &local_origins) {
        let minimum_height =
            fixed.map_or_else(|| area.div_ceil(width).max(2), |(_, height)| height);
        if x + width + 2 >= res.tile_grid.width {
            continue;
        }
        for height in
            minimum_height..=fixed.map_or(space.room_max_tiles / width, |(_, height)| height)
        {
            if y + height + 2 >= res.tile_grid.height {
                break;
            }
            // Zone containment only gets harder as the envelope grows taller (D-MGROW-6).
            let envelope = (width + 2, height + 2);
            if !super::zone_growth::within(housing_bounds, (x, y), envelope)
                || !super::zone_growth::within(storage_bounds, (x, y), envelope)
            {
                break;
            }
            if template.is_some()
                && !template_selection::inside_housing(res, (x, y), (width + 2, height + 2))
            {
                break;
            }
            if store
                && !super::zone_growth::allows(
                    res,
                    sim_core::colony::zones::ZoneUse::Storage,
                    (x, y),
                    (width + 2, height + 2),
                )
            {
                break;
            }
            if free_cells(x, y, width, height) >= (beds + service_cells) as usize {
                locations.push((x, y, width, height));
                // Only bounded service-anchor origins explore alternative envelopes.
                if !is_local {
                    break;
                }
            }
        }
    }
    profile.phase(3);
    profile.candidates(locations.len());
    // Only an enabled capped Wood policy admits new housing-clearance production.
    let clearing_budget = sim_core::colony::steward::rules().ok().and_then(|data| {
        data.rules.iter().find_map(|rule| {
            let Action::Wood {
                items,
                cap_log_margin: Some(margin),
                ..
            } = &rule.action
            else {
                return None;
            };
            if !res.steward.enabled
                || !res.steward.scope.permits(rule.scope)
                || (rule.extended && !res.steward.extended)
            {
                return None;
            }
            let (have, marked) = wood_supply(world, res, items, true);
            Some((
                items,
                have.saturating_add(marked),
                building_log_need(world, items),
                pending_shelter_logs(world, res, items),
                *margin,
                fuel_input_need(world, res, items),
            ))
        })
    });
    let locations = house_locations(locations, &stock_capacity, stride, hearth);
    profile.phase(4);
    let camp_radius = sim_core::colony::steward::rules()
        .ok()
        .and_then(|data| {
            data.rules.iter().find_map(|rule| match rule.action {
                Action::Wood { camp_radius, .. } => Some(camp_radius),
                _ => None,
            })
        })
        .unwrap_or(0);
    let can_chop = crate::runtime::knowledge::anyone_practises(
        world,
        knowledge::gates().designation(sim_core::colony::Designation::Chop),
    );
    let outdoor_fields: Vec<_> = res
        .cultivation
        .fields
        .keys()
        .copied()
        .filter(|&tile| {
            crate::runtime::cultivation::occupies(res, tile)
                && !crate::runtime::rooms::roofed(res, tile)
        })
        .collect();
    let shortlist = !store && clearing_budget.is_some();
    let mut first_valid: Option<usize> = None;
    let mut scored = 0;
    let mut best: Option<(u32, HousePlan)> = None;
    // Original-map accessibility is unchanged across candidate shells in this call.
    let mut original_access: Option<Vec<Tile>> = None;
    let mut permission = Vec::<u8>::new();
    // Keep the first real query (including nav-cache warming), then reuse it in this call.
    let mut permitted_tile = |tile: Tile| {
        let grid = &res.tile_grid;
        if tile.0 >= grid.width || tile.1 >= grid.height {
            return permitted(res, tile);
        }
        if permission.is_empty() {
            permission.resize(grid.len(), 0);
        }
        let i = grid.idx(tile.0, tile.1);
        if permission[i] == 0 {
            permission[i] = if permitted(res, tile) { 2 } else { 1 };
        }
        permission[i] == 2
    };
    let template_geometry = template.map(template_housing::TemplateGeometry::new);
    for (index, (x, y, width, height)) in locations.into_iter().enumerate() {
        // Bound both expensive scores and all additional candidate visits.
        if first_valid.is_some_and(|first| index > first + 256) || scored == 16 {
            break;
        }
        profile.visit();
        if x + width + 2 >= res.tile_grid.width || y + height + 2 >= res.tile_grid.height {
            profile.reject(0);
            continue;
        }
        if (y..=y + height + 1).any(|yy| {
            (x..=x + width + 1).any(|xx| crate::runtime::cultivation::occupies(res, (xx, yy)))
        }) {
            profile.reject(1);
            continue;
        }
        let centre = (x + width.div_ceil(2), y + height.div_ceil(2));
        let preferred_door = if hearth.0.abs_diff(centre.0) > hearth.1.abs_diff(centre.1) {
            (
                if hearth.0 < centre.0 {
                    x
                } else {
                    x + width + 1
                },
                centre.1,
            )
        } else {
            (
                centre.0,
                if hearth.1 < centre.1 {
                    y
                } else {
                    y + height + 1
                },
            )
        };
        // Keep the hearth-facing side, but choose a legal opening in its natural boundary.
        let mut openings: Vec<_> = if preferred_door.0 == x || preferred_door.0 == x + width + 1 {
            (y + 1..=y + height)
                .map(|yy| (preferred_door.0, yy))
                .collect()
        } else {
            (x + 1..=x + width)
                .map(|xx| (xx, preferred_door.1))
                .collect()
        };
        let all_sides = || -> Vec<Tile> {
            (x + 1..=x + width)
                .flat_map(|xx| [(xx, y), (xx, y + height + 1)])
                .chain((y + 1..=y + height).flat_map(|yy| [(x, yy), (x + width + 1, yy)]))
                .collect()
        };
        if inside(hearth, x, y, width, height) {
            openings = all_sides();
            openings.sort_by_key(|&tile| (distance(tile, hearth), tile.1, tile.0));
        } else {
            // v5 M1b (seed-5 stall): the hearth-facing side first, then the other sides, so an envelope whose
            // hearth side is blocked outside still gets a legal door instead of being dropped.
            let preferred: BTreeSet<Tile> = openings.iter().copied().collect();
            openings = all_sides();
            openings.sort_by_key(|&tile| {
                (
                    !preferred.contains(&tile),
                    distance(tile, preferred_door),
                    tile.1,
                    tile.0,
                )
            });
        }
        let rotations = template_geometry
            .as_ref()
            .map_or_else(Vec::new, |geometry| {
                geometry.rotations((x, y), (width + 2, height + 2))
            });
        if template.is_some() {
            openings.retain(|tile| rotations.iter().any(|(door, _)| door == tile));
        }
        let Some(door_tile) = openings.into_iter().find(|&tile| {
            let outside = if tile.0 == x {
                (x - 1, tile.1)
            } else if tile.0 == x + width + 1 {
                (tile.0 + 1, tile.1)
            } else if tile.1 == y {
                (tile.0, y - 1)
            } else {
                (tile.0, tile.1 + 1)
            };
            let why = if !permitted_tile(tile) {
                15
            } else if !crate::runtime::nav::passable(res, outside) {
                16
            } else if !permitted_tile(outside) {
                17
            } else if !placeable(1, tile) {
                18
            } else {
                return true;
            };
            profile.reject(why);
            false
        }) else {
            profile.reject(2);
            continue;
        };
        let rotation = rotations
            .iter()
            .find_map(|(door, rotation)| (*door == door_tile).then_some(*rotation))
            .unwrap_or(0);
        let expanded = match template_geometry.as_ref() {
            Some(geometry) => match geometry.expanded(rotation) {
                Some(plan) => Some(plan),
                None => {
                    profile.reject(3);
                    continue;
                }
            },
            None => None,
        };
        let mut clearing = Vec::new();
        let mut border = Vec::new();
        let mut free = Vec::new();
        let mut valid = true;
        let mut why = 9;
        for yy in y..=y + height + 1 {
            for xx in x..=x + width + 1 {
                let tile = (xx, yy);
                let facts = tile_facts(tile);
                if facts & BOUNDS != 0 {
                    // Reuse constructed walls, but never substitute terrain for a house wall.
                    if facts & WALL == 0 {
                        valid = false;
                        why = 4;
                        break;
                    }
                    continue;
                }
                let tree = facts & TREE != 0;
                if tree {
                    if !can_chop
                        || distance(tile, hearth) <= camp_radius
                        || !permitted_tile(tile)
                        || res
                            .colony
                            .designations
                            .get(&tile)
                            .is_some_and(|mark| *mark != sim_core::colony::Designation::Chop)
                    {
                        valid = false;
                        why = 5;
                        break;
                    }
                    clearing.push(tile);
                }
                if xx == x || xx == x + width + 1 || yy == y || yy == y + height + 1 {
                    let kind = if tile == door_tile { door } else { wall };
                    if !permitted_tile(tile) || !placeable(usize::from(tile == door_tile), tile) {
                        profile.reject(if permitted_tile(tile) { 20 } else { 19 });
                        valid = false;
                        why = 6;
                        break;
                    }
                    border.push(Command::PlaceBlueprint { kind, x: xx, y: yy });
                } else {
                    if facts & (NODE | WALL) != 0 {
                        valid = false;
                        why = 7;
                        break;
                    }
                    // Existing storage and finished structures remain untouched inside the shell.
                    if facts & OCCUPIED != 0 {
                        continue;
                    }
                    if facts & HOLDS_ITEMS == 0 || !permitted_tile(tile) {
                        valid = false;
                        why = 8;
                        break;
                    }
                    // A store uses existing usable stock cells as service capacity;
                    // a bedroom still needs unallocated cells for its bed placements.
                    if (store && free_cells(xx - 1, yy - 1, 1, 1) == 1)
                        || (!store && facts & STOCK == 0 && placeable(2, tile))
                    {
                        free.push(tile);
                    }
                }
            }
            if !valid {
                break;
            }
        }
        if !valid || free.len() < (beds + service_cells) as usize {
            profile.reject(why);
            continue;
        }
        if expanded.is_some_and(|plan| !template_housing::preview(res, &people, plan, (x, y))) {
            profile.reject(10);
            continue;
        }
        let boundary: BTreeSet<_> = border
            .iter()
            .filter_map(|command| match command {
                Command::PlaceBlueprint { x, y, .. } => Some((*x, *y)),
                _ => None,
            })
            .collect();
        let local = |tile: Tile| (tile.0 + x, tile.1 + y);
        let rooms = sim_core::rooms::detect(
            width + 2,
            height + 2,
            1,
            width * height,
            |tile| {
                boundary.contains(&local(tile)) || crate::runtime::rooms::bounds(res, local(tile))
            },
            |tile| local(tile) == door_tile,
            |tile| boundary.contains(&local(tile)),
        );
        if rooms.len() != 1 {
            profile.reject(11);
            continue;
        }
        let enclosed_stock: Vec<_> = stock
            .iter()
            .copied()
            .filter(|&tile| inside(tile, x, y, width, height))
            .collect();
        let Some(room) = rooms.into_iter().find(|room| {
            room.built
                && !room.doors.is_empty()
                && enclosed_stock
                    .iter()
                    .all(|tile| room.tiles.contains(&(tile.0 - x, tile.1 - y)))
                && free
                    .iter()
                    .filter(|tile| room.tiles.contains(&(tile.0 - x, tile.1 - y)))
                    .count()
                    >= (beds + service_cells) as usize
        }) else {
            profile.reject(12);
            continue;
        };
        if roofs_outdoor_fields(res, &boundary, &outdoor_fields, space.room_max_tiles) {
            profile.reject(13);
            continue;
        }
        free.retain(|tile| room.tiles.contains(&(tile.0 - x, tile.1 - y)));
        free.sort_by_key(|&tile| (Reverse(distance(tile, hearth)), tile.1, tile.0));
        let mut reserved: BTreeSet<_> = boundary
            .iter()
            .copied()
            .chain(free.iter().copied().take(beds as usize))
            .collect();
        let covered = boundary
            .iter()
            .copied()
            .chain(room.tiles.iter().copied().map(local))
            .collect();
        if let Some(plan) = expanded {
            reserved = template_housing::piece_tiles(plan, (x, y));
        }
        if let Some((items, committed, building, pending, margin, fuel)) = clearing_budget {
            let added: u32 = clearing
                .iter()
                .filter(|tile| !res.colony.designations.contains_key(tile))
                .filter_map(|tile| res.colony.trees.get(tile))
                .map(|tree| u32::from(tree.logs))
                .sum();
            if added > 0 {
                let log_cost = |kind: sim_core::colony::BlueprintKind| {
                    kind.definition()
                        .needs
                        .iter()
                        .filter(|need| items.contains(&need.item))
                        .map(|need| u32::from(need.count))
                        .sum::<u32>()
                };
                let mut cost = border
                    .iter()
                    .filter_map(|command| match command {
                        Command::PlaceBlueprint { kind, .. } => Some(log_cost(*kind)),
                        _ => None,
                    })
                    .sum::<u32>()
                    .saturating_add(log_cost(bed).saturating_mul(beds));
                if let Some(plan) = expanded {
                    let Ok(costs) = template_selection::costs(res, plan) else {
                        continue;
                    };
                    cost = costs
                        .iter()
                        .filter(|(item, _)| items.contains(item))
                        .map(|(_, count)| *count)
                        .sum();
                }
                let demand = if store {
                    building.max(pending).saturating_add(cost)
                } else {
                    building.max(cost)
                };
                let target = demand.saturating_add(margin).saturating_add(fuel);
                // FRAME1 F1: while people lack a home, clearing logs may overflow the wood cap (else growth stalls once only wooded anchors remain).
                if !overflow && committed.saturating_add(added) > target {
                    continue;
                }
            }
        }
        // Wall sites block navigation immediately. Validate the complete shell on an
        // isolated map only after the cheaper geometry and material-budget checks.
        let mut future_nav = sim_core::nav::NavState::default();
        future_nav.install(if res.nav.is_built() {
            res.nav.map().clone()
        } else {
            crate::runtime::nav::build(res)
        });
        let access = original_access.get_or_insert_with(|| {
            let original_nav = if res.nav.is_built() {
                &res.nav
            } else {
                &future_nav
            };
            original_nav.preview_reachable_tiles(
                hearth,
                actual_people
                    .iter()
                    .copied()
                    .chain(res.colony.workshops.values().map(|shop| shop.work_tile()))
                    .chain(res.colony.site_work_tiles.values().copied())
                    .chain(stock.iter().copied()),
            )
        });
        for command in &border {
            if let Command::PlaceBlueprint { kind, x, y } = command {
                use sim_core::colony::content::PlannedNav;
                let cost = match kind.definition().planned_nav {
                    PlannedNav::Blocked => sim_core::nav::IMPASSABLE,
                    PlannedNav::Door => sim_core::nav::COST_DOOR,
                    PlannedNav::Unchanged => continue,
                };
                future_nav.set_cost((*x, *y), cost);
            }
        }
        if !future_nav.preview_reaches_all(
            hearth,
            boundary
                .iter()
                .copied()
                .chain(room.tiles.iter().copied().map(local))
                .chain(access.iter().copied()),
        ) {
            continue;
        }
        let score = if shortlist {
            let Some(path) = future_nav.preview_path(door_tile, hearth) else {
                continue;
            };
            let mut previous = door_tile;
            path.iter()
                .map(|&next| {
                    let cost = future_nav.map().step_cost(previous, next);
                    previous = next;
                    cost
                })
                .sum()
        } else {
            0
        };
        let commands = if !clearing.is_empty() {
            let tiles: Vec<_> = clearing
                .into_iter()
                .filter(|tile| !res.colony.designations.contains_key(tile))
                .collect();
            if tiles.is_empty() {
                Vec::new()
            } else {
                vec![Command::DesignateChopTiles { tiles }]
            }
        } else {
            free.sort_by_key(|&tile| (Reverse(distance(tile, hearth)), tile.1, tile.0));
            let mut commands: Vec<_> = free
                .into_iter()
                .take(beds as usize)
                .map(|(x, y)| Command::PlaceBlueprint { kind: bed, x, y })
                .collect();
            commands.extend(border);
            // Occupancy delays the selected geometry; it must not redirect the home.
            if commands.iter().any(|command| match command {
                Command::PlaceBlueprint { kind, x, y } => {
                    crate::commands::check_space_after_tree_clear(
                        res,
                        &actual_people,
                        *kind,
                        (*x, *y),
                        false,
                    )
                    .is_err()
                }
                _ => false,
            }) {
                commands.clear();
            }
            if let (Some(template), Some(plan)) = (template, expanded) {
                if !template_housing::preview(res, &actual_people, plan, (x, y)) {
                    commands.clear();
                } else if !commands.is_empty() {
                    commands = vec![Command::BuildTemplate {
                        id: template.id.clone(),
                        anchor: (x, y),
                        rotation,
                        station: None,
                    }];
                }
            }
            commands
        };
        let candidate = HousePlan {
            commands,
            reserved,
            covered,
        };
        if !shortlist {
            return candidate;
        }
        first_valid.get_or_insert(index);
        scored += 1;
        // Equal route costs retain the original stable housing order.
        if best.as_ref().is_none_or(|(cost, _)| score < *cost) {
            best = Some((score, candidate));
        }
    }
    best.map_or_else(HousePlan::default, |(_, plan)| plan)
}

fn teach(world: &World, res: &SimResources) -> Vec<Command> {
    for (node, state) in res.colony.tech.states.iter().enumerate() {
        if state.status != TechStatus::AtRisk || state.practitioners == 0 {
            continue;
        }
        let Ok(node) = u8::try_from(node) else {
            continue;
        };
        if res.colony.teach_orders.iter().any(|o| o.knowledge == node) {
            continue;
        }
        let teacher = world
            .query::<(&Agent, &Knowledge)>()
            .without::<&Child>()
            .iter()
            .filter(|(_, (_, k))| k.practises(node))
            .map(|(_, (a, _))| a.id)
            .min();
        let Some(teacher) = teacher else {
            continue;
        };
        let learner = world
            .query::<(
                &Agent,
                Option<&Knowledge>,
                Option<&Temperament>,
                Option<&Life>,
            )>()
            .without::<&Child>()
            .iter()
            .filter(|(_, (a, k, _, _))| {
                a.id != teacher
                    && !k.is_some_and(|k| k.practises(node))
                    && !res.colony.teach_orders.iter().any(|o| o.learner == a.id)
                    && !res
                        .steward
                        .vetoed(&Target::Teach(a.id, node), res.current_tick)
            })
            .map(|(_, (a, _, t, l))| {
                (
                    Reverse(t.map_or(0, |t| t.ns)),
                    Reverse(l.map_or(i64::MIN, |l| l.born_tick)),
                    a.id,
                )
            })
            .min();
        if let Some((_, _, learner)) = learner {
            return vec![Command::OrderTeach {
                teacher,
                learner,
                knowledge: node,
            }];
        }
    }
    Vec::new()
}

/// Recipe targets shared by actual orders and their layout prerequisite.
fn wanted_bills(
    world: &World,
    res: &SimResources,
    action: &Action,
) -> Vec<(sim_core::colony::RecipeKind, u16)> {
    let Action::Bills {
        recipes,
        winter_recipe,
        days,
        fuel,
        stocked,
        replace_tag,
        ..
    } = action
    else {
        return Vec::new();
    };
    if stocked
        .iter()
        .any(|&kind| crate::runtime::jobs::bills::stockpiled(res, kind) == 0)
    {
        return Vec::new();
    }
    let replacing = replace_tag
        .as_deref()
        .map(|tag| super::production::tool_holders(world, tag));
    let mut chosen = false;
    let mut wanted: Vec<_> = recipes
        .iter()
        .map(|&(kind, target)| {
            let Some(definition) = kind.recipe() else {
                return (kind, target);
            };
            let target = match replacing {
                None => target,
                // Only the first practised recipe replaces; later fallbacks are zeroed.
                Some(_) if chosen || !super::production::recipe_practised(world, kind) => 0,
                Some(holders) => {
                    chosen = true;
                    u16::try_from(u32::from(target).saturating_mul(holders)).unwrap_or(u16::MAX)
                }
            };
            let physical = maintain_count(world, res, definition.output.0);
            let counted = crate::runtime::jobs::bills::bill_count(world, res, definition.output.0);
            let effective = u32::from(target).saturating_sub(physical.saturating_sub(counted));
            (kind, u16::try_from(effective).unwrap_or(u16::MAX))
        })
        .collect();
    if *days > 0 {
        let mut target = fuel_target(res, *winter_recipe, *days, fuel.as_ref());
        if fuel.is_some() {
            if let Some(definition) = winter_recipe.recipe() {
                let counted =
                    crate::runtime::jobs::bills::bill_count(world, res, definition.output.0);
                target = counted.saturating_add(target.saturating_sub(fuel_supplied(
                    world,
                    res,
                    *winter_recipe,
                )));
            }
        }
        wanted.push((*winter_recipe, u16::try_from(target).unwrap_or(u16::MAX)));
    }
    wanted
}

/// Unmet, known production work that needs a workshop footprint.
pub(crate) fn workshop_space_needed(world: &World, res: &SimResources) -> bool {
    let Ok(data) = sim_core::colony::steward::rules() else {
        return false;
    };
    data.rules
        .iter()
        .filter(|rule| {
            res.steward.scope.permits(rule.scope)
                && (!rule.extended || res.steward.extended || rule.grace_ticks.is_some())
        })
        .any(|rule| {
            if let Action::FoodPlan(policy) = &rule.action {
                return super::food::workshop_space_needed(world, res, policy);
            }
            wanted_bills(world, res, &rule.action)
                .into_iter()
                .any(|(recipe, target)| {
                    let Some(def) = recipe.recipe() else {
                        return false;
                    };
                    target > 0
                        && crate::runtime::knowledge::anyone_practises(
                            world,
                            knowledge::gates().build(def.workshop),
                        )
                        && crate::runtime::knowledge::anyone_practises(
                            world,
                            knowledge::gates().recipe(recipe),
                        )
                        && !res
                            .colony
                            .workshops
                            .values()
                            .any(|shop| def.supports_workshop(shop.kind))
                        && !world
                            .query::<&ColonySite>()
                            .iter()
                            .any(|(_, site)| def.supports_workshop(site.kind))
                })
        })
}

/// Number of sleeping slots covered by existing buildings (beds + hut capacity).
pub fn covered_beds(res: &SimResources) -> u32 {
    template_housing::covered(res)
}

/// LOOP-CAL-9: wood cap target `(target, building_need, pending_shelter)`.
/// Returns `None` when the cap is not active (no `cap_log_margin`).
pub fn wood_cap_target(world: &World, res: &SimResources) -> Option<(u32, u32, u32)> {
    wood_budget_observation(world, res)
        .map(|(target, building, pending, _, _)| (target, building, pending))
}

/// Actual log target, construction demand, pending shelter, margin and fuel-input logs.
pub fn wood_budget_observation(
    world: &World,
    res: &SimResources,
) -> Option<(u32, u32, u32, u32, u32)> {
    let data = sim_core::colony::steward::rules().ok()?;
    let rule = data.rules.iter().find(|r| {
        matches!(
            r.action,
            sim_core::colony::steward::Action::Wood {
                cap_log_margin: Some(_),
                ..
            }
        )
    })?;
    let sim_core::colony::steward::Action::Wood {
        items,
        cap_log_margin: Some(margin),
        ..
    } = &rule.action
    else {
        return None;
    };
    let building_need: u32 = world
        .query::<&sim_core::colony::MaterialNeeds>()
        .iter()
        .map(|(_, n)| {
            n.used()
                .filter(|l| items.contains(&l.kind))
                .map(|l| u32::from(l.needed.saturating_sub(l.delivered)))
                .sum::<u32>()
        })
        .sum();
    let pending = pending_shelter_logs(world, res, items);
    let fuel_logs = fuel_input_need(world, res, items);
    let target = building_need
        .max(pending)
        .saturating_add(*margin)
        .saturating_add(fuel_logs);
    Some((target, building_need, pending, *margin, fuel_logs))
}

/// LOOP-CAL-9: estimate the log need for the house the steward is about to
/// place, before its blueprints exist.  Returns 0 when all agents already
/// have beds in constructed rooms (nothing pending) or when a house site is
/// already being prepared.  The estimate uses the same geometry as the house
/// rule: perimeter walls (2 logs each), one door (1 log), and one bed per
/// homeless agent (1 log each).
fn pending_shelter_logs(
    world: &World,
    res: &SimResources,
    log_items: &[sim_core::colony::ItemKind],
) -> u32 {
    use sim_core::colony::steward::{rules, Action};
    use sim_core::colony::BlueprintKind;
    // If a house site is already being cleared/built, blueprints will appear
    // and building_need covers them.
    if !res.colony.space_sites.is_empty() || template_housing::pending(res) {
        return 0;
    }
    let Ok(data) = rules() else {
        return 0;
    };
    let Some(rule) = data
        .rules
        .iter()
        .find(|r| matches!(r.action, Action::House { .. }))
    else {
        return 0;
    };
    let Action::House {
        wall,
        door,
        bed,
        max_beds,
        service_cells,
        ..
    } = rule.action
    else {
        return 0;
    };
    // Count beds in constructed rooms (same as the house function).
    let beds = template_housing::unhoused(world, res).min(max_beds);
    if beds == 0 {
        return 0;
    }
    if let Some(exact) = template_selection::pending_logs(world, res, log_items) {
        return exact;
    }
    // Nothing affordable yet: preserve the original estimator to drive acquisition.
    let stock = res.colony.zone_of_tile.len() as u32;
    let area = beds
        .saturating_add(service_cells)
        .saturating_add(stock.min(beds.saturating_add(service_cells)));
    let mut width = 1u32;
    while width.saturating_mul(width) < area {
        width += 1;
    }
    let height = area.div_ceil(width).max(2);
    // Perimeter of the (width+2) × (height+2) external rectangle.
    let perimeter = 2u32
        .saturating_mul(width.saturating_add(2))
        .saturating_add(2u32.saturating_mul(height))
        .max(4); // at least 4 tiles
                 // Look up log costs from blueprint data.
    let bp = |kind: BlueprintKind| {
        let def = kind.definition();
        def.needs
            .iter()
            .filter(|n| log_items.contains(&n.item))
            .map(|n| u32::from(n.count))
            .sum::<u32>()
    };
    let wall_cost = bp(wall);
    let door_cost = bp(door);
    let bed_cost = bp(bed);
    // (perimeter - 1) walls + 1 door + beds bedrolls
    (perimeter.saturating_sub(1))
        .saturating_mul(wall_cost)
        .saturating_add(door_cost)
        .saturating_add(beds.saturating_mul(bed_cost))
}

fn fuel_target(
    res: &SimResources,
    recipe: sim_core::colony::RecipeKind,
    days: u16,
    policy: Option<&sim_core::colony::steward::FuelPlan>,
) -> u32 {
    let Some(policy) = policy else {
        return u32::from(days).saturating_mul(winter_daily_fuel(res));
    };
    let season = crate::runtime::resource_regen::season_at(res);
    let preparing = season.is_some_and(|(season, _)| season >= policy.prepare_season as usize);
    // In winter the reserve covers only the winter days left (today included); spring
    // falls back to the warm reserve, so a full reserve ordered late is surplus.
    let days = match season {
        Some((crate::runtime::settlement::food_economy::WINTER, day)) => u32::from(days).min(
            res.rules
                .season_days()
                .saturating_sub(day)
                .saturating_add(1),
        ),
        _ => u32::from(days),
    };
    let units = if preparing {
        winter_daily_fuel(res)
            .saturating_mul(days)
            .saturating_mul(policy.buffer_permille)
            .div_ceil(1000)
    } else {
        daily_fuel(res).saturating_mul(u32::from(policy.warm_days))
    };
    let quantum = recipe
        .recipe()
        .map_or(1, |definition| u32::from(definition.output.1).max(1));
    units.div_ceil(quantum).saturating_mul(quantum)
}

fn fuel_supplied(world: &World, res: &SimResources, recipe: sim_core::colony::RecipeKind) -> u32 {
    let making: u32 = world
        .query::<&sim_core::colony::Job>()
        .iter()
        .filter_map(|(_, job)| {
            let sim_core::colony::JobKind::Craft { workshop, bill, .. } = job.kind else {
                return None;
            };
            if !matches!(job.stage, sim_core::colony::JobStage::Working { .. }) {
                return None;
            }
            let bill = res.colony.workshops.get(&workshop)?.bill(bill)?;
            (bill.recipe == recipe).then(|| {
                recipe
                    .recipe()
                    .map_or(0, |definition| u32::from(definition.output.1))
            })
        })
        .sum();
    crate::runtime::jobs::hearth::feedable_firewood(res)
        .saturating_add(crate::runtime::jobs::hearth::settlement_wood(res))
        .saturating_add(making)
}

fn fuel_input_need(world: &World, res: &SimResources, logs: &[sim_core::colony::ItemKind]) -> u32 {
    let Ok(data) = sim_core::colony::steward::rules() else {
        return 0;
    };
    data.rules
        .iter()
        .filter_map(|rule| {
            let Action::Bills {
                winter_recipe,
                days,
                fuel: Some(policy),
                ..
            } = &rule.action
            else {
                return None;
            };
            if !res.steward.scope.permits(rule.scope) || (rule.extended && !res.steward.extended) {
                return None;
            }
            let recipe = winter_recipe.recipe()?;
            if !crate::runtime::knowledge::anyone_practises(
                world,
                knowledge::gates().recipe(*winter_recipe),
            ) {
                return None;
            }
            let supplied = fuel_supplied(world, res, *winter_recipe);
            let batches = fuel_target(res, *winter_recipe, *days, Some(policy))
                .saturating_sub(supplied)
                .div_ceil(u32::from(recipe.output.1).max(1));
            Some(
                recipe
                    .inputs
                    .iter()
                    .filter(|(item, _)| logs.contains(item))
                    .map(|(_, count)| batches.saturating_mul(u32::from(*count)))
                    .sum::<u32>(),
            )
        })
        .sum()
}

fn daily_fuel(res: &SimResources) -> u32 {
    use crate::runtime::settlement::firewood::{burn_hours, night_tick_at, winter_burn_per_hour};
    let per_hearth = res.rules.society.firewood.map_or(0, |rule| {
        u32::from(winter_burn_per_hour(
            res,
            &rule,
            night_tick_at(res, &rule, res.current_tick),
        ))
        .saturating_mul(burn_hours(&rule))
    });
    crate::runtime::settlement::fire::effective_burn_per_hour(res, per_hearth)
        .saturating_mul(res.settlements.len().max(1) as u32)
}
fn winter_daily_fuel(res: &SimResources) -> u32 {
    res.rules
        .society
        .firewood
        .map_or(0, |rule| {
            u32::from(rule.burn_per_hour[3])
                .saturating_mul(crate::runtime::settlement::firewood::burn_hours(&rule))
                .saturating_mul(res.settlements.len().max(1) as u32)
        })
        .max(daily_fuel(res))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::colony::RecipeKind;
    #[test]
    fn winter_reserve_counts_each_hearth_before_comparing_current_demand() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("content");
        let mut res = SimResources::new(16, 16, sim_core::MaterialRegistry::new());
        res.rules = sim_core::rules::WorldRules::colony(0);
        res.ticks_per_day = res.rules.calendar.ticks_per_day;
        res.rules.clock_offset_ticks = 0;
        res.current_tick = 7 * res.ticks_per_day + res.ticks_per_day / 2;
        let data = sim_core::colony::steward::rules().expect("rules");
        let Action::Bills {
            winter_recipe,
            days,
            fuel: Some(policy),
            ..
        } = &data
            .rules
            .iter()
            .find(|rule| rule.id == 9)
            .expect("fuel")
            .action
        else {
            panic!("fuel bills");
        };
        for (hearths, expected_target) in [(0u32, 296), (1, 296), (2, 588), (3, 880)] {
            res.settlements.clear();
            for id in 0..hearths {
                res.settlements
                    .insert(id, sim_core::components::Settlement::new_with_id(id, 0));
            }
            let count = hearths.max(1);
            assert_eq!(daily_fuel(&res), 13 * count, "summer, hearths={hearths}");
            assert_eq!(
                winter_daily_fuel(&res),
                39 * count,
                "nominal winter, hearths={hearths}"
            );
            assert_eq!(
                fuel_target(&res, *winter_recipe, *days, Some(policy)),
                expected_target,
                "rounded physical fuel, hearths={hearths}"
            );
        }
        // Current demand already includes every hearth. Do not scale the max again.
        res.rules
            .society
            .firewood
            .as_mut()
            .expect("firewood")
            .burn_per_hour[1] = 5;
        assert_eq!(daily_fuel(&res), 195);
        assert_eq!(winter_daily_fuel(&res), 195);
        res.rules.society.firewood = None;
        assert_eq!(winter_daily_fuel(&res), 0);
    }

    #[test]
    fn seasonal_fuel_rounds_real_recipe_batches_and_tools_have_no_fuel() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("content");
        let mut res = SimResources::new(16, 16, sim_core::MaterialRegistry::new());
        res.rules = sim_core::rules::WorldRules::colony(0);
        res.ticks_per_day = res.rules.calendar.ticks_per_day;
        res.rules.clock_offset_ticks = 0;
        let data = sim_core::colony::steward::rules().expect("rules");
        let tools = data.rules.iter().find(|rule| rule.id == 4).expect("tools");
        assert!(!tools.extended && tools.grace_ticks.is_none());
        let Action::Bills {
            days,
            fuel,
            recipes,
            ..
        } = &tools.action
        else {
            panic!("tools bills");
        };
        assert_eq!(*days, 0);
        assert!(fuel.is_none());
        assert_eq!(
            recipes,
            &vec![
                (RecipeKind::HaftAxe, 2),
                (RecipeKind::KnapFineBlade, 4),
                (RecipeKind::KnapBlade, 4),
            ]
        );
        let fuel = data.rules.iter().find(|rule| rule.id == 9).expect("fuel");
        let Action::Bills {
            winter_recipe,
            days,
            fuel: Some(policy),
            recipes,
            ..
        } = &fuel.action
        else {
            panic!("fuel bills");
        };
        assert!(recipes.is_empty());
        res.current_tick = 6 * res.ticks_per_day;
        let quantum = u32::from(winter_recipe.recipe().expect("recipe").output.1);
        assert_eq!(quantum, 4);
        assert_eq!(fuel_target(&res, *winter_recipe, *days, Some(policy)), 296);
        res.current_tick = 0;
        let warm = daily_fuel(&res) * 3;
        assert_eq!(
            fuel_target(&res, *winter_recipe, *days, Some(policy)),
            warm.div_ceil(4) * 4
        );
        assert_eq!(
            fuel_target(&res, *winter_recipe, 12, None),
            winter_daily_fuel(&res) * 12
        );
    }

    #[test]
    fn winter_fuel_reserve_covers_only_the_winter_days_left() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("content");
        let mut res = SimResources::new(16, 16, sim_core::MaterialRegistry::new());
        res.rules = sim_core::rules::WorldRules::colony(0);
        res.ticks_per_day = res.rules.calendar.ticks_per_day;
        res.rules.clock_offset_ticks = 0;
        let data = sim_core::colony::steward::rules().expect("rules");
        let Action::Bills {
            winter_recipe,
            days,
            fuel: Some(policy),
            ..
        } = &data
            .rules
            .iter()
            .find(|rule| rule.id == 9)
            .expect("fuel")
            .action
        else {
            panic!("fuel bills");
        };
        let season = u64::from(res.rules.season_days());
        let winter_start = 3 * season;
        // Given each winter day, the reserve is today plus the winter days after it.
        for day_of_winter in 1..=season {
            res.current_tick =
                (winter_start + day_of_winter - 1) * res.ticks_per_day + res.ticks_per_day / 2;
            assert_eq!(
                crate::runtime::resource_regen::season_at(&res),
                Some((3, u32::try_from(day_of_winter).expect("day")))
            );
            let left = u32::try_from(season - day_of_winter + 1)
                .expect("days")
                .min(u32::from(*days));
            let units = (winter_daily_fuel(&res) * left * policy.buffer_permille).div_ceil(1000);
            assert_eq!(
                fuel_target(&res, *winter_recipe, *days, Some(policy)),
                units.div_ceil(4) * 4,
                "winter day {day_of_winter}"
            );
        }
        // The last winter day asks for one day, not a fresh six-day reserve.
        assert!(
            fuel_target(&res, *winter_recipe, *days, Some(policy))
                < (winter_daily_fuel(&res) * u32::from(*days) * policy.buffer_permille)
                    .div_ceil(1000)
        );
    }

    #[test]
    fn data_only_stockpile_variant_changes_the_actual_ordinary_order() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled content");
        let engine = crate::worldgen::build_world_with(
            &crate::worldgen::WorldGenConfig::colony(29),
            sim_core::rules::WorldRules::colony(29),
        );
        let mut rule = sim_core::colony::steward::rules().expect("rules").rules[0].clone();
        let before = plan(&engine.world, &engine.resources, &rule);
        rule.id = 71;
        rule.action = Action::Stockpile {
            base_cells: 64,
            divisor: 100,
        };
        let after = plan(&engine.world, &engine.resources, &rule);
        assert_ne!(before, after);
        let Some(Command::AddStockpile { x0, y0, x1, y1 }) = after.first() else {
            panic!("stockpile candidate");
        };
        assert_eq!((x1 - x0 + 1) * (y1 - y0 + 1), 64);
    }
}

#[cfg(test)]
mod rule_coverage {
    use super::*;
    use sim_core::colony::{
        knowledge::{KnowledgeEntry, Source, TechState},
        wildlife::{Animal, AnimalState},
    };
    use sim_core::components::{Inventory, ResourceKind};
    #[test]
    fn all_authored_rules_have_a_positive_and_negative_fixture() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled content");
        for rule in &sim_core::colony::steward::rules().expect("rules").rules {
            if matches!(rule.action, Action::Defence { .. }) {
                continue;
            }
            let mut engine = crate::worldgen::build_world_with(
                &crate::worldgen::WorldGenConfig::colony(29),
                sim_core::rules::WorldRules::colony(29),
            );
            let mut settlement = sim_core::components::Settlement::new_with_id(999, 0);
            settlement.member_agents = engine
                .world
                .query::<&Agent>()
                .iter()
                .map(|(_, agent)| agent.id)
                .collect();
            engine.resources.settlements.insert(999, settlement);
            let people: Vec<_> = engine
                .world
                .query::<&Agent>()
                .without::<&Child>()
                .iter()
                .map(|(e, a)| (a.id, e))
                .collect();
            let all = Knowledge::from_entries(
                (0..knowledge::defs().nodes.len())
                    .map(|id| KnowledgeEntry::new(id as u8, Source::Oral, 1000, 0))
                    .collect(),
            );
            for &(_, entity) in &people {
                engine
                    .world
                    .insert_one(entity, all.clone())
                    .expect("knowledge");
            }
            if matches!(
                rule.action,
                Action::House {
                    completion_role: Some(sim_core::rooms::RoomRole::Bedroom),
                    ..
                }
            ) {
                fund_template_fixture(&mut engine);
            }
            match &rule.action {
                // Covered by production::alloy_hold_tests (needs a workshop with a steward bill).
                Action::Defence { .. } | Action::HoldForAlloy { .. } => continue,
                Action::Hunt { animal, .. } => {
                    for settlement in engine.resources.settlements.values_mut() {
                        settlement.stockpile.insert(ResourceKind::Food, 0);
                    }
                    for (_, inventory) in engine.world.query::<&mut Inventory>().iter() {
                        let count = inventory.get(ResourceKind::Food);
                        inventory.remove(ResourceKind::Food, count);
                    }
                    let tile = hearth_tiles(&engine.resources)[0];
                    engine.resources.colony.wildlife.animals.insert(
                        999,
                        Animal {
                            id: 999,
                            kind: *animal,
                            hp: 100,
                            state: AnimalState::Wander,
                            pos: tile,
                            pack: None,
                            born_tick: 0,
                            path: Vec::new(),
                            goal: None,
                            home: Some(tile),
                        },
                    );
                }
                Action::Teach => {
                    engine
                        .world
                        .insert_one(people[0].1, Knowledge::default())
                        .expect("learner");
                    engine.resources.colony.tech.states = vec![TechState {
                        status: TechStatus::AtRisk,
                        practitioners: 1,
                        holders: 1,
                        ..Default::default()
                    }];
                }
                // C2-b: the stock gate needs a stockpiled stack; replacement needs a stone-tagged axe.
                Action::Bills {
                    stocked,
                    replace_tag,
                    ..
                } => {
                    let tile = hearth_tiles(&engine.resources)[0];
                    let zone = (tile.0 + 2, tile.1 + 2);
                    for (i, &kind) in stocked.iter().enumerate() {
                        let cell = (zone.0 + i as u32, zone.1);
                        engine.resources.colony.zone_of_tile.insert(cell, 0);
                        engine.resources.colony.item_ledger.create(kind, 1);
                        crate::runtime::jobs::items::put_items(
                            &mut engine.resources,
                            cell,
                            sim_core::colony::ItemSpec::raw(kind, None),
                            1,
                        );
                    }
                    if let Some(tag) = replace_tag {
                        let axe = sim_core::colony::content::installed_or_bundled()
                            .items()
                            .find(|d| d.chop.is_some() && d.tags.iter().any(|t| t == tag))
                            .and_then(|d| sim_core::colony::ItemKind::from_name(&d.identity.id))
                            .expect("tagged axe");
                        engine
                            .world
                            .insert_one(
                                people[0].1,
                                sim_core::colony::Tool {
                                    item: sim_core::colony::ItemSpec::raw(axe, None),
                                    uses: 0,
                                },
                            )
                            .expect("held axe");
                    }
                }
                // CONTENT1: a wave waits for an answer; a caravan brings a wanted good and a surplus stack pays.
                Action::Migrants { .. } => {
                    let tile = hearth_tiles(&engine.resources)[0];
                    engine.resources.colony.neighbours.waves.push(
                        sim_core::colony::neighbours::Wave {
                            id: 1,
                            neighbour: 0,
                            people: Vec::new(),
                            pos: tile,
                            path: Vec::new(),
                            state: sim_core::colony::neighbours::VisitState::Waiting { since: 0 },
                            day: 0,
                            answer: None,
                            joined: Vec::new(),
                        },
                    );
                }
                Action::Barter(barter) => {
                    let tile = hearth_tiles(&engine.resources)[0];
                    let (give, keep) = barter.give[0];
                    // A surplus above the kept count, one stack per stockpile cell.
                    let mut left = keep + 30;
                    for i in 0..16u32 {
                        if left == 0 {
                            break;
                        }
                        let cell = (tile.0 + 2 + i % 4, tile.1 + 2 + i / 4);
                        let n = left.min(u32::from(give.definition().stack_max));
                        engine.resources.colony.zone_of_tile.insert(cell, 0);
                        engine
                            .resources
                            .colony
                            .item_ledger
                            .create(give, u64::from(n));
                        crate::runtime::jobs::items::put_items(
                            &mut engine.resources,
                            cell,
                            sim_core::colony::ItemSpec::raw(give, None),
                            u16::try_from(n).unwrap_or(u16::MAX),
                        );
                        left -= n;
                    }
                    engine.resources.colony.neighbours.caravans.push(
                        sim_core::colony::neighbours::Caravan {
                            id: 1,
                            neighbour: 0,
                            goods: vec![sim_core::colony::neighbours::Goods {
                                kind: barter.take[0].0,
                                count: 1,
                                quality: 30,
                            }],
                            pos: tile,
                            path: Vec::new(),
                            state: sim_core::colony::neighbours::VisitState::Waiting { since: 0 },
                            day: 0,
                            spot: None,
                            owed: Vec::new(),
                            trades: 0,
                        },
                    );
                }
                // CONTENT1: the need is felt in a season when wild flax is ripe.
                Action::Gather { .. } => {
                    let catalog = sim_core::colony::content::installed_or_bundled();
                    let species = catalog.plant_by_name("wild_flax").expect("wild flax");
                    let tile = hearth_tiles(&engine.resources)[0];
                    let at = (tile.0 + 3, tile.1);
                    engine.resources.current_tick = 9 * engine.resources.ticks_per_day;
                    engine.resources.food.plants.insert(
                        at,
                        sim_core::colony::food::PlantState {
                            species,
                            units_left: 4,
                            next_regrow_day: u32::MAX,
                        },
                    );
                    assert!(
                        crate::runtime::food::plants::harvestable(&engine.resources, at),
                        "ripe wild flax"
                    );
                }
                _ => {}
            }
            // FRAME1 F5: an era rule acts once its era is reached and the era's crafts are revealed.
            if let sim_core::colony::steward::Condition::EraReached(order) = rule.condition {
                engine.resources.colony.tech.current_era = (order, 2);
                let names: Vec<String> = sim_core::colony::knowledge::defs()
                    .eras
                    .eras
                    .iter()
                    .filter(|era| era.order <= order)
                    .flat_map(|era| era.reveals.iter().cloned())
                    .collect();
                for name in names {
                    crate::runtime::knowledge::discover::reveal(
                        &mut engine.world,
                        &mut engine.resources,
                        &name,
                    );
                }
            }
            if rule.condition == sim_core::colony::steward::Condition::WinterComing {
                // Day 9 lies in the authored winter preparation window (reserve_start_day 8).
                engine.resources.current_tick = 9 * engine.resources.ticks_per_day;
            }
            if rule.condition == sim_core::colony::steward::Condition::Cold {
                for &(_, entity) in &people {
                    engine
                        .world
                        .insert_one(entity, sim_core::components::Cold)
                        .expect("cold");
                }
            }
            let commands = plan(&engine.world, &engine.resources, rule);
            assert!(!commands.is_empty(), "positive rule {}", rule.id);
            match &rule.action {
                Action::Defence { .. } | Action::HoldForAlloy { .. } => continue,
                Action::Stockpile { .. } => {
                    for command in commands {
                        assert!(
                            crate::commands::apply_command(
                                &mut engine.world,
                                &mut engine.resources,
                                command
                            )
                            .accepted
                        );
                    }
                }
                Action::Wood { items, .. } => {
                    let kind = items[0];
                    let tile = hearth_tiles(&engine.resources)[0];
                    engine.resources.colony.ground_items.insert(
                        tile,
                        sim_core::colony::ItemStack::of(
                            sim_core::colony::ItemSpec::raw(kind, None),
                            1000,
                        ),
                    );
                }
                Action::House {
                    bed,
                    completion_role,
                    ..
                } => {
                    if *completion_role == Some(sim_core::rooms::RoomRole::Storehouse) {
                        for &(_, entity) in &people {
                            engine
                                .world
                                .insert_one(entity, Knowledge::default())
                                .expect("no construction practitioner");
                        }
                    } else {
                        engine.resources.colony.space_sites.insert((1, 1), *bed);
                    }
                }
                Action::Bills { .. } => {
                    for &(_, entity) in &people {
                        engine
                            .world
                            .insert_one(entity, Knowledge::default())
                            .expect("no production knowledge");
                    }
                }
                Action::Hunt { .. } => {
                    let tile = hearth_tiles(&engine.resources)[0];
                    let kind = sim_core::colony::ItemKind::role("legacy_food");
                    crate::runtime::food::items::create_ground(
                        &mut engine.resources,
                        tile,
                        sim_core::colony::ItemSpec::raw(kind, None),
                        1000,
                        0,
                        crate::runtime::food::items::FoodSource::Migration,
                    )
                    .expect("physical food reserve");
                }
                Action::FoodPlan(_) => {
                    engine.resources.food.plants.clear();
                    for &(_, entity) in &people {
                        engine
                            .world
                            .insert_one(entity, Knowledge::default())
                            .expect("no food production knowledge");
                    }
                    // Field zoning/storage are useful even before a practitioner exists.
                    // Accept those bounded plans, then require an actually settled negative.
                    for _ in 0..32 {
                        let pending = plan(&engine.world, &engine.resources, rule);
                        if pending.is_empty() {
                            break;
                        }
                        for command in pending {
                            assert!(
                                crate::commands::apply_command(
                                    &mut engine.world,
                                    &mut engine.resources,
                                    command
                                )
                                .accepted
                            );
                        }
                    }
                }
                Action::Teach => {
                    engine.resources.colony.tech.states[0].status = TechStatus::Stable;
                }
                Action::Migrants { .. } => engine.resources.colony.neighbours.waves.clear(),
                Action::Gather { .. } => {
                    for &(_, entity) in &people {
                        let _ = engine
                            .world
                            .remove_one::<sim_core::components::Cold>(entity);
                    }
                    if rule.condition == sim_core::colony::steward::Condition::WinterComing {
                        // Day 0: spring, outside the preparation window and winter.
                        engine.resources.current_tick = 0;
                    }
                }
                Action::Barter(_) => engine.resources.colony.neighbours.caravans.clear(),
                Action::Livestock => {
                    for &(_, entity) in &people {
                        engine
                            .world
                            .insert_one(entity, Knowledge::default())
                            .expect("no capture knowledge");
                    }
                }
            }
            assert!(
                plan(&engine.world, &engine.resources, rule).is_empty(),
                "negative rule {}",
                rule.id
            );
        }
    }
}

#[cfg(test)]
mod shared_home_tests {
    use super::*;
    // These regressions pin the retained variable-envelope geometry, not template choice.
    fn house(
        world: &World,
        res: &SimResources,
        hearth: Tile,
        action: &Action,
        reserve: bool,
    ) -> HousePlan {
        house_geometry(world, res, hearth, action, reserve, None, false)
    }
    fn plan(world: &World, res: &SimResources, rule: &Rule) -> Vec<Command> {
        if matches!(rule.action, Action::House { .. }) {
            house(world, res, hearth_tiles(res)[0], &rule.action, false).commands
        } else {
            super::plan(world, res, rule)
        }
    }

    #[test]
    fn compact_shared_geometry_waits_for_people_then_issues_ordinary_orders() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled content");
        for seed in [1, 6, 7] {
            let mut e = crate::worldgen::build_world_with(
                &crate::worldgen::WorldGenConfig::colony(seed),
                sim_core::rules::WorldRules::colony(seed),
            );
            // This fixture tests shared-home capacity and transient people on buildable ground.
            // Natural obstructions have separate physical-perimeter regressions.
            let hearth = hearth_tiles(&e.resources)[0];
            for y in
                hearth.1.saturating_sub(20)..=(hearth.1 + 20).min(e.resources.tile_grid.height - 1)
            {
                for x in hearth.0.saturating_sub(20)
                    ..=(hearth.0 + 20).min(e.resources.tile_grid.width - 1)
                {
                    let index = e.resources.tile_grid.idx(x, y);
                    e.resources.tile_grid.terrain_type[index] = sim_core::TerrainType::Plain;
                    e.resources.colony.nodes.remove(&(x, y));
                }
            }
            let rules = sim_core::colony::steward::rules().expect("rules");
            for c in plan(&e.world, &e.resources, &rules.rules[0]) {
                assert!(crate::commands::apply_command(&mut e.world, &mut e.resources, c).accepted);
            }
            // Completed harvest leaves fixed buildings in the controlled camp.
            e.resources.colony.trees.clear();
            e.resources.content_state.tree_materials.clear();
            let nav = crate::runtime::nav::build(&e.resources);
            e.resources.nav.install(nav);
            let hearth = hearth_tiles(&e.resources)[0];
            for (_, p) in e.world.query::<&mut Position>().iter() {
                p.x = hearth.0;
                p.y = hearth.1;
            }
            let start = std::time::Instant::now();
            let ready = house(
                &e.world,
                &e.resources,
                hearth,
                &rules.rules[2].action,
                false,
            );
            println!(
                "D26 planner seed={seed} elapsed_us={}",
                start.elapsed().as_micros()
            );
            let walls: Vec<_> = ready
                .commands
                .iter()
                .filter_map(|c| match c {
                    Command::PlaceBlueprint { kind, x, y } if kind.is_wall() => Some((*x, *y)),
                    _ => None,
                })
                .collect();
            let x0 = walls.iter().map(|t| t.0).min().expect("wall");
            let x1 = walls.iter().map(|t| t.0).max().expect("wall");
            let y0 = walls.iter().map(|t| t.1).min().expect("wall");
            let y1 = walls.iter().map(|t| t.1).max().expect("wall");
            let Action::House {
                bed,
                door,
                max_beds,
                service_cells,
                ..
            } = rules.rules[2].action
            else {
                panic!("house rule")
            };
            let required = (e.world.query::<&Agent>().iter().count() as u32).min(max_beds);
            let planned_beds = ready
                .commands
                .iter()
                .filter(|command| {
                    matches!(command,
                Command::PlaceBlueprint { kind, .. } if *kind == bed)
                })
                .count();
            assert_eq!(
                planned_beds, required as usize,
                "all people get beds seed={seed}"
            );
            let usable = (y0 + 1..y1)
                .flat_map(|y| (x0 + 1..x1).map(move |x| (x, y)))
                .filter(|tile| {
                    !e.resources.colony.zone_of_tile.contains_key(tile)
                        && crate::commands::check_space_after_tree_clear(
                            &e.resources,
                            &BTreeSet::new(),
                            bed,
                            *tile,
                            false,
                        )
                        .is_ok()
                })
                .count();
            assert!(
                usable >= planned_beds + service_cells as usize,
                "preserve usable service capacity seed={seed}"
            );
            let boundary: BTreeSet<_> = ready
                .commands
                .iter()
                .filter_map(|command| match command {
                    Command::PlaceBlueprint { kind, x, y } if kind.is_wall() || *kind == door => {
                        Some((*x, *y))
                    }
                    _ => None,
                })
                .collect();
            for tile in (x0 + 1..x1)
                .flat_map(|x| [(x, y0), (x, y1)])
                .chain((y0 + 1..y1).flat_map(|y| [(x0, y), (x1, y)]))
            {
                assert!(
                    boundary.contains(&tile)
                        || e.resources.tile_grid.wall_material
                            [e.resources.tile_grid.idx(tile.0, tile.1)]
                        .is_some(),
                    "physical perimeter seed={seed} tile={tile:?}"
                );
            }
            assert!(e
                .resources
                .colony
                .zone_of_tile
                .keys()
                .chain(std::iter::once(&hearth))
                .all(|&(x, y)| x > x0 && x < x1 && y > y0 && y < y1));
            let person = e
                .world
                .query::<&Position>()
                .iter()
                .next()
                .expect("person")
                .0;
            {
                let mut p = e.world.get::<&mut Position>(person).expect("position");
                p.x = walls[0].0;
                p.y = walls[0].1;
            }
            let wait = house(
                &e.world,
                &e.resources,
                hearth,
                &rules.rules[2].action,
                false,
            );
            assert!(wait.commands.is_empty(), "wait for transient person");
            assert_eq!(wait.reserved, ready.reserved);
            {
                let mut p = e.world.get::<&mut Position>(person).expect("position");
                p.x = hearth.0;
                p.y = hearth.1;
            }
            let cleared = house(
                &e.world,
                &e.resources,
                hearth,
                &rules.rules[2].action,
                false,
            );
            assert_eq!(cleared.reserved, ready.reserved);
            assert!(!cleared.commands.is_empty());
            for c in cleared.commands {
                assert!(crate::commands::apply_command(&mut e.world, &mut e.resources, c).accepted);
            }
        }
    }
    #[test]
    fn tree_preparation_waits_for_ordinary_harvest() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled content");
        let mut engine = crate::worldgen::build_world_with(
            &crate::worldgen::WorldGenConfig::colony(29),
            sim_core::rules::WorldRules::colony(29),
        );
        let rules = sim_core::colony::steward::rules().expect("rules");
        for command in plan(&engine.world, &engine.resources, &rules.rules[0]) {
            assert!(
                crate::commands::apply_command(&mut engine.world, &mut engine.resources, command)
                    .accepted
            );
        }
        // Isolate preparation from which naturally generated template currently ranks first.
        engine.resources.colony.trees.clear();
        engine.resources.content_state.tree_materials.clear();
        let hearth = hearth_tiles(&engine.resources)[0];
        // Preparation is independent of transient person clearance, covered separately above.
        for (_, position) in engine.world.query::<&mut Position>().iter() {
            position.x = hearth.0;
            position.y = hearth.1;
        }
        let clean = plan(&engine.world, &engine.resources, &rules.rules[2]);
        let tree_tile = clean
            .iter()
            .find_map(|command| match command {
                Command::PlaceBlueprint { x, y, .. } if distance((*x, *y), hearth) > 4 => {
                    Some((*x, *y))
                }
                _ => None,
            })
            .expect("template reaches outside protected camp");
        engine
            .resources
            .colony
            .trees
            .insert(tree_tile, sim_core::colony::Tree { logs: 3 });
        let preparation = plan(&engine.world, &engine.resources, &rules.rules[2]);
        let Some(Command::DesignateChopTiles { tiles }) = preparation.first() else {
            panic!("room preparation must be ordinary tree marks");
        };
        let tiles = tiles.clone();
        assert!(!tiles.is_empty());
        for command in preparation {
            assert!(
                crate::commands::apply_command(
                    &mut engine.world,
                    &mut engine.resources,
                    Command::Steward {
                        rule: rules.rules[2].id,
                        command: Box::new(command)
                    }
                )
                .accepted
            );
        }
        assert!(
            engine.resources.steward.cooldowns[&rules.rules[2].id] > engine.resources.current_tick
        );
        let reserved = house(
            &engine.world,
            &engine.resources,
            hearth,
            &rules.rules[2].action,
            true,
        )
        .reserved;
        assert!(
            !reserved.is_empty(),
            "prep cooldown keeps prospective house cells reserved"
        );
        let production = plan(&engine.world, &engine.resources, &rules.rules[3]);
        for command in production {
            if let Command::PlaceBlueprint { kind, x, y } = command {
                let (size, _, _) = kind.plan(&engine.resources.rules.colony.expect("colony"));
                assert!((y..y + size.1)
                    .all(|yy| (x..x + size.0).all(|xx| !reserved.contains(&(xx, yy)))));
                assert!(!reserved.contains(&sim_core::colony::workshop::work_tile_of((x, y), size)));
            }
        }
        assert!(
            plan(&engine.world, &engine.resources, &rules.rules[2]).is_empty(),
            "wait while designated trees still stand"
        );
        // Completed-harvest fixture: only the designated trees have disappeared.
        for tile in tiles {
            engine.resources.colony.trees.remove(&tile);
            engine.resources.content_state.forget_tree_material(tile);
            engine.resources.colony.designations.remove(&tile);
        }
        let house = plan(&engine.world, &engine.resources, &rules.rules[2]);
        assert!(!house.is_empty());
        for command in house {
            assert!(matches!(command, Command::PlaceBlueprint { .. }));
            assert!(
                crate::commands::apply_command(&mut engine.world, &mut engine.resources, command)
                    .accepted
            );
        }
    }
    #[test]
    fn shared_first_home_preserves_storage_and_workshop_outputs_are_usable() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("bundled content");
        let mut engine = crate::worldgen::build_world_with(
            &crate::worldgen::WorldGenConfig::colony(29),
            sim_core::rules::WorldRules::colony(29),
        );
        // Clear, level-ground fixture isolates enclosure preference from site availability.
        engine.resources.colony.trees.clear();
        engine.resources.content_state.tree_materials.clear();
        engine.resources.colony.nodes.clear();
        let hearth = hearth_tiles(&engine.resources)[0];
        for (_, position) in engine.world.query::<&mut Position>().iter() {
            position.x = hearth.0;
            position.y = hearth.1;
        }
        for terrain in &mut engine.resources.tile_grid.terrain_type {
            *terrain = sim_core::TerrainType::Plain;
        }
        let nav = crate::runtime::nav::build(&engine.resources);
        engine.resources.nav.install(nav);
        let rules = sim_core::colony::steward::rules().expect("rules");
        let stock = plan(&engine.world, &engine.resources, &rules.rules[0]);
        for cmd in stock {
            assert!(
                crate::commands::apply_command(&mut engine.world, &mut engine.resources, cmd)
                    .accepted
            );
        }
        let zones = engine.resources.colony.zones.clone();
        let house = plan(&engine.world, &engine.resources, &rules.rules[2]);
        assert!(!house.is_empty());
        let walls: Vec<_> = house
            .iter()
            .filter_map(|cmd| match cmd {
                Command::PlaceBlueprint { kind, x, y } if kind.is_wall() => Some((*x, *y)),
                _ => None,
            })
            .collect();
        let x0 = walls.iter().map(|t| t.0).min().expect("wall");
        let x1 = walls.iter().map(|t| t.0).max().expect("wall");
        let y0 = walls.iter().map(|t| t.1).min().expect("wall");
        let y1 = walls.iter().map(|t| t.1).max().expect("wall");
        assert!(
            engine
                .resources
                .colony
                .zone_of_tile
                .keys()
                .any(|&(x, y)| x > x0 && x < x1 && y > y0 && y < y1),
            "existing storage is enclosed: bounds={x0},{y0}..{x1},{y1}, stock={:?}, hearth={:?}",
            engine
                .resources
                .colony
                .zone_of_tile
                .keys()
                .collect::<Vec<_>>(),
            hearth_tiles(&engine.resources)
        );
        for cmd in house {
            assert!(
                crate::commands::apply_command(&mut engine.world, &mut engine.resources, cmd)
                    .accepted
            );
        }
        assert_eq!(
            zones, engine.resources.colony.zones,
            "no relocation or cancellation"
        );
        let production = plan(&engine.world, &engine.resources, &rules.rules[3]);
        let (&kind, x, y) = production
            .iter()
            .find_map(|cmd| match cmd {
                Command::PlaceBlueprint { kind, x, y } => Some((kind, *x, *y)),
                _ => None,
            })
            .expect("workshop");
        let (size, _, _) = kind.plan(&engine.resources.rules.colony.expect("colony"));
        let work = sim_core::colony::workshop::work_tile_of((x, y), size);
        let hearth = hearth_tiles(&engine.resources)[0];
        assert!(
            engine.resources.colony.zone_of_tile.contains_key(&work)
                || distance(work, hearth) <= crate::runtime::jobs::hearth::HEARTH_PILE_REACH
        );
    }
}

#[cfg(test)]
#[path = "bills_optimization_tests.rs"]
mod bills_optimization_tests;

// Optional planner-only telemetry; no clock/counter affects returned commands.
struct BillsSample {
    tick: u64,
    start: std::time::Instant,
    last: std::time::Instant,
    phase: usize,
    times: [u64; 6],
    attempts: usize,
    candidates: usize,
    visited: usize,
    checks: usize,
}
struct BillsProfile(Option<BillsSample>);
impl BillsProfile {
    fn new(tick: u64) -> Self {
        if std::env::var("WORLDSIM_MUX2_PROFILE").as_deref() != Ok("1") {
            return Self(None);
        }
        let now = std::time::Instant::now();
        Self(Some(BillsSample {
            tick,
            start: now,
            last: now,
            phase: 0,
            times: [0; 6],
            attempts: 0,
            candidates: 0,
            visited: 0,
            checks: 0,
        }))
    }
    fn phase(&mut self, next: usize) {
        if let Some(sample) = self.0.as_mut() {
            sample.close();
            sample.phase = next.min(sample.times.len() - 1);
        }
    }
    fn attempt(&mut self) {
        if let Some(sample) = self.0.as_mut() {
            sample.attempts += 1;
        }
    }
    fn candidates(&mut self, count: usize) {
        if let Some(sample) = self.0.as_mut() {
            sample.candidates += count;
        }
    }
    fn visit(&mut self) {
        if let Some(sample) = self.0.as_mut() {
            sample.visited += 1;
        }
    }
    fn check(&mut self) {
        if let Some(sample) = self.0.as_mut() {
            sample.checks += 1;
        }
    }
}
impl BillsSample {
    fn close(&mut self) {
        let now = std::time::Instant::now();
        self.times[self.phase] = self.times[self.phase].saturating_add(
            u64::try_from(now.duration_since(self.last).as_nanos()).unwrap_or(u64::MAX),
        );
        self.last = now;
    }
}
impl Drop for BillsProfile {
    fn drop(&mut self) {
        let Some(sample) = self.0.as_mut() else {
            return;
        };
        sample.close();
        let total =
            u64::try_from(sample.last.duration_since(sample.start).as_nanos()).unwrap_or(u64::MAX);
        eprintln!(
            "MUX2_BILLS_PROFILE {{\"tick\":{},\"total_ns\":{},\"other_ns\":{},\"inputs_ns\":{},\"reserve_ns\":{},\"generation_ns\":{},\"ranking_ns\":{},\"search_ns\":{},\"attempts\":{},\"candidates\":{},\"visited\":{},\"blueprint_checks\":{}}}",
            sample.tick,
            total,
            sample.times[0],
            sample.times[1],
            sample.times[2],
            sample.times[3],
            sample.times[4],
            sample.times[5],
            sample.attempts,
            sample.candidates,
            sample.visited,
            sample.checks
        );
    }
}

#[cfg(test)]
#[path = "fuel_bill_tests.rs"]
mod fuel_bill_tests;

#[cfg(test)]
fn fund_template_fixture(engine: &mut sim_engine::SimEngine) {
    let people: Vec<_> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, _)| entity)
        .collect();
    for entity in people {
        let mut known = Knowledge::default();
        for node in &knowledge::defs().nodes {
            known.set(node.id, 1000, knowledge::Source::Seeded, 0);
        }
        engine
            .world
            .insert_one(entity, known)
            .expect("fixture knowledge");
    }
    let tile = hearth_tiles(&engine.resources)[0];
    engine.resources.colony.ground_items.insert(
        tile,
        sim_core::colony::ItemStack::of(
            sim_core::colony::ItemSpec::raw(sim_core::colony::ItemKind::Log, None),
            50,
        ),
    );
}

#[cfg(test)]
fn physical_template_commands(commands: &[Command]) -> Vec<Command> {
    let catalog = sim_core::colony::content::installed_or_bundled();
    commands
        .iter()
        .flat_map(|command| match command {
            Command::BuildTemplate {
                id,
                anchor,
                rotation,
                station,
            } => catalog
                .building_templates()
                .get(id)
                .expect("planned template")
                .expand(catalog, station.as_deref(), *rotation)
                .expect("planned pieces")
                .into_iter()
                .map(|piece| Command::PlaceBlueprint {
                    kind: piece.kind,
                    x: anchor.0 + piece.offset.0,
                    y: anchor.1 + piece.offset.1,
                })
                .collect(),
            command => vec![command.clone()],
        })
        .collect()
}
