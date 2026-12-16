//! BedAssignmentSystem: assigns live settlement members to beds in owned shelters (and M1 huts), at 20:00 or when the shelters change.
//!
//! Priority: 145 · Interval: 1 tick · Gate: `WorldRules.agent.night_rest` and (`WorldRules.society.shelter_planning` or `WorldRules.colony`)
//! Reads: `Agent`, `Kin`, `Child`, `BodyHealth` (households); `SimResources.building_owner`, `building_kinds`, `settlements`, `rules.society.family`, `rules.colony`
//! Writes: `SimResources.bed_of`, CONTENT1 `colony.sleep_spots` (camp spots of people without a bed, `daylife.ron` `camp_sleep`); HOUSE1 `colony.buildings.housing` via `housing::reconcile`
//! Events: HOUSE1 `HouseholdFormed`, `HouseOwnershipChanged` (colony, through `housing::reconcile`)
//!
//! M3 (ADR 0023, colony with built space): every finished bedroll
//! (`colony.beds`) is a one-person bed owned by the settlement whose formation
//! tile is nearest (Chebyshev, ties by id). Beds are offered in rank order —
//! bedrolls in a roofed bedroom first, then huts, then other bedrolls — and a
//! bed the settlement cannot walk to from its formation tile (a room without a
//! door) is never assigned.
//!
//! Stable assignments of live settlement members to owned shelter beds.
use hecs::World;
use sim_core::components::{Agent, AgentId, BuildingKind, SettlementId};
use sim_engine::{RuntimeSystem, SimResources};
use std::collections::{BTreeMap, BTreeSet};

/// Sleepers `tile` holds: a shelter `residents_per_shelter`, a hut `hut_beds` (M1), a bedroll one (M3).
pub(crate) fn bed_capacity(resources: &SimResources, tile: &(u32, u32)) -> usize {
    match resources.building_kinds.get(tile) {
        Some(BuildingKind::Shelter) => resources
            .rules
            .society
            .shelter_planning
            .map_or(0, |rule| rule.residents_per_shelter)
            as usize,
        Some(BuildingKind::Hut) => {
            resources.rules.colony.map_or(0, |colony| colony.hut_beds) as usize
        }
        _ if resources.colony.beds.contains_key(tile) => 1,
        _ => 0,
    }
}

/// Reassigns beds at 20:00 or when the set of owned shelters changes.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct BedAssignmentSystem {
    /// The offered beds at the last assignment: `(owner, rank, y, x)`.
    last_shelters: Vec<(SettlementId, u32, u32, u32)>,
}
impl RuntimeSystem for BedAssignmentSystem {
    fn name(&self) -> &str {
        "BedAssignmentSystem"
    }
    fn priority(&self) -> u32 {
        145
    }
    fn tick_interval(&self) -> u64 {
        1
    }
    fn save_state(&self) -> Result<Vec<u8>, String> {
        crate::save::encode(self)
    }
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        *self = crate::save::decode(bytes)?;
        Ok(())
    }
    fn tick(&mut self, world: &mut World, resources: &mut SimResources) {
        if resources.rules.agent.night_rest.is_none() {
            return;
        }
        let planning = resources.rules.society.shelter_planning;
        // M1: a hut sleeps `hut_beds`; a shelter `residents_per_shelter`.
        let hut_beds = resources.rules.colony.map(|colony| colony.hut_beds);
        if planning.is_none() && hut_beds.is_none() {
            return;
        }
        let capacity_of =
            |resources: &SimResources, tile: &(u32, u32)| bed_capacity(resources, tile);
        let space = resources
            .rules
            .colony
            .is_some_and(|rule| rule.space.is_some());
        // M3: a bed the owner cannot walk to from its formation tile is not offered.
        let reachable = |sid: SettlementId, bed: (u32, u32)| {
            !space
                || resources
                    .settlements
                    .get(&sid)
                    .is_some_and(|s| resources.nav.reachable(s.formation_tile, bed))
        };
        let hut_rank = u32::from(space);
        let mut shelters: Vec<(SettlementId, u32, u32, u32)> = resources
            .building_owner
            .iter()
            .filter(|(p, _)| {
                matches!(
                    resources.building_kinds.get(p),
                    Some(BuildingKind::Shelter | BuildingKind::Hut)
                )
            })
            .filter(|(p, sid)| reachable(**sid, **p))
            .map(|(&(x, y), &sid)| (sid, hut_rank, y, x))
            .collect();
        if space {
            let mut ids: Vec<SettlementId> = resources.settlements.keys().copied().collect();
            ids.sort_unstable();
            for &bed in resources.colony.beds.keys() {
                let owner = ids.iter().copied().min_by_key(|sid| {
                    resources.settlements.get(sid).map_or(u32::MAX, |s| {
                        let f = s.formation_tile;
                        f.0.abs_diff(bed.0).max(f.1.abs_diff(bed.1))
                    })
                });
                let Some(sid) = owner.filter(|sid| reachable(*sid, bed)) else {
                    continue;
                };
                let bedroom = crate::runtime::rooms::roofed_as(
                    resources,
                    bed,
                    sim_core::rooms::RoomRole::Bedroom,
                );
                shelters.push((sid, if bedroom { 0 } else { 2 }, bed.1, bed.0));
            }
        }
        shelters.sort();
        // v5 M1b: 20:00 on the clock, at any day length.
        let evening = resources.ticks_per_day != 0
            && resources.day_tick(resources.current_tick) == resources.tick_of_minute(1200);
        if !evening && shelters == self.last_shelters {
            return;
        }
        // HOUSE1: households and ownership move at this boundary (20:00 or a shelter change).
        crate::runtime::housing::reconcile(world, resources);
        let all_beds: Vec<(u32, u32)> = shelters.iter().map(|&(_, _, y, x)| (x, y)).collect();
        let claims = crate::runtime::housing::bed_claims(resources, &all_beds);
        let live: BTreeSet<_> = world
            .query::<&Agent>()
            .iter()
            .map(|(_, agent)| agent.id)
            .collect();
        let mut assigned = BTreeMap::new();
        let mut settlements: Vec<_> = resources.settlements.iter().collect();
        settlements.sort_by_key(|&(&sid, _)| sid);
        for (&sid, settlement) in settlements {
            let mut beds: Vec<_> = shelters
                .iter()
                .filter(|&&(owner, _, _, _)| owner == sid)
                .map(|&(_, _, y, x)| (x, y))
                .collect();
            let mut members: Vec<_> = settlement
                .member_agents
                .iter()
                .copied()
                .filter(|id| live.contains(id) && !assigned.contains_key(id))
                .collect();
            members.sort();
            let mut spare = BTreeMap::new();
            if let Some(claims) = &claims {
                // HOUSE1 rule 4: an owned house's beds go first to its household (and houseless
                // sub-households), in rank order; everyone else uses the open beds as before.
                let local: BTreeSet<_> = members.iter().copied().collect();
                for (owner, sleepers) in &claims.sleepers {
                    let mut slots = beds
                        .iter()
                        .filter(|bed| claims.owner_of.get(*bed) == Some(owner))
                        .flat_map(|bed| std::iter::repeat_n(*bed, capacity_of(resources, bed)));
                    for id in sleepers.iter().filter(|id| local.contains(*id)) {
                        if assigned.contains_key(id) {
                            continue;
                        }
                        let Some(bed) = slots.next() else {
                            break;
                        };
                        assigned.insert(*id, bed);
                    }
                }
                // D-HOUSE1-1: slots the owners leave empty lodge whoever has no open bed (after
                // the open beds), so nobody sleeps outdoors beside an empty owned bed.
                for bed in beds.iter().filter(|bed| claims.owner_of.contains_key(*bed)) {
                    let used = assigned.values().filter(|taken| *taken == bed).count();
                    let left = capacity_of(resources, bed).saturating_sub(used);
                    if left > 0 {
                        spare.insert(*bed, left);
                    }
                }
                beds.retain(|bed| !claims.owner_of.contains_key(bed));
                beds.extend(spare.keys().copied());
                members.retain(|id| !assigned.contains_key(id));
            }
            let capacities: Vec<usize> = beds
                .iter()
                .map(|bed| {
                    spare
                        .get(bed)
                        .copied()
                        .unwrap_or_else(|| capacity_of(resources, bed))
                })
                .collect();
            if resources.rules.society.family.is_some() {
                if capacities.iter().all(|&c| c == 0) {
                    continue;
                }
                let groups = super::households::households(world, &members.into_iter().collect());
                let (mut shelter, mut used) = (0, 0);
                for group in groups {
                    let capacity = capacities.get(shelter).copied().unwrap_or(0);
                    if used > 0 && group.len() > capacity.saturating_sub(used) {
                        shelter += 1;
                        used = 0;
                    }
                    for id in group {
                        let Some(&bed) = beds.get(shelter) else {
                            break;
                        };
                        assigned.insert(id, bed);
                        used += 1;
                        if used >= capacities.get(shelter).copied().unwrap_or(0) {
                            shelter += 1;
                            used = 0;
                        }
                    }
                }
                continue;
            }
            let mut slots = beds
                .iter()
                .zip(&capacities)
                .flat_map(|(bed, &capacity)| std::iter::repeat_n(*bed, capacity));
            for id in members {
                let Some(bed) = slots.next() else {
                    break;
                };
                assigned.insert(id, bed);
            }
        }
        if resources.rules.colony.is_some() && resources.bed_of != assigned {
            // HOUSE1: residents moved; the house snapshot's cache key follows.
            let housing = &mut resources.colony.buildings.housing;
            housing.revision = housing.revision.wrapping_add(1);
        }
        resources.bed_of = assigned;
        assign_camp_spots(resources, &live);
        self.last_shelters = shelters;
    }
}

/// CONTENT1 (D-CONTENT1-15): where person `id` goes to sleep: its bed, else its own camp spot.
pub fn sleep_place(res: &SimResources, id: AgentId) -> Option<(u32, u32)> {
    res.bed_of
        .get(&id)
        .or_else(|| res.colony.sleep_spots.get(&id))
        .copied()
}

/// Whether person `id` may lie down to sleep on `tile`: a sleep tile that is its bed (or any sleep tile
/// for a person without a bed, and any sleep tile outside night rest), or its own camp spot.
pub fn sleeps_here(res: &SimResources, id: AgentId, tile: (u32, u32)) -> bool {
    let night_rest = res.rules.agent.night_rest.is_some();
    let bed = res.bed_of.get(&id);
    (res.sleep_tiles.get(&tile).is_some_and(|n| *n > 0)
        && (!night_rest || bed.is_none_or(|b| *b == tile)))
        || (night_rest && bed.is_none() && res.colony.sleep_spots.get(&id) == Some(&tile))
}

/// The camp spot tiles around `hearth` in offer order: each Chebyshev ring `first_ring..=last_ring`,
/// walked clockwise from its top-left corner, every `spacing`-th tile first, then the gaps.
pub fn camp_spot_order(
    hearth: (u32, u32),
    rule: &sim_core::rules::daylife::CampSleepRule,
) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let spacing = rule.spacing.max(1) as usize;
    for r in rule.first_ring.max(1)..=rule.last_ring {
        let r = i64::from(r);
        let mut ring = Vec::new();
        for dx in -r..=r {
            ring.push((dx, -r));
        }
        for dy in -r + 1..=r {
            ring.push((r, dy));
        }
        for dx in (-r..r).rev() {
            ring.push((dx, r));
        }
        for dy in (-r + 1..r).rev() {
            ring.push((-r, dy));
        }
        let tiles: Vec<(u32, u32)> = ring
            .into_iter()
            .filter_map(|(dx, dy)| {
                let x = u32::try_from(i64::from(hearth.0) + dx).ok()?;
                let y = u32::try_from(i64::from(hearth.1) + dy).ok()?;
                Some((x, y))
            })
            .collect();
        for pass in 0..spacing {
            out.extend(tiles.iter().skip(pass).step_by(spacing).copied());
        }
    }
    out
}

/// CONTENT1 (D-CONTENT1-15, gate step 39): every live settlement member without a bed gets its own camp
/// spot (one person per tile) around its settlement's hearth, from `daylife.ron` `camp_sleep`. A person
/// keeps its spot while the tile stays usable; the others take the first free spot in offer order (by id).
fn assign_camp_spots(resources: &mut SimResources, live: &BTreeSet<AgentId>) {
    let rule = sim_core::rules::DaylifeRule::get().and_then(|d| d.camp_sleep);
    let (Some(rule), true, true) = (
        rule,
        resources.rules.colony.is_some(),
        resources.rules.agent.night_rest.is_some(),
    ) else {
        resources.colony.sleep_spots.clear();
        return;
    };
    let old = std::mem::take(&mut resources.colony.sleep_spots);
    let mut taken: BTreeSet<(u32, u32)> = resources.bed_of.values().copied().collect();
    taken.extend(resources.colony.beds.keys().copied());
    let mut spots = BTreeMap::new();
    let mut settlements: Vec<_> = resources.settlements.iter().collect();
    settlements.sort_by_key(|&(&sid, _)| sid);
    for (_, settlement) in settlements {
        let hearth = settlement.formation_tile;
        let (w, h) = (resources.tile_grid.width, resources.tile_grid.height);
        let usable = |t: &(u32, u32)| {
            t.0 < w
                && t.1 < h
                && resources.nav.passable(*t)
                && resources.nav.reachable(hearth, *t)
                && !resources.building_kinds.contains_key(t)
        };
        let order: Vec<(u32, u32)> = camp_spot_order(hearth, &rule)
            .into_iter()
            .filter(|t| usable(t))
            .collect();
        let mut members: Vec<AgentId> = settlement
            .member_agents
            .iter()
            .copied()
            .filter(|id| live.contains(id) && !resources.bed_of.contains_key(id))
            .collect();
        members.sort_unstable();
        members.dedup();
        for id in &members {
            if let Some(prev) = old
                .get(id)
                .filter(|t| order.contains(t) && !taken.contains(t))
            {
                spots.insert(*id, *prev);
                taken.insert(*prev);
            }
        }
        for id in &members {
            if spots.contains_key(id) {
                continue;
            }
            if let Some(tile) = order.iter().find(|t| !taken.contains(t)) {
                spots.insert(*id, *tile);
                taken.insert(*tile);
            }
        }
    }
    resources.colony.sleep_spots = spots;
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{
        components::Settlement,
        rules::{NightRestRule, WorldRules},
        MaterialRegistry,
    };
    fn fixture() -> (World, SimResources) {
        let mut world = World::new();
        let mut r = SimResources::new(32, 32, MaterialRegistry::new());
        r.rules = WorldRules::baseline(0);
        r.rules.agent.night_rest = Some(NightRestRule {
            start_minute: 1260,
            end_minute: 360,
            fatigue_threshold: 0.0,
            recovery_per_tick: 0.12,
            wake_preempt: 75.0,
        });
        r.rules
            .society
            .shelter_planning
            .as_mut()
            .expect("planning")
            .residents_per_shelter = 2;
        let mut settlement = Settlement::new_with_id(1, 0);
        for id in [4, 1, 3, 0, 2] {
            world.spawn((Agent { id },));
            settlement.add_member_agent(id);
        }
        settlement.add_member_agent(99);
        r.settlements.insert(1, settlement);
        for p in [(2, 5), (8, 4)] {
            r.building_owner.insert(p, 1);
            r.building_kinds.insert(p, BuildingKind::Shelter);
        }
        (world, r)
    }
    #[test]
    fn assigns_sorted_live_members_with_per_shelter_capacity() {
        let (mut world, mut r) = fixture();
        let mut system = BedAssignmentSystem::default();
        assert_eq!((system.priority(), system.tick_interval()), (145, 1));
        system.tick(&mut world, &mut r);
        assert_eq!(
            r.bed_of,
            BTreeMap::from([(0, (8, 4)), (1, (8, 4)), (2, (2, 5)), (3, (2, 5))])
        );
        assert!(!r.bed_of.contains_key(&4));
        assert!(!r.bed_of.contains_key(&99));
    }
    #[test]
    fn recomputes_on_shelter_change_and_at_twenty_hundred() {
        let (mut world, mut r) = fixture();
        let mut system = BedAssignmentSystem::default();
        system.tick(&mut world, &mut r);
        r.bed_of.clear();
        r.current_tick = 1;
        system.tick(&mut world, &mut r);
        assert!(r.bed_of.is_empty());
        r.rules.clock_offset_ticks = 480;
        r.current_tick = 720;
        system.tick(&mut world, &mut r);
        assert_eq!(r.bed_of.len(), 4);
        r.current_tick += 1;
        r.building_owner.remove(&(8, 4));
        system.tick(&mut world, &mut r);
        assert_eq!(r.bed_of, BTreeMap::from([(0, (2, 5)), (1, (2, 5))]));
    }
    #[test]
    fn disabled_rules_leave_assignments_untouched() {
        let (mut world, mut r) = fixture();
        r.rules.agent.night_rest = None;
        r.bed_of.insert(88, (1, 1));
        BedAssignmentSystem::default().tick(&mut world, &mut r);
        assert_eq!(r.bed_of, BTreeMap::from([(88, (1, 1))]));
    }
}

#[cfg(test)]
mod camp_spot_tests {
    use sim_core::rules::daylife::CampSleepRule;

    /// D-CONTENT1-15 step 39: camp spots are distinct tiles on rings 2..=4 around the hearth, and the
    /// first spots offered on a ring are at least two tiles apart (spacing 2).
    #[test]
    fn camp_spots_are_distinct_tiles_spread_around_the_hearth() {
        let rule = CampSleepRule {
            first_ring: 2,
            last_ring: 4,
            spacing: 2,
        };
        let order = super::camp_spot_order((20, 20), &rule);
        assert_eq!(order.len(), 16 + 24 + 32);
        let unique: std::collections::BTreeSet<_> = order.iter().collect();
        assert_eq!(unique.len(), order.len());
        let ring = |t: &(u32, u32)| t.0.abs_diff(20).max(t.1.abs_diff(20));
        assert!(order.iter().all(|t| (2..=4).contains(&ring(t))));
        let first: Vec<_> = order.iter().take(8).collect();
        for (i, a) in first.iter().enumerate() {
            for b in &first[i + 1..] {
                assert!(a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) >= 2, "{a:?} {b:?}");
            }
        }
        // Near the map corner the ring is clipped, never wrapped.
        assert!(super::camp_spot_order((1, 1), &rule)
            .iter()
            .all(|t| t.0 <= 5 && t.1 <= 5));
    }
}
