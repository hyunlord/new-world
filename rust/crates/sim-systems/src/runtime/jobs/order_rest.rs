//! Recorded rest-first admission; ordinary beds, needs and sleep own actual recovery.
//! Runs inside assignment before offers. Never changes fatigue or overrides critical needs.
use hecs::{Entity, World};
use sim_core::colony::chieftain::{OrderKind, OrderRest};
use sim_core::colony::obedience::{Band, Model, Term};
use sim_core::colony::{CancelReason, CommandResult, Job, RejectReason, SkillKind};
use sim_core::components::{Agent, AgentId, AgentState, Sleep, TargetKind};
use sim_engine::SimResources;
use std::sync::OnceLock;

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Result<Model, String>> = OnceLock::new();
    MODEL.get_or_init(Model::authored).as_ref().ok()
}

fn resident(world: &World, id: AgentId) -> Option<Entity> {
    world
        .query::<&Agent>()
        .iter()
        .find_map(|(entity, agent)| (agent.id == id).then_some(entity))
}

fn fatigue(world: &World, entity: Entity, model: &Model) -> Option<u16> {
    let sleep = world.get::<&Sleep>(entity).ok()?;
    model
        .resident_inputs(None, Some(&sleep), None, None, SkillKind::Build)
        .ok()
        .map(|inputs| inputs.get(Term::Fatigue))
}

/// Whether this person is waiting for actual sleep recovery, rather than refusing work.
pub fn pending(world: &World, entity: Entity) -> bool {
    world.get::<&OrderRest>(entity).is_ok()
}

/// Whether an order is still live for assignment prerequisites and remedy admission.
/// Shares the runtime terminal predicate, including stock completion before retirement.
pub fn active(world: &World, res: &SimResources, order: u64) -> bool {
    if res.rules.colony.is_none() {
        return false;
    }
    let Some(record) = res.chieftain.orders.get(&order) else {
        return false;
    };
    match record.kind {
        OrderKind::Build { site, .. } => {
            res.colony.buildings.sites.get(&site).is_some_and(|site| {
                site.status == sim_core::colony::building_site::BuildingStatus::Building
            })
        }
        OrderKind::WorkZone { .. } => !super::player_orders::zone_ended(world, res, &record.kind),
        OrderKind::FoodStock { .. } => true,
    }
}

/// Whether a live delayed/petitioned/refused resident can request this rest remedy.
/// Forecasts are not authority: stale/dead/completed orders and repeats are rejected.
pub fn available(world: &World, res: &SimResources, order: u64, agent: AgentId) -> bool {
    resident(world, agent).is_some_and(|entity| available_for_entity(world, res, order, entity))
}

/// Entity-indexed eligibility for callers that already resolved the resident once.
pub fn available_for_entity(world: &World, res: &SimResources, order: u64, entity: Entity) -> bool {
    if !active(world, res, order) || super::order_reassign::exempt(world, entity, order) {
        return false;
    }
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    let Some(model) = model() else {
        return false;
    };
    !pending(world, entity)
        && res
            .chieftain
            .decisions
            .get(&(order, agent.id))
            .is_some_and(|held| {
                held.evaluation().band != Band::Accept
                    && held.inputs().get(Term::Fatigue) > model.rested_fatigue()
            })
        && fatigue(world, entity, model).is_some_and(|value| value > model.rested_fatigue())
}

pub(crate) fn apply(
    world: &mut World,
    res: &mut SimResources,
    order: u64,
    agent: AgentId,
) -> CommandResult {
    if !available(world, res, order, agent) {
        return CommandResult::rejected(RejectReason::Nothing);
    }
    let Some(entity) = resident(world, agent) else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    if world
        .insert_one(
            entity,
            OrderRest {
                order,
                slept: false,
            },
        )
        .is_err()
    {
        return CommandResult::rejected(RejectReason::Nothing);
    }
    // Preserve an existing meal, drink, sleep or flight state. Only real Job ownership
    // is cancelled; the ordinary cancellation path conserves cargo and reservations.
    if world.get::<&Job>(entity).is_ok() {
        let owns_state = world.get::<&AgentState>(entity).is_ok_and(|state| {
            matches!(
                *state,
                AgentState::Seeking {
                    target: TargetKind::Job
                } | AgentState::Consuming {
                    target: TargetKind::Job | TargetKind::ConstructionSite
                }
            )
        });
        if owns_state {
            super::cancel::cancel(world, res, entity, CancelReason::Command);
        } else {
            super::cancel::release_job(world, res, entity, CancelReason::Command);
        }
    }
    CommandResult::ok(1)
}

pub(super) fn refresh(world: &mut World, res: &mut SimResources) {
    let Some(model) = model() else {
        return;
    };
    let mut rows: Vec<_> = world
        .query::<(&Agent, &OrderRest)>()
        .iter()
        .map(|(entity, (agent, rest))| (agent.id, entity, *rest))
        .collect();
    rows.sort_unstable_by_key(|row| row.0);
    for (agent, entity, rest) in rows {
        let sleeping = world.get::<&AgentState>(entity).is_ok_and(|state| {
            *state
                == AgentState::Consuming {
                    target: TargetKind::Sleep,
                }
        });
        let slept = rest.slept || sleeping;
        let completed = slept
            && fatigue(world, entity, model).is_some_and(|value| value <= model.rested_fatigue());
        if !active(world, res, rest.order) || completed {
            let _ = world.remove_one::<OrderRest>(entity);
            if completed {
                // The next feasible offer recomputes all actual inputs, including
                // changed danger/mood; never promote the displayed counterfactual.
                res.chieftain.decisions.remove(&(rest.order, agent));
            }
        } else if slept != rest.slept {
            if let Ok(mut pending) = world.get::<&mut OrderRest>(entity) {
                pending.slept = slept;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::colony::building_site::{BuildCause, BuildingSite, BuildingStatus};
    use sim_core::colony::chieftain::Order;

    #[test]
    fn retained_completed_or_cancelled_build_releases_rest() {
        for status in [BuildingStatus::Complete, BuildingStatus::Cancelled] {
            let mut engine = sim_engine::SimEngine::new(16, 16, sim_core::MaterialRegistry::new());
            engine.resources.rules = sim_core::rules::WorldRules::colony(0);
            let entity = engine.spawn_agent(1, 1);
            engine
                .world
                .insert_one(
                    entity,
                    OrderRest {
                        order: 0,
                        slept: false,
                    },
                )
                .unwrap();
            engine.resources.chieftain.orders.insert(
                0,
                Order {
                    issued: 0,
                    kind: OrderKind::Build {
                        site: 1,
                        priority: 1,
                        max_workers: 1,
                    },
                },
            );
            engine.resources.colony.buildings.sites.insert(
                1,
                BuildingSite {
                    id: 1,
                    template: "fixture".into(),
                    station: None,
                    anchor: (2, 2),
                    rotation: 0,
                    footprint: (1, 1),
                    pieces: Vec::new(),
                    cause: BuildCause::Command,
                    source_record: 0,
                    placed_tick: 0,
                    status,
                    completion_entry: None,
                },
            );
            assert!(!active(&engine.world, &engine.resources, 0));
            refresh(&mut engine.world, &mut engine.resources);
            assert!(!pending(&engine.world, entity));
            assert!(engine.resources.chieftain.orders.contains_key(&0));
        }
    }
}
