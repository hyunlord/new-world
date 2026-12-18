//! Pending physical expedition returns reuse ordinary idle movement and navigation.
//! Survival and existing commitments keep their own movement; work waits for arrival.
use hecs::{Entity, World};
use sim_core::colony::chieftain::OrderReturn;
use sim_core::components::{Agent, BuildingKind, Position};
use sim_engine::SimResources;

/// Whether an expedition worker still owes a physical trip back to camp.
pub fn pending(world: &World, entity: Entity) -> bool {
    world.get::<&OrderReturn>(entity).is_ok()
}

pub(super) fn begin(world: &mut World, res: &SimResources, entity: Entity) {
    let Some((id, from)) = world
        .get::<&Agent>(entity)
        .ok()
        .map(|a| a.id)
        .zip(world.get::<&Position>(entity).ok().map(|p| (p.x, p.y)))
    else {
        return;
    };
    let region = res.nav.region_of(from);
    let mut homes: Vec<_> = res
        .settlements
        .values()
        .filter(|s| s.member_agents.contains(&id))
        .map(|s| (0, s.settlement_id, s.formation_tile))
        .collect();
    homes.extend(
        super::hearth::hearth_tiles(res)
            .into_iter()
            .map(|tile| (1, 0, tile)),
    );
    // The ordinary hearth helper selects only the first building when no
    // settlement exists. An isolated first hearth must not hide a safe camp.
    homes.extend(
        res.building_kinds
            .iter()
            .filter(|(_, kind)| **kind == BuildingKind::Hearth)
            .map(|(&tile, _)| (1, 0, tile)),
    );
    homes.sort_unstable_by_key(|&(rank, settlement, tile)| {
        (
            rank,
            from.0.abs_diff(tile.0).max(from.1.abs_diff(tile.1)),
            tile.1,
            tile.0,
            settlement,
        )
    });
    let Some((_, _, home)) = homes
        .into_iter()
        .find(|&(_, _, tile)| res.nav.reaches(region, tile))
    else {
        return;
    };
    if !res.nav.arrived(from, home) {
        let _ = world.insert_one(entity, OrderReturn { home });
    }
}

pub(super) fn refresh(world: &mut World, res: &mut SimResources) {
    let mut finished: Vec<_> = world
        .query::<(&Agent, &Position, &OrderReturn)>()
        .iter()
        .filter_map(|(entity, (agent, pos, returning))| {
            let from = (pos.x, pos.y);
            let arrived = res.nav.arrived(from, returning.home);
            (arrived || !res.nav.reaches(res.nav.region_of(from), returning.home))
                .then_some((agent.id, entity, arrived))
        })
        .collect();
    finished.sort_unstable_by_key(|row| row.0);
    for (_, entity, arrived) in finished {
        let _ = world.remove_one::<OrderReturn>(entity);
        if !arrived {
            // Reuse stable home selection without touching survival targets or
            // other commitments. No reachable home still releases the hold.
            begin(world, res, entity);
        }
    }
}
