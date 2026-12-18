//! Player order ownership, assignment caps and terminal expedition cleanup.
//! Counts are derived from real jobs each assignment pass, never parallel saved state.
use hecs::World;
use sim_core::colony::building_site::{BuildingStatus, PiecePhase};
use sim_core::colony::chieftain::{OrderKind, ReturnCondition};
use sim_core::colony::{CancelReason, Carry, Designation, ItemKind, Job, JobKind};
use sim_core::components::Agent;
use sim_engine::SimResources;
use std::collections::BTreeMap;

/// The newest order owning this physical job, including material delivery and clearing.
/// Re-designated targets belong to their new command, not older retained metadata.
pub fn order_for(res: &SimResources, kind: JobKind) -> Option<u64> {
    res.chieftain.orders.iter().rev().find_map(|(&id, order)| {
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
fn stock(world: &World, res: &SimResources, resource: ItemKind) -> u64 {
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

pub(super) fn retire_zones(world: &mut World, res: &mut SimResources) {
    let ended: Vec<_> = res.chieftain.orders.iter().filter_map(|(&id, order)| {
        let OrderKind::WorkZone { resource, until, return_when, .. } = order.kind else { return None; };
        (res.current_tick >= until || matches!(return_when, ReturnCondition::StockReached(n) if stock(world, res, resource) >= u64::from(n))).then_some(id)
    }).collect();
    if ended.is_empty() {
        return;
    }
    let mut workers: Vec<_> = world
        .query::<(&Agent, &Job)>()
        .iter()
        .filter(|(_, (_, job))| order_for(res, job.kind).is_some_and(|id| ended.contains(&id)))
        .map(|(entity, (agent, _))| (agent.id, entity))
        .collect();
    workers.sort_unstable_by_key(|row| row.0);
    for (_, entity) in workers {
        super::cancel::cancel(world, res, entity, CancelReason::Command);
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
