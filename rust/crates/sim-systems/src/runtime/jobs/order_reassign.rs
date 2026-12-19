//! Recorded work-zone replacement intent, shared task feasibility and ordinary assignment.
use hecs::{Entity, World};
use sim_core::colony::chieftain::{OrderKind, OrderReassignment, ReplacementIntent};
use sim_core::colony::obedience::{Band, Inputs, Model};
use sim_core::colony::{CommandResult, Job, JobKind, RejectReason};
use sim_core::components::{Agent, AgentId, Position};
use sim_engine::SimResources;
use std::collections::BTreeMap;

/// A concrete eligible alternate for the same physical work-zone target.
#[derive(Clone, Copy, Debug)]
pub struct ReplacementPreview {
    /// Stable resident identity selected by score, then the lower identity.
    pub replacement: AgentId,
    /// Live inputs for the concrete target; admission uses the same constructor.
    pub inputs: Inputs,
    pub(crate) kind: JobKind,
}

fn residents(world: &World) -> BTreeMap<AgentId, Entity> {
    world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect()
}

/// The named alternate retained on the source person after their actual job begins.
pub fn replacement_for(world: &World, order: u64, source: AgentId) -> Option<AgentId> {
    let entity = residents(world).get(&source).copied()?;
    replacement_entity(world, entity, order)
}

fn replacement_entity(world: &World, entity: Entity, order: u64) -> Option<AgentId> {
    world
        .get::<&OrderReassignment>(entity)
        .ok()?
        .orders
        .get(&order)
        .map(|r| r.agent)
}

/// Whether the source has already been excused from this specific order.
pub(super) fn exempt(world: &World, entity: Entity, order: u64) -> bool {
    replacement_entity(world, entity, order).is_some()
}

/// Pending command belonging to an alternate; commands prevent concurrent requests.
pub(super) fn pending(world: &World, agent: AgentId) -> Option<(u64, JobKind)> {
    world
        .query::<&OrderReassignment>()
        .iter()
        .flat_map(|(_, r)| {
            r.orders
                .iter()
                .filter_map(|(&order, r)| {
                    (r.pending && r.agent == agent).then_some((order, r.kind))
                })
                .collect::<Vec<_>>()
        })
        .min_by_key(|(order, _)| *order)
}

/// Per-person order filter, also used during indexed normal target selection.
pub(super) fn permits(world: &World, res: &SimResources, entity: Entity, kind: JobKind) -> bool {
    super::player_orders::order_for(res, kind).is_none_or(|order| !exempt(world, entity, order))
}

/// Best live eligible alternate for one concrete target, without changing state.
pub fn preview(
    world: &World,
    res: &SimResources,
    order: u64,
    source: AgentId,
) -> Option<ReplacementPreview> {
    let held = res.chieftain.decisions.get(&(order, source))?;
    // A promised alternate cannot exempt itself while another source still waits
    // for this concrete task; otherwise the first intent can never be admitted.
    if held.evaluation().band == Band::Accept
        || pending(world, source).is_some()
        || !super::order_rest::active(world, res, order)
    {
        return None;
    }
    let people = residents(world);
    let entity = *people.get(&source)?;
    if exempt(world, entity, order)
        || world.get::<&Job>(entity).is_ok()
        || world
            .get::<&sim_core::components::BodyHealth>(entity)
            .is_ok_and(|h| h.hp <= 0.0)
    {
        return None;
    }
    let at = world.get::<&Position>(entity).ok().map(|p| (p.x, p.y))?;
    let OrderKind::WorkZone { tiles, .. } = &res.chieftain.orders.get(&order)?.kind else {
        return None;
    };
    let model = Model::authored().ok()?;
    let mut food = crate::runtime::food::choice::FoodChoiceIndex::default();
    food.refresh(res);
    let counts = super::player_orders::counts(world, res);
    let mut index = sim_core::spatial::ChunkIndex::new();
    for &tile in tiles {
        index.insert(tile, ());
    }
    // Every score below describes one actual target, never an unrelated safer task.
    let promised: std::collections::BTreeSet<_> = world
        .query::<&OrderReassignment>()
        .iter()
        .flat_map(|(_, r)| {
            r.orders
                .values()
                .filter(|r| r.pending)
                .map(|r| r.kind.source())
                .collect::<Vec<_>>()
        })
        .collect();
    let target = index
        .nearest_where(at, u32::MAX, |tile, _| {
            !promised.contains(&tile)
                && people.iter().any(|(&id, &e)| {
                    id != source
                        && pending(world, id).is_none()
                        && super::assign::replacement_offer(
                            world, res, e, order, tile, &counts, &food,
                        )
                        .is_some()
                })
        })?
        .0;
    people
        .iter()
        .filter_map(|(&id, &e)| {
            if id == source || pending(world, id).is_some() {
                return None;
            }
            let (kind, _, _) =
                super::assign::replacement_offer(world, res, e, order, target, &counts, &food)?;
            let inputs =
                super::obedience::task_inputs(world, res, &model, e, order, kind, target).ok()?;
            let score = model.evaluate(inputs).ok()?.score;
            (score > held.evaluation().score).then_some((score, id, inputs, kind))
        })
        .max_by_key(|(score, id, _, _)| (*score, std::cmp::Reverse(*id)))
        .map(|(_, replacement, inputs, kind)| ReplacementPreview {
            replacement,
            inputs,
            kind,
        })
}

/// Revalidate the exact resident shown in the preview; never silently change identity.
pub fn available(
    world: &World,
    res: &SimResources,
    order: u64,
    source: AgentId,
    replacement: AgentId,
) -> bool {
    preview(world, res, order, source).is_some_and(|p| p.replacement == replacement)
}

pub(crate) fn apply(
    world: &mut World,
    res: &mut SimResources,
    order: u64,
    source: AgentId,
    replacement: AgentId,
) -> CommandResult {
    let Some(offer) = preview(world, res, order, source).filter(|p| p.replacement == replacement)
    else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    let Some(entity) = residents(world).get(&source).copied() else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    let mut state = world
        .get::<&OrderReassignment>(entity)
        .map_or_else(|_| OrderReassignment::default(), |s| (*s).clone());
    state.orders.insert(
        order,
        ReplacementIntent {
            agent: replacement,
            kind: offer.kind,
            pending: true,
        },
    );
    if world.insert_one(entity, state).is_err() {
        return CommandResult::rejected(RejectReason::Nothing);
    }
    // This command starts a new concrete assignment, not a continuation of an old offer.
    res.chieftain.decisions.remove(&(order, replacement));
    CommandResult::ok(1)
}

/// Clear only the pending part when ordinary assignment commits the promised job.
pub(super) fn assigned(world: &mut World, res: &SimResources, agent: AgentId, kind: JobKind) {
    let Some(order) = super::player_orders::order_for(res, kind) else {
        return;
    };
    for (_, state) in world.query::<&mut OrderReassignment>().iter() {
        if let Some(intent) = state.orders.get_mut(&order) {
            if intent.agent == agent && intent.kind == kind {
                intent.pending = false;
            }
        }
    }
}

/// Terminal orders/targets/dead alternates release stale intent without touching other jobs.
pub(super) fn refresh(world: &mut World, res: &SimResources) {
    let people = residents(world);
    let mut changes: Vec<_> = world
        .query::<(&Agent, &OrderReassignment)>()
        .iter()
        .map(|(e, (a, state))| (a.id, e, state.clone()))
        .collect();
    changes.sort_unstable_by_key(|r| r.0);
    for (_, entity, mut state) in changes {
        state.orders.retain(|order, intent| {
            if !super::order_rest::active(world, res, *order) {
                return false;
            }
            if intent.pending {
                intent.pending = people.get(&intent.agent).is_some_and(|&e| {
                    !world
                        .get::<&sim_core::components::BodyHealth>(e)
                        .is_ok_and(|h| h.hp <= 0.0)
                }) && super::assign::replacement_target_exists(res, intent.kind)
                    && super::player_orders::order_for(res, intent.kind) == Some(*order);
            }
            true
        });
        if state.orders.is_empty() {
            let _ = world.remove_one::<OrderReassignment>(entity);
        } else if let Ok(mut current) = world.get::<&mut OrderReassignment>(entity) {
            *current = state;
        }
    }
}
