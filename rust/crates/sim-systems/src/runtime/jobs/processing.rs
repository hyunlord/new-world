//! Passive nonfood production: one qualifying tick per JobExecuteSystem call.
//! Reads: workshop footprint, river terrain, authored recipe capacity, output space.
//! Writes: saved pending batches, physical ground outputs, craft ledger and losses.
//! Events: first woven output after committed placement; baseline is an empty no-op.
use sim_core::colony::content::PassiveProcessDef;
use sim_core::colony::cultivation::OriginShare;
use sim_core::colony::processing::{CraftWip, PassiveBatch};
use sim_core::colony::workshop::Recipe;
use sim_core::colony::{BillId, CancelReason, Job, JobKind, JobStage, Workshop, WorkshopId};
use sim_core::components::AgentId;
use sim_engine::SimResources;

/// Cardinal river contact beside a dry accessible processing footprint.
pub fn wet(res: &SimResources, tile: (u32, u32)) -> bool {
    if super::items::is_water(res, tile) || !crate::runtime::nav::passable(res, tile) {
        return false;
    }
    let (x, y) = tile;
    [
        x.checked_sub(1).map(|nx| (nx, y)),
        x.checked_add(1).map(|nx| (nx, y)),
        y.checked_sub(1).map(|ny| (x, ny)),
        y.checked_add(1).map(|ny| (x, ny)),
    ]
    .into_iter()
    .flatten()
    .any(|near| super::items::is_water(res, near))
}

/// Processing and ready-but-blocked output both retain their workshop slot.
pub fn pending_count(res: &SimResources, workshop: WorkshopId) -> usize {
    res.processing
        .pending
        .iter()
        .filter(|batch| batch.workshop == workshop)
        .count()
}

/// Whether `process` advances at a footprint whose top-left is `tile` (D-CONTENT1-7). Without
/// `water_reach` it needs cardinal river contact ([`wet`]); with it, a dug pit fills from any of
/// its `water_terrain` (standing or slow water) within `water_reach` tiles.
pub fn wet_for(res: &SimResources, tile: (u32, u32), process: &PassiveProcessDef) -> bool {
    if !process.requires_river {
        return true;
    }
    if process.water_reach == 0 {
        return wet(res, tile);
    }
    if super::items::is_water(res, tile) || !crate::runtime::nav::passable(res, tile) {
        return false;
    }
    let reach = u32::from(process.water_reach);
    let (x, y) = tile;
    (y.saturating_sub(reach)..=y.saturating_add(reach)).any(|ny| {
        (x.saturating_sub(reach)..=x.saturating_add(reach)).any(|nx| {
            super::items::terrain(res, (nx, ny))
                .is_some_and(|terrain| process.water_terrain.contains(&terrain))
        })
    })
}

/// Whether a pending batch's authored process (matched by output) advances at `tile`.
pub fn batch_wet(res: &SimResources, batch: &PassiveBatch, tile: (u32, u32)) -> bool {
    if !batch.requires_river {
        return true;
    }
    sim_core::colony::recipes()
        .iter()
        .filter_map(|recipe| {
            recipe
                .process
                .as_ref()
                .filter(|_| recipe.output == (batch.output.kind, batch.count))
        })
        .find(|process| process.requires_river)
        .map_or_else(|| wet(res, tile), |process| wet_for(res, tile, process))
}

/// Whether a new active craft can reserve one passive completion slot.
pub fn permitted(res: &SimResources, shop: &Workshop, recipe: &Recipe) -> bool {
    recipe.process.as_ref().is_none_or(|process| {
        pending_count(res, shop.id) < usize::from(process.capacity)
            && wet_for(res, shop.top_left, process)
            && crate::runtime::nav::passable(res, shop.work_tile())
    })
}

/// CONTENT1 (D-CONTENT1-7): whether a started craft of `bill` is parked at `workshop`.
pub fn parked(res: &SimResources, workshop: WorkshopId, bill: BillId) -> bool {
    res.processing
        .wip
        .iter()
        .any(|wip| wip.workshop == workshop && wip.bill == bill)
}

/// The bill of the first craft parked at `workshop`, if any.
pub fn parked_bill(res: &SimResources, workshop: WorkshopId) -> Option<BillId> {
    res.processing
        .wip
        .iter()
        .find(|wip| wip.workshop == workshop)
        .map(|wip| wip.bill)
}

/// A craft cancelled after it started keeps its consumed inputs at the workshop as work in
/// progress while its bill still exists, reserved for `owner` (D-CONTENT1-10); otherwise the
/// inputs are lost (`crafts_lost`).
pub fn park(
    res: &mut SimResources,
    job: &Job,
    origin: Option<OriginShare>,
    owner: AgentId,
    reason: CancelReason,
) {
    let (JobKind::Craft { workshop, bill, .. }, JobStage::Working { ticks_left }) =
        (job.kind, job.stage)
    else {
        return;
    };
    if res
        .colony
        .workshops
        .get(&workshop)
        .and_then(|shop| shop.bill(bill))
        .is_none()
    {
        res.colony.tallies.crafts_lost += 1;
        return;
    }
    res.processing.wip.push(CraftWip {
        workshop,
        bill,
        material: job.material,
        origin: origin.unwrap_or_default(),
        ticks_left: ticks_left.max(1),
        owner,
        parked_at: res.current_tick,
        reason,
        ordered: false,
    });
    res.colony.touch(false);
}

/// Why someone takes up a parked craft (D-CONTENT1-10); the chronicle value's low byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handover {
    /// Its crafter resumes their own interrupted work.
    Own = 0,
    /// (a) Its crafter is dead or gone.
    OwnerGone = 1,
    /// (b) Its crafter left it longer than the recipe's `reserve_hours`; the taker chose craft
    /// work through their own priorities.
    Reserve = 2,
    /// (c) The player handed it over (`order_handover`).
    Ordered = 3,
}

/// Whether `agent` may take up the craft parked for `bill` at `workshop`, and why. Personal
/// know-how is checked by the caller (assignment gates every craft by the person's practice).
pub fn may_resume(
    world: &hecs::World,
    res: &SimResources,
    workshop: WorkshopId,
    bill: BillId,
    agent: AgentId,
) -> Option<Handover> {
    let wip = res
        .processing
        .wip
        .iter()
        .find(|wip| wip.workshop == workshop && wip.bill == bill)?;
    if wip.owner == agent {
        return Some(if wip.ordered {
            Handover::Ordered
        } else {
            Handover::Own
        });
    }
    if wip.ordered {
        return None;
    }
    let owner_here = world
        .query::<&sim_core::components::Agent>()
        .iter()
        .any(|(_, person)| person.id == wip.owner);
    if !owner_here {
        return Some(Handover::OwnerGone);
    }
    let reserve = res
        .colony
        .workshops
        .get(&workshop)
        .and_then(|shop| shop.bill(bill))
        .and_then(|bill| bill.recipe.recipe())
        .map_or(24, |recipe| u64::from(recipe.wip.reserve_hours));
    let hour = (res.rules.calendar.ticks_per_day / 24).max(1);
    (res.current_tick >= wip.parked_at.saturating_add(reserve * hour)).then_some(Handover::Reserve)
}

/// PLAY0 hook (c): the player hands the craft parked for `bill` at `workshop` to `to`.
pub fn order_handover(
    res: &mut SimResources,
    workshop: WorkshopId,
    bill: BillId,
    to: AgentId,
) -> bool {
    let Some(wip) = res
        .processing
        .wip
        .iter_mut()
        .find(|wip| wip.workshop == workshop && wip.bill == bill)
    else {
        return false;
    };
    wip.owner = to;
    wip.ordered = true;
    res.colony.touch(false);
    true
}

/// Whether `agent` owns a parked craft at `workshop` (their own work comes first).
pub fn owns_parked(res: &SimResources, workshop: WorkshopId, agent: AgentId) -> bool {
    res.processing
        .wip
        .iter()
        .any(|wip| wip.workshop == workshop && wip.owner == agent)
}

/// Take the first craft parked for `bill` at `workshop` (its crafter resumes it).
pub fn resume(res: &mut SimResources, workshop: WorkshopId, bill: BillId) -> Option<CraftWip> {
    let index = res
        .processing
        .wip
        .iter()
        .position(|wip| wip.workshop == workshop && wip.bill == bill)?;
    Some(res.processing.wip.remove(index))
}

/// Advance pending crafts in saved insertion order, without offline elapsed credit.
pub fn advance(res: &mut SimResources) {
    // A parked craft whose workshop or bill is gone has lost its inputs.
    let before = res.processing.wip.len();
    let colony = &res.colony;
    res.processing.wip.retain(|wip| {
        colony
            .workshops
            .get(&wip.workshop)
            .and_then(|shop| shop.bill(wip.bill))
            .is_some()
    });
    res.colony.tallies.crafts_lost += (before - res.processing.wip.len()) as u64;
    let mut index = 0;
    while index < res.processing.pending.len() {
        let batch = res.processing.pending[index].clone();
        let Some(shop) = res.colony.workshops.get(&batch.workshop) else {
            res.colony.tallies.crafts_lost += 1;
            res.processing.pending.remove(index);
            continue;
        };
        if batch.remaining_ticks > 0 {
            if !batch_wet(res, &batch, shop.top_left) {
                index += 1;
                continue;
            }
            res.processing.pending[index].remaining_ticks -= 1;
            if res.processing.pending[index].remaining_ticks > 0 {
                index += 1;
                continue;
            }
        }
        if !super::items::try_put_items(res, batch.tile, batch.output, batch.count) {
            index += 1;
            continue;
        }
        res.colony
            .item_ledger
            .craft_end(&[(batch.output.kind, batch.count)]);
        super::craft::note_woven_output(res, batch.output.kind, batch.count, None);
        res.processing.pending.remove(index);
    }
}
