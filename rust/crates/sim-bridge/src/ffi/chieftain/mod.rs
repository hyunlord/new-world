//! Read-only player orders and held will explanations; commands use the existing replay log.
use sim_core::colony::building_site::{BuildingStatus, PiecePhase};
use sim_core::colony::chieftain::{Order, OrderKind, OrderReturn};
use sim_core::colony::obedience::{HeldDecision, Model, RemedyPrediction};
use sim_core::colony::{Carry, ItemKind, Job};
use sim_core::components::{Agent, AgentId, AgentState, PorterTrip, TargetKind};
use sim_engine::SimEngine;
use std::collections::{BTreeMap, BTreeSet};

mod commands;
mod marshal;
pub use commands::{
    submit_build, submit_escorts, submit_food, submit_mode, submit_ration, submit_reassign,
    submit_rest, submit_zone,
};
pub(super) use marshal::chieftain_to_dict;

/// One authoritative held decision; an inactive row is not a current assignment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionView {
    /// Stable person identity, not entity bits or snapshot row.
    pub agent_id: AgentId,
    /// Exact saved evaluation and clocks.
    pub held: HeldDecision,
    /// A current physical Job is owned by this order.
    pub active: bool,
    /// Whether an actual rest request currently excuses this person from work.
    pub rest_pending: bool,
    /// Observed assignment prefilter, separate from the historical will evaluation.
    /// Empty means no known hold, not proof that a feasible task exists.
    pub hold_reason: &'static str,
    /// Authoritative command eligibility for the rest remedy.
    pub rest_available: bool,
    /// Whether a real local bonus meal can be granted for this order.
    pub ration_available: bool,
    /// Two free armed adults can be assigned to this live work-zone task.
    pub escorts_available: bool,
    /// Person chosen by a recorded replacement, if this source is exempt for the order.
    pub reassigned_to: Option<AgentId>,
    /// Counterfactuals; only eligible actions are executable.
    pub remedies: Vec<RemedyPrediction>,
}

/// Persisted order with observed physical or elapsed-time progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderView {
    /// Stable command-owned order identity.
    pub id: u64,
    /// Original parameters and admission tick.
    pub order: Order,
    /// Build lifecycle or active for standing/expedition orders.
    pub status: &'static str,
    /// Progress unit: pieces, food_units or ticks.
    pub progress_kind: &'static str,
    /// Exact observed numerator; never inferred completion from a missing job.
    pub progress_done: u64,
    /// Target in the same units; zero means unavailable.
    pub progress_total: u64,
    /// Retained per-person decisions sorted by AgentId.
    pub decisions: Vec<DecisionView>,
    /// Proven pre-assignment blockers, separate from will decisions and membership.
    pub prefilters: Vec<OrderPrefilterView>,
}

/// An available resident unable to reach or practise any live expedition target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderPrefilterView {
    /// Stable person identity; never a snapshot row or entity bits.
    pub agent_id: AgentId,
    /// Scheduler prerequisite: path or knowledge. Never a public refusal.
    pub reason: &'static str,
}

/// A pending physical trip, independent of the already-retired expedition record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnView {
    /// Stable person identity.
    pub agent_id: AgentId,
    /// Saved destination tile; the runtime may retarget an inaccessible camp.
    pub home: (u32, u32),
    /// Current need or commitment pausing the trip; empty means no observed hold.
    pub hold_reason: &'static str,
}

/// A resident currently held before any recorded order assignment, without a will score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResidentHoldView {
    /// Stable person identity.
    pub agent_id: AgentId,
    /// Observed assignment prerequisite; not a refusal or order membership.
    pub hold_reason: &'static str,
}

/// A stable ordered projection of the simulation, without mutation or policy duplication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChieftainView {
    /// Player-led mode.
    pub enabled: bool,
    /// Current engine command boundary.
    pub tick: u64,
    /// Actual map resource yields, ordered by name.
    pub resources: Vec<String>,
    /// Orders in stable identity order.
    pub orders: Vec<OrderView>,
    /// Existing saved return trips, sorted by AgentId and cleared by runtime arrival.
    pub returns: Vec<ReturnView>,
    /// Unrepresented working-age residents with a current hold while live orders exist.
    pub resident_holds: Vec<ResidentHoldView>,
}

/// Collect current physical progress and exact held values. Previewing changes no state.
pub fn collect_chieftain(engine: &SimEngine) -> ChieftainView {
    let res = &engine.resources;
    let tick = engine.current_tick();
    let model = Model::authored().ok();
    let active: BTreeMap<AgentId, u64> = engine
        .world
        .query::<(&Agent, &Job)>()
        .iter()
        .filter_map(|(_, (agent, job))| {
            sim_systems::runtime::jobs::player_orders::order_for(res, job.kind)
                .map(|id| (agent.id, id))
        })
        .collect();
    let residents: BTreeMap<_, _> = engine
        .world
        .query::<&Agent>()
        .iter()
        .map(|(entity, agent)| (agent.id, entity))
        .collect();
    let food = if res
        .chieftain
        .orders
        .values()
        .any(|order| matches!(order.kind, OrderKind::FoodStock { .. }))
    {
        super::food::collect_food_summary(&engine.world, res)
    } else {
        None
    };
    let has_live_orders = res
        .chieftain
        .orders
        .keys()
        .any(|&id| sim_systems::runtime::jobs::order_rest::active(&engine.world, res, id));
    let mut food_choices = sim_systems::runtime::food::choice::FoodChoiceIndex::default();
    if has_live_orders
        || !res.chieftain.decisions.is_empty()
        || engine.world.query::<&OrderReturn>().iter().next().is_some()
    {
        food_choices.refresh(res);
    }
    let returns: Vec<ReturnView> = residents
        .iter()
        .filter_map(|(&agent_id, &entity)| {
            let home = engine.world.get::<&OrderReturn>(entity).ok()?.home;
            let hold_reason = if engine
                .world
                .get::<&sim_core::colony::people::Fleeing>(entity)
                .is_ok()
            {
                "combat"
            } else if engine
                .world
                .get::<&sim_core::colony::people::Drafted>(entity)
                .is_ok()
            {
                "commitment"
            } else if engine.world.get::<&AgentState>(entity).is_ok_and(|state| {
                matches!(
                    *state,
                    AgentState::Seeking {
                        target: TargetKind::Activity
                    } | AgentState::Consuming {
                        target: TargetKind::Activity
                    }
                )
            }) {
                // Assignment can replace leisure, but movement finishes it before returning.
                "commitment"
            } else {
                hold_reason(engine, entity, agent_id, false, &food_choices)
            };
            Some(ReturnView {
                agent_id,
                home,
                hold_reason,
            })
        })
        .collect();
    let prefilter_targets = sim_systems::runtime::jobs::assign::work_zone_targets(res);
    let orders: Vec<OrderView> = res
        .chieftain
        .orders
        .iter()
        .map(|(&id, order)| {
            let (status, progress_kind, progress_done, progress_total) = match &order.kind {
                OrderKind::Build { site, .. } => res.colony.buildings.sites.get(site).map_or(
                    ("unavailable", "pieces", 0, 0),
                    |site| {
                        let status = match site.status {
                            BuildingStatus::Building => "building",
                            BuildingStatus::Complete => "complete",
                            BuildingStatus::Cancelled => "cancelled",
                        };
                        (
                            status,
                            "pieces",
                            site.pieces
                                .iter()
                                .filter(|p| p.phase == PiecePhase::Complete)
                                .count() as u64,
                            site.pieces.len() as u64,
                        )
                    },
                ),
                OrderKind::FoodStock { days, .. } => (
                    "active",
                    "food_units",
                    food.as_ref().map_or(0, |f| f.stored),
                    food.as_ref().map_or(0, |f| {
                        f.daily_milli
                            .saturating_mul(u64::from(*days))
                            .div_ceil(1000)
                    }),
                ),
                OrderKind::WorkZone { until, .. } => {
                    let duration = until.saturating_sub(order.issued);
                    (
                        "active",
                        "ticks",
                        tick.saturating_sub(order.issued).min(duration),
                        duration,
                    )
                }
            };
            let decisions = res
                .chieftain
                .decisions
                .range((id, 0)..=(id, u64::MAX))
                .map(|(&(_, agent_id), held)| DecisionView {
                    agent_id,
                    held: held.clone(),
                    active: active.get(&agent_id) == Some(&id),
                    rest_pending: residents.get(&agent_id).is_some_and(|&entity| {
                        sim_systems::runtime::jobs::order_rest::pending(&engine.world, entity)
                    }),
                    hold_reason: residents.get(&agent_id).map_or("", |&entity| {
                        hold_reason(
                            engine,
                            entity,
                            agent_id,
                            active.get(&agent_id) == Some(&id),
                            &food_choices,
                        )
                    }),
                    rest_available: residents.get(&agent_id).is_some_and(|&entity| {
                        sim_systems::runtime::jobs::order_rest::available_for_entity(
                            &engine.world,
                            res,
                            id,
                            entity,
                        )
                    }),
                    ration_available: residents.get(&agent_id).is_some_and(|&entity| {
                        sim_systems::runtime::jobs::order_ration::available_with_choices(
                            &engine.world,
                            res,
                            id,
                            entity,
                            &food_choices,
                        )
                    }),
                    escorts_available: sim_systems::runtime::jobs::order_escorts::available(
                        &engine.world,
                        res,
                        id,
                        agent_id,
                    ),
                    reassigned_to: sim_systems::runtime::jobs::order_reassign::replacement_for(
                        &engine.world,
                        id,
                        agent_id,
                    ),
                    // The runtime owns physical defender and replacement eligibility.
                    remedies: model
                        .as_ref()
                        .and_then(|m| {
                            if sim_systems::runtime::jobs::order_reassign::replacement_for(
                                &engine.world,
                                id,
                                agent_id,
                            )
                            .is_some()
                            {
                                return Some(Vec::new());
                            }
                            let alternate = sim_systems::runtime::jobs::order_reassign::preview(
                                &engine.world,
                                res,
                                id,
                                agent_id,
                            );
                            let alternates: Vec<_> = alternate
                                .into_iter()
                                .map(|p| (p.replacement, p.inputs))
                                .collect();
                            m.remedies(
                                held.inputs(),
                                &alternates,
                                sim_systems::runtime::jobs::order_escorts::available(
                                    &engine.world,
                                    res,
                                    id,
                                    agent_id,
                                ),
                            )
                            .ok()
                        })
                        .unwrap_or_default(),
                })
                .collect();
            OrderView {
                id,
                order: order.clone(),
                status,
                progress_kind,
                progress_done,
                progress_total,
                decisions,
                prefilters: residents
                    .iter()
                    .filter_map(|(&agent_id, &entity)| {
                        sim_systems::runtime::jobs::assign::work_zone_prefilter(
                            &engine.world,
                            res,
                            entity,
                            id,
                            &food_choices,
                            prefilter_targets.get(&id).map_or(&[], Vec::as_slice),
                        )
                        .map(|reason| OrderPrefilterView { agent_id, reason })
                    })
                    .collect(),
            }
        })
        .collect();
    let represented: BTreeSet<_> = orders
        .iter()
        .flat_map(|order| order.decisions.iter().map(|row| row.agent_id))
        .chain(returns.iter().map(|row| row.agent_id))
        .collect();
    let resident_holds = if has_live_orders {
        residents
            .iter()
            .filter(|&(&agent_id, &entity)| {
                !represented.contains(&agent_id)
                    && (engine
                        .world
                        .get::<&sim_core::components::Child>(entity)
                        .is_err()
                        || sim_systems::runtime::agent::aging::apprentice(
                            &engine.world,
                            res,
                            entity,
                        ))
            })
            .filter_map(|(&agent_id, &entity)| {
                let hold_reason = hold_reason(engine, entity, agent_id, false, &food_choices);
                (!hold_reason.is_empty()).then_some(ResidentHoldView {
                    agent_id,
                    hold_reason,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut resources = BTreeSet::new();
    if !res.colony.trees.is_empty() {
        resources.insert(ItemKind::role("tree_output").name().to_owned());
    }
    resources.extend(
        res.colony
            .nodes
            .values()
            .filter(|n| n.left > 0)
            .map(|n| n.kind.yields().name().to_owned()),
    );
    let catalog = sim_core::colony::content::installed_or_bundled();
    resources.extend(
        res.food
            .plants
            .values()
            .filter_map(|p| catalog.plant(p.species))
            .map(|p| p.yield_item.name().to_owned()),
    );
    ChieftainView {
        enabled: res.chieftain.enabled,
        tick,
        resources: resources.into_iter().collect(),
        orders,
        returns,
        resident_holds,
    }
}

fn hold_reason(
    engine: &SimEngine,
    entity: hecs::Entity,
    agent_id: AgentId,
    owns_order_job: bool,
    food: &sim_systems::runtime::food::choice::FoodChoiceIndex,
) -> &'static str {
    let world = &engine.world;
    // Direct movement and flight retain priority while a rest remedy is queued.
    if world
        .get::<&sim_core::colony::people::Fleeing>(entity)
        .is_ok()
    {
        return "combat";
    }
    if world
        .get::<&sim_core::colony::people::Drafted>(entity)
        .is_ok()
    {
        return "commitment";
    }
    if sim_systems::runtime::jobs::order_rest::pending(world, entity) {
        return "rest_first";
    }
    if engine
        .resources
        .combat_pairs
        .iter()
        .any(|&(a, b)| a == agent_id || b == agent_id)
    {
        return "combat";
    }
    if sim_systems::runtime::mood::broken(world, &engine.resources, entity) {
        return "breakdown";
    }
    let state = world.get::<&AgentState>(entity).ok().map(|state| *state);
    let target = state.and_then(|state| state.target());
    match target {
        Some(TargetKind::Food) => return "food",
        Some(TargetKind::Water) => return "water",
        Some(TargetKind::Sleep) => return "sleep",
        _ => {}
    }
    // Assignment replaces leisure, but does not preempt another job, porter trip,
    // carried load or non-leisure activity. A job belonging to this order is work,
    // not a competing commitment (including its ordinary carried materials).
    if owns_order_job {
        return "";
    }
    if world.get::<&Job>(entity).is_ok()
        || world.get::<&Carry>(entity).is_ok()
        || world.get::<&PorterTrip>(entity).is_ok()
        || !matches!(
            state,
            Some(AgentState::Idle)
                | Some(AgentState::Seeking {
                    target: TargetKind::Activity
                })
                | Some(AgentState::Consuming {
                    target: TargetKind::Activity
                })
        )
    {
        return "commitment";
    }
    match sim_systems::runtime::jobs::assign::need_hold(world, &engine.resources, entity, food) {
        Some(TargetKind::Food) => "food",
        Some(TargetKind::Water) => "water",
        Some(TargetKind::Sleep) => "sleep",
        _ => "",
    }
}
