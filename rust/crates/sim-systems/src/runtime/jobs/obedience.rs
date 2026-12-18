//! Event-boundary will inputs for real residents and task sites; no tick system or mutations.
//! Reads: Temperament, Sleep, Mood, Skills, wildlife species/state/position.
//! Writes: none. Admission, held decisions and remedies remain assignment responsibilities.
use hecs::{Entity, World};
use sim_core::colony::content::AnimalMechanic;
use sim_core::colony::obedience::{Inputs, Model, Term};
use sim_core::colony::{people::Mood, SkillKind, Skills};
use sim_core::components::{Sleep, Temperament};
use sim_engine::SimResources;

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
