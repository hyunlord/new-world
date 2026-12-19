//! Event-boundary will inputs and held admission decisions for player-ordered jobs.
//! Reads: Temperament, Sleep, Mood, Skills, wildlife species/state/position.
//! Writes: chieftain held decisions after ordinary feasibility and needs admission; witness Mood, refusal chronicle.
use hecs::{Entity, World};
use sim_core::colony::content::AnimalMechanic;
use sim_core::colony::obedience::{Band, HeldDecision, Inputs, Model, Term};
use sim_core::colony::{people::Mood, JobKind, SkillKind, Skills};
use sim_core::components::{Agent, Sleep, Temperament};
use sim_engine::SimResources;
use std::sync::OnceLock;

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Result<Model, String>> = OnceLock::new();
    MODEL.get_or_init(Model::authored).as_ref().ok()
}

/// Refresh real ongoing order jobs at saved decision boundaries, before work advances.
/// Ordinary fluctuations respect the acceptance hold. Survival/flight retain their
/// existing cancellation paths; a will change never creates or overrides those states.
/// Nonworking decisions release reservations and cargo through ordinary cancellation.
pub(super) fn refresh_active(
    world: &mut World,
    res: &mut SimResources,
    food: &crate::runtime::food::choice::FoodChoiceIndex,
) {
    if res.rules.colony.is_none() || res.chieftain.orders.is_empty() {
        return;
    }
    let Some(model) = model() else {
        return;
    };
    let tick = res.current_tick;
    let mut due: Vec<_> = world
        .query::<(&Agent, &sim_core::colony::Job)>()
        .iter()
        .filter_map(|(entity, (agent, job))| {
            let order = super::player_orders::order_for(res, job.kind)?;
            let held = res.chieftain.decisions.get(&(order, agent.id));
            let site = match job.stage {
                sim_core::colony::JobStage::ToSource => job.fetch.unwrap_or(job.kind.source()),
                sim_core::colony::JobStage::ToDest => job.kind.dest().unwrap_or(job.kind.source()),
                sim_core::colony::JobStage::Working { .. } => job.kind.source(),
            };
            let threat_increased = held.is_some_and(|held| {
                let raw_risk = site_risk(res, model, site);
                let effective_risk =
                    if super::order_escorts::protected(world, res, entity, order, site, model) {
                        raw_risk.saturating_sub(model.escort_risk_reduction())
                    } else {
                        raw_risk
                    };
                effective_risk > held.inputs().get(Term::Risk)
            });
            if held.is_some_and(|held| !held.review_due(model, tick)) && !threat_increased {
                return None;
            }
            let space = matches!(job.kind, JobKind::Build { site } if res.colony.space_sites.contains_key(&site));
            if super::assign::in_combat(res, agent.id)
                || super::assign::needy(world, res, entity, food)
                || world.get::<&sim_core::components::AgentState>(entity).is_ok_and(|state| {
                    *state != super::execute::expected_state(job.kind, job.stage, space)
                })
            {
                return None;
            }
            Some((agent.id, entity, order, *job))
        })
        .collect();
    due.sort_unstable_by_key(|row| row.0);
    for (_, entity, order, job) in due {
        let target = match job.stage {
            sim_core::colony::JobStage::ToSource => job.fetch.unwrap_or(job.kind.source()),
            sim_core::colony::JobStage::ToDest => job.kind.dest().unwrap_or(job.kind.source()),
            sim_core::colony::JobStage::Working { .. } => job.kind.source(),
        };
        if !admit(world, res, entity, order, job.kind, target) {
            super::cancel::cancel(world, res, entity, sim_core::colony::CancelReason::Command);
        }
    }
}

/// Danger at the actual task site, including nearby nonattacking predators.
/// Uses the installed species sight radius and authored state risk; the maximum
/// avoids double-counting a pack. Dead animals and grazers cannot contribute.
pub fn site_risk(res: &SimResources, model: &Model, tile: (u32, u32)) -> u16 {
    let Some(rule) = crate::runtime::wildlife::rule(res) else {
        return 0;
    };
    res.colony
        .wildlife
        .animals
        .values()
        .filter(|animal| animal.hp > 0 && animal.kind.mechanic() == AnimalMechanic::Predator)
        .filter(|animal| {
            let species_rule = animal.kind.definition().resolve_rule(&rule);
            super::items::chebyshev(tile, animal.pos) <= species_rule.wolf_sight
        })
        .map(|animal| model.predator_risk(animal.state))
        .max()
        .unwrap_or(0)
}

/// Snapshot a candidate only when its offer or relevant inputs change. Callers
/// must run feasibility/needs filters first; missing entities are not refusals.
/// The caller owns the cached model and supplies a real logged ration entitlement.
pub fn candidate_inputs(
    world: &World,
    res: &SimResources,
    model: &Model,
    entity: Entity,
    skill: SkillKind,
    site: (u32, u32),
    extra_ration: bool,
) -> Result<Inputs, &'static str> {
    if !world.contains(entity) {
        return Err("resident no longer exists");
    }
    let temperament = world.get::<&Temperament>(entity).ok();
    let sleep = world.get::<&Sleep>(entity).ok();
    let mood = world.get::<&Mood>(entity).ok();
    let skills = world.get::<&Skills>(entity).ok();
    let inputs = model.resident_inputs(
        temperament.as_deref(),
        sleep.as_deref(),
        mood.as_deref(),
        skills.as_deref(),
        skill,
    )?;
    inputs.with(Term::Risk, site_risk(res, model, site))?.with(
        Term::Reward,
        if extra_ration {
            model.ration_reward()
        } else {
            0
        },
    )
}

/// Live inputs for a concrete feasible task, shared by previews and actual admission.
pub fn task_inputs(
    world: &World,
    res: &SimResources,
    model: &Model,
    entity: Entity,
    order: u64,
    kind: JobKind,
    site: (u32, u32),
) -> Result<Inputs, &'static str> {
    let skill = match kind {
        JobKind::Build { .. } | JobKind::Deliver { .. } | JobKind::Clear { .. } => SkillKind::Build,
        JobKind::Chop { .. } => SkillKind::Chop,
        JobKind::Quarry { .. } => SkillKind::Quarry,
        JobKind::DigClay { .. } | JobKind::Mine { .. } => SkillKind::Mining,
        // Harvest has no skill mechanic; its fit is reset to the authored fallback below.
        JobKind::Harvest { .. } => SkillKind::Build,
        _ => return Err("unsupported order task"),
    };
    let extra_ration = super::order_ration::granted(world, entity, order);
    let mut inputs = candidate_inputs(world, res, model, entity, skill, site, extra_ration)?;
    // A delivery offer includes its remaining destination, so cancellation cannot
    // immediately re-admit the same unsafe trip using only its safe pickup tile.
    // Active ToDest reviews pass the destination as `site`, never the old source.
    if let Some(destination) = kind.dest() {
        let risk = inputs
            .get(Term::Risk)
            .max(site_risk(res, model, destination));
        let Ok(with_destination) = inputs.with(Term::Risk, risk) else {
            return Err("invalid order inputs");
        };
        inputs = with_destination;
    }
    if matches!(kind, JobKind::Harvest { .. }) {
        let Ok(untrained) = inputs.with(Term::Fit, model.defaults().get(Term::Fit)) else {
            return Err("invalid order inputs");
        };
        inputs = untrained;
    }
    if super::order_escorts::protected(world, res, entity, order, site, model) {
        let Ok(guarded) = inputs.with(
            Term::Risk,
            inputs
                .get(Term::Risk)
                .saturating_sub(model.escort_risk_reduction()),
        ) else {
            return Err("invalid order inputs");
        };
        inputs = guarded;
    }
    Ok(inputs)
}

/// Gate an already feasible player offer before it takes reservations or worker slots.
/// A delayed offer retains its first deadline; a petition/refusal stays unreserved.
/// The model is immutable authored data, while all decision clocks live in saved state.
/// A queued return blocks new offers but lets an unrelated current job finish its commitment.
pub fn admit(
    world: &mut World,
    res: &mut SimResources,
    entity: Entity,
    order: u64,
    kind: JobKind,
    site: (u32, u32),
) -> bool {
    if res.rules.colony.is_none()
        || !res.chieftain.orders.contains_key(&order)
        || super::order_reassign::exempt(world, entity, order)
        || super::order_rest::pending(world, entity)
        || (super::order_return::pending(world, entity)
            && !world
                .get::<&sim_core::colony::Job>(entity)
                .is_ok_and(|job| job.kind == kind))
    {
        return false;
    }
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    let id = agent.id;
    drop(agent);
    let Some(model) = model() else {
        return false;
    };
    let Ok(inputs) = task_inputs(world, res, model, entity, order, kind, site) else {
        return false;
    };
    let tick = res.current_tick;
    let was_refused = res
        .chieftain
        .decisions
        .get(&(order, id))
        .is_some_and(|held| held.evaluation().band == Band::Refuse);
    let may_work = match res.chieftain.decisions.entry((order, id)) {
        std::collections::btree_map::Entry::Occupied(mut entry) => {
            let held = entry.get_mut();
            let threat = inputs.get(Term::Risk) > held.inputs().get(Term::Risk);
            held.refresh(model, inputs, tick, threat).is_ok() && held.may_work(tick)
        }
        std::collections::btree_map::Entry::Vacant(entry) => {
            let Ok(held) = HeldDecision::new(model, inputs, tick) else {
                return false;
            };
            entry.insert(held).may_work(tick)
        }
    };
    if !was_refused {
        if let Some(held) = res.chieftain.decisions.get(&(order, id)) {
            if held.evaluation().band == Band::Refuse {
                public_refusal(world, res, model, entity, id, held.evaluation().score);
            }
        }
    }
    may_work
}

fn public_refusal(
    world: &mut World,
    res: &mut SimResources,
    model: &Model,
    entity: Entity,
    id: sim_core::components::AgentId,
    score: i32,
) {
    use sim_core::chronicle::{ChronicleEntry, ChronicleKind};
    use sim_core::components::Position;
    crate::runtime::mood::initialize_moods(world, res);
    let mut witnesses = Vec::new();
    if let Ok(origin) = world.get::<&Position>(entity) {
        witnesses = world
            .query::<(&Agent, &Position)>()
            .with::<&Mood>()
            .iter()
            .filter(|(_, (agent, pos))| {
                agent.id != id
                    && super::items::chebyshev((origin.x, origin.y), (pos.x, pos.y))
                        <= model.refusal_radius()
            })
            .map(|(entity, (agent, _))| (agent.id, entity))
            .collect();
    }
    witnesses.sort_unstable_by_key(|row| row.0);
    for &(_, witness) in &witnesses {
        if let Ok(mut mood) = world.get::<&mut Mood>(witness) {
            model.witness_refusal(&mut mood);
        }
    }
    res.chronicle.push(
        ChronicleEntry::new(res.current_tick, ChronicleKind::OrderRefused)
            .subject(id)
            .value(i64::from(score))
            .cause(u32::try_from(witnesses.len()).unwrap_or(u32::MAX)),
    );
}

/// Whole work units for this tick at the held decision's fixed-point speed.
/// The saved job clock supplies the fractional phase, so no hidden accumulator
/// can diverge after loading. Call only for work, never walking or personal needs.
pub(crate) fn work_units(world: &World, res: &SimResources, entity: Entity) -> u32 {
    scaled_work_units(world, res, entity, 1000)
}

/// Compose knowledge and will rates before quantizing shared construction work.
/// Unowned sites retain the historical knowledge timing, including its phase.
pub(crate) fn construction_units(
    world: &World,
    res: &SimResources,
    entity: Entity,
    mask: sim_core::colony::knowledge::KnowledgeMask,
) -> u32 {
    let ordered = world
        .get::<&sim_core::colony::Job>(entity)
        .is_ok_and(|job| super::player_orders::order_for(res, job.kind).is_some());
    if ordered {
        let proficiency = if crate::runtime::knowledge::rusty(world, res, entity, mask) {
            sim_core::rules::KnowledgeRule::retention().rusty_speed_permille
        } else {
            1000
        };
        scaled_work_units(world, res, entity, proficiency)
    } else {
        work_units(world, res, entity)
            * u32::from(crate::runtime::knowledge::work_this_tick(
                world, res, entity, mask,
            ))
    }
}

fn scaled_work_units(world: &World, res: &SimResources, entity: Entity, proficiency: u16) -> u32 {
    if res.rules.colony.is_none() || res.chieftain.orders.is_empty() {
        return 1;
    }
    let Ok(job) = world.get::<&sim_core::colony::Job>(entity) else {
        // Legacy construction can also advance co-located non-job workers.
        // A player-owned site requires admitted work, including its worker cap.
        return world
            .get::<&sim_core::components::Position>(entity)
            .map_or(1, |pos| {
                u32::from(
                    super::player_orders::order_for(
                        res,
                        JobKind::Build {
                            site: (pos.x, pos.y),
                        },
                    )
                    .is_none(),
                )
            });
    };
    let Some(order) = super::player_orders::order_for(res, job.kind) else {
        return 1;
    };
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return 0;
    };
    let Some(held) = res.chieftain.decisions.get(&(order, agent.id)) else {
        return 0;
    };
    if !held.may_work(res.current_tick) {
        return 0;
    }
    let speed = u128::from(held.evaluation().speed_permille) * u128::from(proficiency);
    let elapsed = u128::from(res.current_tick.saturating_sub(job.taken_at));
    (((elapsed + 1) * speed / 1_000_000) - (elapsed * speed / 1_000_000)) as u32
}
