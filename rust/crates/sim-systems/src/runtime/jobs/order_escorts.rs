//! Real armed defenders rendezvous at an expedition task using existing draft movement/combat.
//! Runs in DraftSystem before drafting actions; no risk credit before both defenders arrive.
use hecs::{Entity, World};
use sim_core::colony::chieftain::{OrderEscort, OrderKind};
use sim_core::colony::content::AnimalMechanic;
use sim_core::colony::obedience::{Band, Model, Term};
use sim_core::colony::people::{DraftOrder, Drafted, Fleeing};
use sim_core::colony::wildlife::{AnimalState, Fighter};
use sim_core::colony::{CommandResult, Job, RejectReason};
use sim_core::components::{Agent, AgentId, AgentState, Child, Position};
use sim_engine::SimResources;
use std::collections::BTreeMap;
use std::sync::OnceLock;

type EscortOffer = ([(AgentId, Entity); 2], (u32, u32));
type EscortGroup = Vec<(AgentId, Entity, OrderEscort)>;

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Result<Model, String>> = OnceLock::new();
    MODEL.get_or_init(Model::authored).as_ref().ok()
}

fn residents(world: &World) -> BTreeMap<AgentId, Entity> {
    world
        .query::<&Agent>()
        .iter()
        .map(|(e, a)| (a.id, e))
        .collect()
}

fn position(world: &World, entity: Entity) -> Option<(u32, u32)> {
    world.get::<&Position>(entity).ok().map(|p| (p.x, p.y))
}

fn fit(
    world: &World,
    res: &SimResources,
    entity: Entity,
    id: AgentId,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) -> bool {
    world.get::<&Child>(entity).is_err()
        && world
            .get::<&sim_core::components::BodyHealth>(entity)
            .is_ok_and(|h| h.hp > 0.0)
        && world.get::<&Fleeing>(entity).is_err()
        && !super::order_rest::pending(world, entity)
        && !super::order_return::pending(world, entity)
        && !super::assign::in_combat(res, id)
        && !super::assign::needy(world, res, entity, food)
        && crate::runtime::wildlife::draft::armed(world, entity)
}

fn next_post(res: &SimResources, order: u64, at: (u32, u32)) -> Option<(u32, u32)> {
    use sim_core::colony::{Designation, JobKind, ReserveKey};
    let OrderKind::WorkZone { tiles, .. } = &res.chieftain.orders.get(&order)?.kind else {
        return None;
    };
    tiles
        .iter()
        .copied()
        .filter(|tile| {
            let kind = match res.colony.designations.get(tile) {
                Some(Designation::Chop) if res.colony.trees.contains_key(tile) => {
                    JobKind::Chop { tree: *tile }
                }
                Some(Designation::Quarry) => JobKind::Quarry { node: *tile },
                Some(Designation::ClayPit) => JobKind::DigClay { node: *tile },
                Some(Designation::Mine) => JobKind::Mine { node: *tile },
                Some(Designation::Harvest) if super::harvest::target_exists(res, *tile) => {
                    JobKind::Harvest { plant: *tile }
                }
                _ => return false,
            };
            let key = match kind {
                JobKind::Chop { tree } => ReserveKey::Tree(tree),
                JobKind::Harvest { plant } => ReserveKey::Plant(plant),
                _ => ReserveKey::Node(*tile),
            };
            !res.colony.reservations.contains_key(&key)
                && super::player_orders::order_for(res, kind) == Some(order)
                && res.nav.reachable(at, *tile)
        })
        .min_by_key(|tile| (super::items::chebyshev(at, *tile), tile.1, tile.0))
}

fn choose(
    world: &World,
    res: &SimResources,
    order: u64,
    beneficiary: AgentId,
) -> Option<EscortOffer> {
    if !super::order_rest::active(world, res, order)
        || crate::runtime::wildlife::rule(res).is_none()
        || world
            .query::<&OrderEscort>()
            .iter()
            .any(|(_, e)| e.order == order)
    {
        return None;
    }
    let people = residents(world);
    let entity = *people.get(&beneficiary)?;
    if super::order_reassign::exempt(world, entity, order) {
        return None;
    }
    let at = position(world, entity)?;
    let held = res.chieftain.decisions.get(&(order, beneficiary))?;
    if held.evaluation().band == Band::Accept || held.inputs().get(Term::Risk) == 0 {
        return None;
    }
    let post = next_post(res, order, at)?;
    let mut food = crate::runtime::food::choice::FoodChoiceIndex::default();
    food.refresh(res);
    let candidates: Vec<_> = people
        .into_iter()
        .filter(|&(id, e)| {
            id != beneficiary
                && world.get::<&Drafted>(e).is_err()
                && world.get::<&OrderEscort>(e).is_err()
                && world.get::<&Job>(e).is_err()
                && world
                    .get::<&AgentState>(e)
                    .is_ok_and(|s| *s == AgentState::Idle)
                && fit(world, res, e, id, &food)
                && position(world, e).is_some_and(|p| res.nav.reachable(p, post))
        })
        .take(2)
        .collect();
    Some(([*candidates.first()?, *candidates.get(1)?], post))
}

/// Read-only command eligibility: two unused armed adults and a reachable live work-zone post.
pub fn available(world: &World, res: &SimResources, order: u64, beneficiary: AgentId) -> bool {
    choose(world, res, order, beneficiary).is_some()
}

pub(crate) fn apply(
    world: &mut World,
    res: &mut SimResources,
    order: u64,
    beneficiary: AgentId,
) -> CommandResult {
    let Some((people, post)) = choose(world, res, order, beneficiary) else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    for (id, entity) in people {
        crate::runtime::wildlife::draft::draft(world, res, entity, id);
        let _ = world.insert_one(
            entity,
            OrderEscort {
                order,
                beneficiary,
                post,
            },
        );
        crate::runtime::wildlife::draft::order(world, entity, DraftOrder::MoveTo(post));
    }
    CommandResult::ok(2)
}

/// Credit only two distinct armed drafted defenders physically covering this actual task.
pub fn protected(
    world: &World,
    res: &SimResources,
    entity: Entity,
    order: u64,
    site: (u32, u32),
    model: &Model,
) -> bool {
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    let beneficiary = agent.id;
    if world
        .query::<&OrderEscort>()
        .iter()
        .filter(|(_, escort)| escort.order == order && escort.beneficiary == beneficiary)
        .take(2)
        .count()
        != 2
    {
        return false;
    }
    let mut food = crate::runtime::food::choice::FoodChoiceIndex::default();
    food.refresh(res);
    world
        .query::<(&Agent, &OrderEscort, &Drafted, &Position)>()
        .iter()
        .filter(|(e, (a, escort, _, p))| {
            escort.order == order
                && escort.beneficiary == beneficiary
                && super::items::chebyshev((p.x, p.y), site) <= model.escort_radius()
                && world.get::<&Child>(*e).is_err()
                && world
                    .get::<&sim_core::components::BodyHealth>(*e)
                    .is_ok_and(|h| h.hp > 0.0)
                && crate::runtime::wildlife::draft::armed(world, *e)
                && !super::assign::needy(world, res, *e, &food)
                && world.get::<&Fleeing>(*e).is_err()
                && a.id != beneficiary
        })
        .take(2)
        .count()
        == 2
}

/// Update existing draft orders; manual commands remove ownership before this refresh.
/// Invalid pairs release only their remaining owned defenders, never a manually reassigned one.
pub(crate) fn refresh(world: &mut World, res: &mut SimResources) {
    let Some(model) = model() else {
        return;
    };
    let mut groups: BTreeMap<(u64, AgentId), EscortGroup> = BTreeMap::new();
    for (entity, (agent, escort)) in world.query::<(&Agent, &OrderEscort)>().iter() {
        groups
            .entry((escort.order, escort.beneficiary))
            .or_default()
            .push((agent.id, entity, *escort));
    }
    if groups.is_empty() {
        return;
    }
    let people = residents(world);
    let mut food = crate::runtime::food::choice::FoodChoiceIndex::default();
    food.refresh(res);
    for ((order, beneficiary), mut guards) in groups {
        guards.sort_unstable_by_key(|row| row.0);
        let worker = people.get(&beneficiary).copied();
        let job_post = worker.and_then(|e| {
            world.get::<&Job>(e).ok().and_then(|job| {
                (super::player_orders::order_for(res, job.kind) == Some(order)).then(|| {
                    match job.stage {
                        sim_core::colony::JobStage::ToSource => {
                            job.fetch.unwrap_or(job.kind.source())
                        }
                        sim_core::colony::JobStage::ToDest => {
                            job.kind.dest().unwrap_or(job.kind.source())
                        }
                        sim_core::colony::JobStage::Working { .. } => job.kind.source(),
                    }
                })
            })
        });
        let pending_post = worker
            .and_then(|e| position(world, e))
            .and_then(|at| next_post(res, order, at));
        let post = job_post.or(pending_post).unwrap_or(guards[0].2.post);
        let valid = guards.len() == 2
            && worker.is_some()
            && (job_post.is_some() || pending_post.is_some())
            && super::order_rest::active(world, res, order)
            && guards.iter().all(|&(id, e, _)| {
                // Active escort combat is a commitment to this protection, not a new admission.
                world.get::<&Drafted>(e).is_ok()
                    && world.get::<&Child>(e).is_err()
                    && world
                        .get::<&sim_core::components::BodyHealth>(e)
                        .is_ok_and(|h| h.hp > 0.0)
                    && world.get::<&Fleeing>(e).is_err()
                    && !super::order_rest::pending(world, e)
                    && !super::order_return::pending(world, e)
                    && !super::assign::needy(world, res, e, &food)
                    && crate::runtime::wildlife::draft::armed(world, e)
                    && position(world, e).is_some_and(|p| res.nav.reachable(p, post))
                    && id != beneficiary
            });
        if !valid {
            // Losing real protection is an interrupt, not an ordinary input fluctuation.
            // Admission detects lost coverage and interrupts accepted holds; preserve refusal deduplication.
            for (id, entity, _) in guards {
                let _ = world.remove_one::<OrderEscort>(entity);
                crate::runtime::wildlife::draft::undraft(world, res, entity, id, 1);
            }
            continue;
        }
        for (id, entity, _) in guards {
            let at = position(world, entity).unwrap_or(post);
            let threat = res
                .colony
                .wildlife
                .animals
                .values()
                .filter(|animal| {
                    animal.hp > 0 && animal.kind.mechanic() == AnimalMechanic::Predator
                })
                .filter(|animal| {
                    matches!(animal.state, AnimalState::Hunt | AnimalState::Attack { .. })
                })
                .filter(|animal| super::items::chebyshev(animal.pos, post) <= model.escort_radius())
                .min_by_key(|animal| (super::items::chebyshev(at, animal.pos), animal.id))
                .map(|animal| Fighter::Animal(animal.id));
            let next = threat.map_or(DraftOrder::MoveTo(post), DraftOrder::Attack);
            if threat.is_none() {
                crate::runtime::wildlife::fight::drop_fights_of_attacker(res, Fighter::Person(id));
            }
            crate::runtime::wildlife::draft::order(world, entity, next);
            if let Ok(mut escort) = world.get::<&mut OrderEscort>(entity) {
                escort.post = post;
            }
        }
    }
}
