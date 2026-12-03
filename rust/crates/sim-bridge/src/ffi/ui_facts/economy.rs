//! Authoritative settlement accounting for bulk UI reads.

use sim_engine::SimResources;
use sim_systems::runtime::settlement::{firewood, food_economy};

/// One settlement's stock and needs, sorted by settlement id.
#[derive(Clone, Debug, PartialEq)]
pub struct SettlementFact {
    /// Stable settlement identity.
    pub id: u32,
    /// Formation anchor for camera jumps.
    pub tile: (u32, u32),
    /// Settlement food plus live members' carried food.
    pub food: u64,
    /// Authoritative food consumption per configured day.
    pub food_need: f64,
    /// Settlement wood plus live members' carried wood.
    pub wood: u64,
    /// Authoritative target including seasonal preparation.
    pub wood_target: f64,
    /// Winter daily burn before unknown upcoming severity.
    pub winter_wood_need: f64,
    /// PLAY0d (D-PLAY0-44 item 3): an open unclaimed order or a site whose missing input lies free on the ground.
    pub work_waiting: bool,
}

pub(super) fn collect(world: &hecs::World, res: &SimResources) -> Vec<SettlementFact> {
    let work_waiting = open_unclaimed_order(world, res) || site_input_free(world, res);
    let mut rows: Vec<_> = res
        .settlements
        .iter()
        .map(|(&id, s)| SettlementFact {
            id,
            tile: s.formation_tile,
            food: food_economy::stock_in_hand(world, res, id),
            food_need: food_economy::members_need_per_day(world, res, id),
            wood: firewood::wood_in_hand(world, res, id),
            wood_target: firewood::wood_target(res).unwrap_or(0.0),
            winter_wood_need: res
                .rules
                .society
                .firewood
                .map_or(0.0, |r| firewood::burn_per_day(&r, 3)),
            work_waiting,
        })
        .collect();
    rows.sort_by_key(|r| r.id);
    rows
}

/// A chop/quarry/mine mark or a ripe harvest mark that no job targets yet.
/// shortcut: dig, clay pit and deconstruct marks are not counted; add them if idle alerts miss that work.
fn open_unclaimed_order(world: &hecs::World, res: &SimResources) -> bool {
    use sim_core::colony::{Designation, Job, JobKind};
    let mut taken = std::collections::BTreeSet::new();
    for (_, job) in world.query::<&Job>().iter() {
        match job.kind {
            JobKind::Chop { tree: t }
            | JobKind::Quarry { node: t }
            | JobKind::Mine { node: t }
            | JobKind::Harvest { plant: t } => {
                taken.insert(t);
            }
            _ => {}
        }
    }
    res.colony.designations.iter().any(|(&tile, mark)| {
        !taken.contains(&tile)
            && match mark {
                Designation::Chop | Designation::Quarry | Designation::Mine => true,
                Designation::Harvest => sim_systems::runtime::food::plants::harvestable(res, tile),
                _ => false,
            }
    })
}

/// A site still missing an item kind that lies unreserved on the ground.
fn site_input_free(world: &hecs::World, res: &SimResources) -> bool {
    use sim_core::colony::{MaterialNeeds, ReserveKey};
    let free: std::collections::BTreeSet<_> = res
        .colony
        .ground_items
        .iter()
        .filter(|(tile, stack)| {
            stack.count > 0
                && !res
                    .colony
                    .reservations
                    .contains_key(&ReserveKey::Stack(**tile))
        })
        .map(|(_, stack)| stack.kind)
        .collect();
    world.query::<&MaterialNeeds>().iter().any(|(_, needs)| {
        needs
            .used()
            .any(|n| n.needed > n.delivered && free.contains(&n.kind))
    })
}
