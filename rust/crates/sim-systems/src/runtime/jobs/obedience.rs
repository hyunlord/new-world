//! Event-boundary will inputs and held admission decisions for player-ordered jobs.
//! Reads: Temperament, Sleep, Mood, Skills, wildlife species/state/position.
//! Writes: chieftain held decisions after ordinary feasibility and needs admission.
use hecs::{Entity, World};
use sim_core::colony::content::AnimalMechanic;
use sim_core::colony::obedience::{HeldDecision, Inputs, Model, Term};
use sim_core::colony::{people::Mood, JobKind, SkillKind, Skills};
use sim_core::components::{Agent, Sleep, Temperament};
use sim_engine::SimResources;
use std::sync::OnceLock;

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

/// Gate an already feasible player offer before it takes reservations or worker slots.
/// A delayed offer retains its first deadline; a petition/refusal stays unreserved.
/// The model is immutable authored data, while all decision clocks live in saved state.
pub fn admit(
    world: &World,
    res: &mut SimResources,
    entity: Entity,
    order: u64,
    kind: JobKind,
    site: (u32, u32),
) -> bool {
    if res.rules.colony.is_none() || !res.chieftain.orders.contains_key(&order) {
        return false;
    }
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    let id = agent.id;
    let skill = match kind {
        JobKind::Build { .. } | JobKind::Deliver { .. } | JobKind::Clear { .. } => SkillKind::Build,
        JobKind::Chop { .. } => SkillKind::Chop,
        JobKind::Quarry { .. } => SkillKind::Quarry,
        JobKind::DigClay { .. } | JobKind::Mine { .. } => SkillKind::Mining,
        // Harvest has no skill mechanic; its fit is reset to the authored fallback below.
        JobKind::Harvest { .. } => SkillKind::Build,
        _ => return false,
    };
    static MODEL: OnceLock<Result<Model, String>> = OnceLock::new();
    let Ok(model) = MODEL.get_or_init(Model::authored) else {
        return false;
    };
    let Ok(mut inputs) = candidate_inputs(world, res, model, entity, skill, site, false) else {
        return false;
    };
    if matches!(kind, JobKind::Harvest { .. }) {
        let Ok(untrained) = inputs.with(Term::Fit, model.defaults().get(Term::Fit)) else {
            return false;
        };
        inputs = untrained;
    }
    let tick = res.current_tick;
    match res.chieftain.decisions.entry((order, id)) {
        std::collections::btree_map::Entry::Occupied(mut entry) => {
            let held = entry.get_mut();
            held.refresh(model, inputs, tick, false).is_ok() && held.may_work(tick)
        }
        std::collections::btree_map::Entry::Vacant(entry) => {
            let Ok(held) = HeldDecision::new(model, inputs, tick) else {
                return false;
            };
            entry.insert(held).may_work(tick)
        }
    }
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
