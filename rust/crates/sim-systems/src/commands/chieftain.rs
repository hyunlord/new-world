//! Replayable chieftain commands reuse template placement and ordinary resource designations.
use hecs::World;
use sim_core::colony::building_site::BuildCause;
use sim_core::colony::chieftain::{OrderKind, ReturnCondition};
use sim_core::colony::{Command, CommandResult, ItemKind, NodeKind, RejectReason};
use sim_engine::SimResources;

pub(super) fn apply(
    world: &mut World,
    res: &mut SimResources,
    command: Command,
    tick: u64,
) -> CommandResult {
    if let Command::OrderReassign {
        order,
        agent,
        replacement,
    } = command
    {
        return crate::runtime::jobs::order_reassign::apply(world, res, order, agent, replacement);
    }
    if let Command::OrderEscorts { order, agent } = command {
        return crate::runtime::jobs::order_escorts::apply(world, res, order, agent);
    }
    if let Command::OrderExtraRation { order, agent } = command {
        return crate::runtime::jobs::order_ration::apply(world, res, order, agent);
    }
    if let Command::OrderRestFirst { order, agent } = command {
        return crate::runtime::jobs::order_rest::apply(world, res, order, agent);
    }
    if let Command::SetChieftainMode { enabled } = command {
        if res.chieftain.enabled == enabled {
            return CommandResult::rejected(RejectReason::Nothing);
        }
        res.chieftain.enabled = enabled;
        return CommandResult::ok(1);
    }
    if res.chieftain.next_order == u64::MAX {
        return CommandResult::rejected(RejectReason::Unknown);
    }
    let kind = match command {
        Command::OrderBuild {
            id,
            anchor,
            rotation,
            station,
            priority,
            max_workers,
        } => {
            let kind = OrderKind::Build {
                site: res.colony.buildings.next_site_id,
                priority,
                max_workers,
            };
            if !kind.valid() {
                return CommandResult::rejected(RejectReason::Unknown);
            }
            let result = crate::runtime::building_templates::commands::build_at(
                world,
                res,
                &id,
                anchor,
                rotation,
                station.as_deref(),
                BuildCause::Command,
                tick,
            );
            if !result.accepted {
                return result;
            }
            kind
        }
        Command::OrderFoodStock { days, min_workers } => {
            let kind = OrderKind::FoodStock { days, min_workers };
            if !kind.valid() {
                return CommandResult::rejected(RejectReason::Unknown);
            }
            // A standing target is replaced, not stacked with conflicting older targets.
            let old: Vec<_> = res
                .chieftain
                .orders
                .iter()
                .filter_map(|(id, order)| {
                    matches!(order.kind, OrderKind::FoodStock { .. }).then_some(*id)
                })
                .collect();
            for id in old {
                res.chieftain.orders.remove(&id);
                res.chieftain.decisions.retain(|(order, _), _| *order != id);
            }
            kind
        }
        Command::OrderWorkZone {
            resource,
            min,
            max,
            workers,
            days,
            return_when,
        } => {
            if !(1..=6).contains(&workers)
                || !(1..=4).contains(&days)
                || matches!(return_when, ReturnCondition::StockReached(0))
            {
                return CommandResult::rejected(RejectReason::Unknown);
            }
            let (min, max) = (
                (min.0.min(max.0), min.1.min(max.1)),
                (min.0.max(max.0), min.1.max(max.1)),
            );
            if max.0 >= res.tile_grid.width || max.1 >= res.tile_grid.height {
                return CommandResult::rejected(RejectReason::OutOfMap);
            }
            let Some(tiles) = super::rect_tiles(res, min.0, min.1, max.0, max.1) else {
                return CommandResult::rejected(RejectReason::OutOfMap);
            };
            let mut admitted = Vec::new();
            let mut unreachable = 0;
            for tile in tiles {
                if res.colony.designations.contains_key(&tile) {
                    continue;
                }
                let marks = if resource == ItemKind::role("tree_output")
                    && res.colony.trees.contains_key(&tile)
                {
                    super::designate(res, &[tile])
                } else if let Some(node) = res
                    .colony
                    .nodes
                    .get(&tile)
                    .copied()
                    .filter(|n| n.kind.yields() == resource && n.left > 0)
                {
                    if node.kind == NodeKind::ClayBank {
                        if res.rules.colony.and_then(|r| r.knowledge).is_none() {
                            continue;
                        }
                        super::designate_clay(res, &[tile])
                    } else {
                        super::designate_quarry(res, &[tile])
                    }
                } else if res.food.plants.get(&tile).is_some_and(|plant| {
                    sim_core::colony::content::installed_or_bundled()
                        .plant(plant.species)
                        .is_some_and(|def| def.yield_item == resource)
                }) {
                    super::designate_harvest(res, &[tile])
                } else {
                    continue;
                };
                unreachable += marks.1;
                if marks.0 > 0 {
                    admitted.push(tile);
                }
            }
            if admitted.is_empty() {
                return CommandResult::rejected(if unreachable > 0 {
                    RejectReason::Unreachable
                } else {
                    RejectReason::Nothing
                });
            }
            OrderKind::WorkZone {
                resource,
                min,
                max,
                tiles: admitted,
                workers,
                days,
                until: tick.saturating_add(
                    u64::from(days).saturating_mul(res.rules.calendar.ticks_per_day),
                ),
                return_when,
            }
        }
        _ => return CommandResult::rejected(RejectReason::Unknown),
    };
    match res.chieftain.record(kind, tick) {
        Some(_) => CommandResult::ok(1),
        None => CommandResult::rejected(RejectReason::Unknown),
    }
}
