//! Player order ownership, assignment caps and terminal expedition cleanup.
//! Counts come from real jobs; actual expedition participants persist until retirement.
use hecs::{Entity, World};
use sim_core::colony::building_site::{BuildingStatus, PiecePhase};
use sim_core::colony::chieftain::{OrderExpedition, OrderKind, ReturnCondition};
use sim_core::colony::{CancelReason, Carry, Designation, ItemKind, Job, JobKind};
use sim_core::components::{Agent, AgentState};
use sim_core::spatial::ChunkIndex;
use sim_engine::SimResources;
use std::collections::BTreeMap;

/// The newest order owning this physical job, including material delivery and clearing.
/// Re-designated targets belong to their new command, not older retained metadata.
pub fn order_for(res: &SimResources, kind: JobKind) -> Option<u64> {
    res.chieftain
        .orders
        .iter()
        .rev()
        .find_map(|(&id, order)| {
            let matches = match &order.kind {
                OrderKind::Build { site, .. } => {
                    let tile = match kind {
                        JobKind::Build { site } | JobKind::Deliver { site, .. } => Some(site),
                        JobKind::Clear { from, .. } => Some(from),
                        _ => None,
                    };
                    tile.is_some_and(|tile| {
                        res.colony.buildings.sites.get(site).is_some_and(|site| {
                            site.status == BuildingStatus::Building
                                && site.pieces.iter().any(|piece| {
                                    piece.phase == PiecePhase::Active && piece.centre() == tile
                                })
                        })
                    })
                }
                OrderKind::WorkZone {
                    resource, tiles, ..
                } => {
                    let tile = match kind {
                        JobKind::Chop { tree } if *resource == ItemKind::role("tree_output") => {
                            Some(tree)
                        }
                        JobKind::Quarry { node }
                        | JobKind::DigClay { node }
                        | JobKind::Mine { node }
                            if res
                                .colony
                                .nodes
                                .get(&node)
                                .is_some_and(|n| n.kind.yields() == *resource) =>
                        {
                            Some(node)
                        }
                        JobKind::Harvest { plant }
                            if res.food.plants.get(&plant).is_some_and(|p| {
                                sim_core::colony::content::installed_or_bundled()
                                    .plant(p.species)
                                    .is_some_and(|def| def.yield_item == *resource)
                            }) =>
                        {
                            Some(plant)
                        }
                        _ => None,
                    };
                    tile.is_some_and(|tile| tiles.contains(&tile))
                }
                OrderKind::FoodStock { .. } => false,
            };
            matches.then_some(id)
        })
        .or_else(|| {
            // A zone explicitly owns its targets even if the broad food target is newer.
            // Undesignated plants remain available to personal hunger acquisition.
            let JobKind::Harvest { plant } = kind else {
                return None;
            };
            if res.colony.designations.get(&plant) != Some(&Designation::Harvest)
                || !edible_harvest(res, kind)
            {
                return None;
            }
            food_order(res).map(|(id, _, _)| id)
        })
}

pub(super) fn food_order(res: &SimResources) -> Option<(u64, u8, u8)> {
    res.chieftain
        .orders
        .iter()
        .rev()
        .find_map(|(&id, order)| match order.kind {
            OrderKind::FoodStock { days, min_workers } => Some((id, days, min_workers)),
            _ => None,
        })
}

pub(super) fn edible_harvest(res: &SimResources, kind: JobKind) -> bool {
    let JobKind::Harvest { plant } = kind else {
        return false;
    };
    res.food
        .plants
        .get(&plant)
        .and_then(|plant| sim_core::colony::content::installed_or_bundled().plant(plant.species))
        .and_then(|plant| plant.yield_item.definition().food.as_ref())
        .is_some_and(|food| food.raw_edible)
}

/// Refresh only derived designation demand; the logged standing order is its authority.
/// No extra command log or worker state is introduced.
pub(super) fn prepare_food(
    world: &mut World,
    res: &mut SimResources,
    available: &[(u32, u32)],
) -> (bool, usize) {
    let Some((order, days, minimum)) = food_order(res) else {
        return (false, 0);
    };
    let radius = res.rules.colony.map_or(0, |rule| rule.job_scan_radius);
    let mut open = ChunkIndex::from_entries(
        res.colony
            .designations
            .iter()
            .filter(|(tile, designation)| {
                **designation == Designation::Harvest
                    && order_for(res, JobKind::Harvest { plant: **tile }) == Some(order)
                    && super::harvest::target_exists(res, **tile)
                    && !res
                        .colony
                        .reservations
                        .contains_key(&sim_core::colony::ReserveKey::Plant(**tile))
            })
            .map(|(&tile, _)| (tile, ())),
    );
    // Match at most one local mark per available worker. A cluster reachable
    // by one worker cannot hide a second group's missing local food offers.
    let mut uncovered = Vec::new();
    for &pos in available {
        let region = res.nav.region_of(pos);
        let nearest = open.nearest_where(pos, radius, |tile, _| res.nav.reaches(region, tile));
        if let Some((tile, ())) = nearest {
            open.remove(tile, ());
        } else {
            uncovered.push(pos);
        }
    }
    let Some((short, candidates)) =
        crate::runtime::steward::food::stock_target_harvest(world, res, days, uncovered.len())
    else {
        return (false, 0);
    };
    if !short {
        return (false, 0);
    }
    let mut candidates = ChunkIndex::from_entries(candidates.into_iter().map(|tile| (tile, ())));
    let mut selected = Vec::new();
    for pos in uncovered {
        let region = res.nav.region_of(pos);
        if let Some((tile, ())) =
            candidates.nearest_where(pos, radius, |tile, _| res.nav.reaches(region, tile))
        {
            candidates.remove(tile, ());
            selected.push(tile);
        }
    }
    for (x, y) in selected {
        crate::commands::apply_command(
            world,
            res,
            sim_core::colony::Command::DesignateHarvest {
                x0: x,
                y0: y,
                x1: x,
                y1: y,
            },
        );
    }
    (true, usize::from(minimum))
}

pub(super) fn counts(world: &World, res: &SimResources) -> BTreeMap<u64, usize> {
    let mut counts = BTreeMap::new();
    if res.chieftain.orders.is_empty() {
        return counts;
    }
    for (_, job) in world.query::<&Job>().iter() {
        if let Some(id) = order_for(res, job.kind) {
            *counts.entry(id).or_default() += 1;
        }
    }
    counts
}

/// Remember a real assignment, never a merely accepted or petitioned offer.
pub(super) fn assigned(world: &mut World, res: &SimResources, entity: Entity, kind: JobKind) {
    let Some(order) = order_for(res, kind).filter(|id| {
        res.chieftain
            .orders
            .get(id)
            .is_some_and(|order| matches!(order.kind, OrderKind::WorkZone { .. }))
    }) else {
        return;
    };
    if let Ok(mut expedition) = world.get::<&mut OrderExpedition>(entity) {
        expedition.orders.insert(order);
        return;
    }
    let _ = world.insert_one(
        entity,
        OrderExpedition {
            orders: [order].into_iter().collect(),
        },
    );
}

pub(super) fn has_room(res: &SimResources, counts: &BTreeMap<u64, usize>, kind: JobKind) -> bool {
    let Some(id) = order_for(res, kind) else {
        return true;
    };
    let cap = match res.chieftain.orders.get(&id).map(|order| &order.kind) {
        Some(OrderKind::Build { max_workers, .. }) => *max_workers,
        Some(OrderKind::WorkZone { workers, .. }) => *workers,
        _ => return true,
    };
    counts.get(&id).copied().unwrap_or(0) < usize::from(cap)
}

pub(super) fn build_priority(res: &SimResources, kind: JobKind) -> u8 {
    order_for(res, kind)
        .and_then(|id| res.chieftain.orders.get(&id))
        .and_then(|order| match order.kind {
            OrderKind::Build { priority, .. } => Some(priority),
            _ => None,
        })
        .unwrap_or(4)
}

// Count only physically present items, never promised craft outputs.
pub(super) fn stock(world: &World, res: &SimResources, resource: ItemKind) -> u64 {
    res.colony.ground_total(resource)
        + world
            .query::<&Carry>()
            .iter()
            .filter(|(_, c)| c.kind == resource)
            .map(|(_, c)| u64::from(c.count))
            .sum::<u64>()
        + res
            .colony
            .workshops
            .values()
            .flat_map(|shop| shop.shelf.iter())
            .chain(res.food.pots.values().flat_map(|pot| pot.contents.iter()))
            .filter(|s| s.kind == resource)
            .map(|s| u64::from(s.count))
            .sum::<u64>()
}

/// One terminal predicate for retirement and command-time remedy eligibility.
/// Stock is physical inventory, including carried goods, shelves and pots.
pub(super) fn zone_ended(world: &World, res: &SimResources, kind: &OrderKind) -> bool {
    let OrderKind::WorkZone {
        resource,
        until,
        return_when,
        ..
    } = *kind
    else {
        return false;
    };
    res.current_tick >= until
        || matches!(return_when, ReturnCondition::StockReached(n) if stock(world, res, resource) >= u64::from(n))
}

pub(super) fn retire_zones(world: &mut World, res: &mut SimResources) {
    let ended: Vec<_> = res
        .chieftain
        .orders
        .iter()
        .filter_map(|(&id, order)| zone_ended(world, res, &order.kind).then_some(id))
        .collect();
    if ended.is_empty() {
        return;
    }
    crate::runtime::nav::ensure(res);
    let mut workers: Vec<_> = world
        .query::<(&Agent, Option<&Job>, Option<&OrderExpedition>)>()
        .iter()
        .filter_map(|(entity, (agent, job, expedition))| {
            let ended_job = job
                .copied()
                .filter(|job| order_for(res, job.kind).is_some_and(|id| ended.contains(&id)));
            let participated = expedition
                .is_some_and(|expedition| expedition.orders.iter().any(|id| ended.contains(id)));
            (ended_job.is_some() || participated).then_some((agent.id, entity, ended_job))
        })
        .collect();
    workers.sort_unstable_by_key(|row| row.0);
    for (_, entity, job) in workers {
        if let Some(job) = job {
            // Survival may already have interrupted this job. An unrelated newer
            // job is a separate commitment and must keep its state and resources.
            let owns_state = world.get::<&AgentState>(entity).is_ok_and(|state| {
                *state == super::execute::expected_state(job.kind, job.stage, false)
            });
            if owns_state {
                super::cancel::cancel(world, res, entity, CancelReason::Command);
            } else {
                super::cancel::release_job(world, res, entity, CancelReason::Command);
            }
        }
        let empty = world
            .get::<&mut OrderExpedition>(entity)
            .is_ok_and(|mut expedition| {
                expedition.orders.retain(|id| !ended.contains(id));
                expedition.orders.is_empty()
            });
        if empty {
            let _ = world.remove_one::<OrderExpedition>(entity);
        }
        super::order_return::begin(world, res, entity);
    }
    for id in ended {
        let owned: Vec<_> = res
            .chieftain
            .orders
            .get(&id)
            .into_iter()
            .flat_map(|order| match &order.kind {
                OrderKind::WorkZone { tiles, .. } => tiles.as_slice(),
                _ => &[],
            })
            .copied()
            .filter(|&tile| {
                let kind = match res.colony.designations.get(&tile) {
                    Some(Designation::Chop) => JobKind::Chop { tree: tile },
                    Some(Designation::Quarry) => JobKind::Quarry { node: tile },
                    Some(Designation::ClayPit) => JobKind::DigClay { node: tile },
                    Some(Designation::Harvest) => JobKind::Harvest { plant: tile },
                    _ => return false,
                };
                order_for(res, kind) == Some(id)
            })
            .collect();
        for tile in owned {
            res.colony.designations.remove(&tile);
        }
        res.chieftain.orders.remove(&id);
        res.chieftain.decisions.retain(|(order, _), _| *order != id);
    }
    res.colony.touch(false);
}
