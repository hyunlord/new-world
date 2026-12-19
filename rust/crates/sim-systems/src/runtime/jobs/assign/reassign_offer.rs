//! Shared designation readiness and read-only concrete replacement offers.
use super::*;
use sim_core::colony::Designation;

/// The ordinary designation gate; chopping deliberately needs no practitioner bit.
pub(super) fn designation_known(designation: Designation, practice: KnowledgeMask) -> bool {
    designation == Designation::Chop || gates().designation(designation) & !practice == 0
}

fn designation_pick(designation: Designation, tile: (u32, u32)) -> Option<(Pick, WorkType)> {
    let (kind, work, item) = match designation {
        Designation::Chop => (
            JobKind::Chop { tree: tile },
            WorkType::Chop,
            ItemKind::role("default_placeholder"),
        ),
        Designation::Quarry => (
            JobKind::Quarry { node: tile },
            WorkType::Quarry,
            ItemKind::role("default_placeholder"),
        ),
        Designation::ClayPit => (
            JobKind::DigClay { node: tile },
            WorkType::Mine,
            ItemKind::role("clay_output"),
        ),
        Designation::Mine => (
            JobKind::Mine { node: tile },
            WorkType::Mine,
            ItemKind::role("default_placeholder"),
        ),
        Designation::Harvest => (
            JobKind::Harvest { plant: tile },
            WorkType::Haul,
            ItemKind::role("default_placeholder"),
        ),
        _ => return None,
    };
    Some(((kind, 0, item), work))
}

/// Prepared live targets keyed by their newest resource-matching expedition.
pub type WorkZoneTargets = BTreeMap<u64, Vec<((u32, u32), Designation)>>;

/// Live designation targets grouped by their newest resource-matching expedition.
/// Build once per projection, avoiding repeated linear tile-membership searches per resident.
pub fn work_zone_targets(res: &SimResources) -> WorkZoneTargets {
    use sim_core::colony::chieftain::OrderKind;
    let mut owners = BTreeMap::new();
    for (&id, order) in &res.chieftain.orders {
        let OrderKind::WorkZone {
            resource, tiles, ..
        } = &order.kind
        else {
            continue;
        };
        for &tile in tiles {
            let Some(&designation) = res.colony.designations.get(&tile) else {
                continue;
            };
            let Some(((kind, _, _), _)) = designation_pick(designation, tile) else {
                continue;
            };
            if !replacement_target_exists(res, kind) {
                continue;
            }
            let output = match kind {
                JobKind::Chop { .. } => Some(ItemKind::role("tree_output")),
                JobKind::Quarry { node } | JobKind::DigClay { node } | JobKind::Mine { node } => {
                    res.colony.nodes.get(&node).map(|n| n.kind.yields())
                }
                JobKind::Harvest { plant } => res
                    .food
                    .plants
                    .get(&plant)
                    .and_then(|p| {
                        sim_core::colony::content::installed_or_bundled().plant(p.species)
                    })
                    .map(|p| p.yield_item),
                _ => None,
            };
            if output == Some(*resource) {
                owners.insert(tile, (id, designation));
            }
        }
    }
    let mut targets = WorkZoneTargets::new();
    for (tile, (id, designation)) in owners {
        targets.entry(id).or_default().push((tile, designation));
    }
    targets
}

/// Known pre-assignment blockers for every live target of one expedition.
/// A feasible alternative suppresses the explanation even if temporarily reserved,
/// capped, outside the scan radius or disabled by work priorities. No will is evaluated.
pub fn work_zone_prefilter(
    world: &World,
    res: &SimResources,
    entity: Entity,
    order: u64,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
    targets: &[((u32, u32), Designation)],
) -> Option<&'static str> {
    use sim_core::colony::chieftain::OrderKind;
    let agent = world.get::<&Agent>(entity).ok()?.id;
    if res.chieftain.decisions.contains_key(&(order, agent))
        || !super::super::order_rest::active(world, res, order)
        || !available_for_work(world, res, entity, food)
        || super::super::order_reassign::exempt(world, entity, order)
        || super::super::order_reassign::pending(world, agent).is_some()
        || world
            .get::<&sim_core::colony::people::Drafted>(entity)
            .is_ok()
        || world
            .get::<&sim_core::colony::people::Fleeing>(entity)
            .is_ok()
        || world
            .get::<&sim_core::components::BodyHealth>(entity)
            .is_ok_and(|h| h.hp <= 0.0)
    {
        return None;
    }
    let OrderKind::WorkZone { .. } = &res.chieftain.orders.get(&order)?.kind else {
        return None;
    };
    let pos = world.get::<&Position>(entity).ok().map(|p| (p.x, p.y))?;
    let practice = if res.rules.colony?.knowledge.is_some() {
        world
            .get::<&Knowledge>(entity)
            .map_or(KnowledgeMask::ZERO, |k| k.work_mask())
    } else {
        KnowledgeMask::MAX
    };
    let region = res.nav.region_of(pos);
    let mut reason = None;
    for &(tile, designation) in targets {
        if !res.nav.reaches(region, tile) {
            reason = reason.or(Some("path"));
        } else if !designation_known(designation, practice) {
            reason = Some("knowledge");
        } else {
            return None;
        }
    }
    reason
}

pub(in crate::runtime::jobs) fn replacement_target_exists(
    res: &SimResources,
    kind: JobKind,
) -> bool {
    let tile = kind.source();
    match kind {
        JobKind::Chop { .. } => {
            res.colony.designations.get(&tile) == Some(&Designation::Chop)
                && res.colony.trees.contains_key(&tile)
        }
        JobKind::Quarry { .. } => {
            res.colony.designations.get(&tile) == Some(&Designation::Quarry)
                && res.colony.nodes.contains_key(&tile)
        }
        JobKind::DigClay { .. } => {
            res.colony.designations.get(&tile) == Some(&Designation::ClayPit)
                && res.colony.nodes.contains_key(&tile)
        }
        JobKind::Mine { .. } => {
            res.colony.designations.get(&tile) == Some(&Designation::Mine)
                && res
                    .ore
                    .deposits
                    .get(&tile)
                    .is_some_and(|d| d.revealed && d.remaining > 0)
        }
        JobKind::Harvest { .. } => {
            res.colony.designations.get(&tile) == Some(&Designation::Harvest)
                && crate::runtime::jobs::harvest::target_exists(res, tile)
        }
        _ => false,
    }
}

/// Same marked, live, reachable, unreserved target checks for normal and replacement picks.
pub(in crate::runtime::jobs) fn designated_target(
    res: &SimResources,
    kind: JobKind,
    region: u32,
) -> bool {
    let key = match kind {
        JobKind::Chop { tree } => ReserveKey::Tree(tree),
        JobKind::Quarry { node } | JobKind::DigClay { node } | JobKind::Mine { node } => {
            ReserveKey::Node(node)
        }
        JobKind::Harvest { plant } => ReserveKey::Plant(plant),
        _ => return false,
    };
    replacement_target_exists(res, kind)
        && res.nav.reaches(region, kind.source())
        && !res.colony.reservations.contains_key(&key)
}

/// Existing assignment availability, independent of a particular task or order.
pub(in crate::runtime::jobs) fn available_for_work(
    world: &World,
    res: &SimResources,
    entity: Entity,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) -> bool {
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    world.get::<&Job>(entity).is_err()
        && world.get::<&sim_core::colony::Carry>(entity).is_err()
        && world.get::<&PorterTrip>(entity).is_err()
        && (world.get::<&Child>(entity).is_err()
            || crate::runtime::agent::aging::apprentice(world, res, entity))
        && world.get::<&AgentState>(entity).is_ok_and(|s| {
            matches!(
                *s,
                AgentState::Idle
                    | AgentState::Seeking {
                        target: TargetKind::Activity
                    }
                    | AgentState::Consuming {
                        target: TargetKind::Activity
                    }
            )
        })
        && !in_combat(res, agent.id)
        && !needy(world, res, entity, food)
        && !crate::runtime::jobs::order_rest::pending(world, entity)
        && !crate::runtime::jobs::order_return::pending(world, entity)
        && !crate::runtime::mood::broken(world, res, entity)
}

pub(in crate::runtime::jobs) fn task_fetch(
    world: &World,
    res: &SimResources,
    entity: Entity,
    pos: (u32, u32),
    kind: JobKind,
) -> Option<(u32, u32)> {
    let economy = res.rules.colony?.economy?;
    match kind {
        JobKind::Chop { .. } => match world.get::<&Tool>(entity) {
            Ok(tool) => sim_core::colony::skills::axe_permille(
                tool.item.kind,
                sim_core::colony::quality_bucket(tool.item.quality),
            )
            .and_then(|held| best_axe(res, pos, economy.axe_reach, Some(held))),
            Err(_) => best_axe(res, pos, economy.axe_reach, None),
        },
        JobKind::Hunt { .. } => {
            let held = world.get::<&Tool>(entity).ok().map(|t| t.item.kind);
            crate::runtime::jobs::hunt::hunting_fetch(res, pos, economy.axe_reach, held)
        }
        _ => None,
    }
}

/// Exact target offer using the same live designation, skill gate and admission checks.
pub(in crate::runtime::jobs) fn replacement_offer(
    world: &World,
    res: &SimResources,
    entity: Entity,
    order: u64,
    tile: (u32, u32),
    counts: &BTreeMap<u64, usize>,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) -> Option<Pick> {
    if !available_for_work(world, res, entity, food)
        || world
            .get::<&sim_core::colony::people::Drafted>(entity)
            .is_ok()
        || world
            .get::<&sim_core::colony::people::Fleeing>(entity)
            .is_ok()
        || world
            .get::<&sim_core::components::BodyHealth>(entity)
            .is_ok_and(|h| h.hp <= 0.0)
    {
        return None;
    }
    let agent = world.get::<&Agent>(entity).ok()?.id;
    let pos = world.get::<&Position>(entity).ok().map(|p| (p.x, p.y))?;
    let rule = res.rules.colony?;
    if chebyshev(pos, tile) > rule.job_scan_radius {
        return None;
    }
    let designation = *res.colony.designations.get(&tile)?;
    let ((kind, _, item), work) = designation_pick(designation, tile)?;
    let priorities = world.get::<&WorkPriorities>(entity).map_or_else(
        |_| WorkPriorities::defaults(world.get::<&Elder>(entity).is_ok()),
        |p| *p,
    );
    let practice = if rule.knowledge.is_some() {
        world
            .get::<&Knowledge>(entity)
            .map_or(KnowledgeMask::ZERO, |k| k.work_mask())
    } else {
        KnowledgeMask::MAX
    };
    // Chop has no knowledge gate in the ordinary picker; keep that contract.
    if priorities.level(work) == 0
        || !designation_known(designation, practice)
        || crate::runtime::jobs::player_orders::order_for(res, kind) != Some(order)
        || !crate::runtime::jobs::player_orders::has_room(res, counts, kind)
        || !crate::runtime::jobs::order_reassign::permits(world, res, entity, kind)
        || !designated_target(res, kind, res.nav.region_of(pos))
        || res
            .colony
            .unreachable
            .get(&(agent, tile))
            .is_some_and(|until| *until > res.current_tick)
        || !admits(
            world,
            res,
            food,
            (entity, agent, pos),
            task_fetch(world, res, entity, pos, kind),
            tile,
            kind,
        )
    {
        return None;
    }
    if matches!(kind, JobKind::Harvest { .. }) {
        let job = crate::runtime::jobs::harvest::pick_permitted(
            res,
            &mut crate::runtime::jobs::harvest::HarvestIndex::default(),
            crate::runtime::jobs::harvest::HarvestQuery {
                practice,
                region: res.nav.region_of(pos),
                pos,
                radius: rule.job_scan_radius,
            },
            false,
            |p| p == tile,
        )?;
        Some((job.kind, job.amount, job.item))
    } else {
        Some((kind, 0, item))
    }
}
