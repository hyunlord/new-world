//! Recorded bonus meals use actual local food and the ordinary intake ledger.
//! No remote stock consumption, duplicated food, or simulation mutation in previews.
use hecs::{Entity, World};
use sim_core::colony::chieftain::OrderRation;
use sim_core::colony::food::FoodOwner;
use sim_core::colony::obedience::{Band, Model, Term};
use sim_core::colony::{CommandResult, RejectReason};
use sim_core::components::{Agent, AgentId, Hunger, Lineage, Position};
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

/// Whether this person already received the one-time bonus meal for this order.
pub fn granted(world: &World, entity: Entity, order: u64) -> bool {
    world
        .get::<&OrderRation>(entity)
        .is_ok_and(|ration| ration.orders.contains(&order))
}

fn source(
    world: &World,
    res: &SimResources,
    entity: Entity,
    choices: &crate::runtime::food::choice::FoodChoiceIndex,
) -> Option<FoodOwner> {
    let agent = world.get::<&Agent>(entity).ok()?.id;
    let pos = world.get::<&Position>(entity).ok()?;
    let tile = (pos.x, pos.y);
    drop(pos);
    // Own carried food gets priority; public choices use stable owner order.
    let mut public: Vec<_> = choices.at(res, tile).collect();
    public.sort_unstable();
    std::iter::once(FoodOwner::Carried(agent))
        .chain(public)
        .find(|&owner| {
            let food = crate::runtime::food::items::stack(world, res, owner)
                .and_then(|stack| stack.kind.definition().food.as_ref());
            food.is_some_and(|food| {
                food.sick_permille == 0 || world.get::<&Lineage>(entity).is_ok()
            }) && crate::runtime::food::items::edible_tile(world, res, entity, agent, tile, owner)
                == Some(tile)
        })
}

/// Whether a live nonaccepting resident can receive one real local extra meal now.
pub fn available(world: &World, res: &SimResources, order: u64, agent: AgentId) -> bool {
    resident(world, agent).is_some_and(|entity| available_for_entity(world, res, order, entity))
}

/// Entity-indexed command eligibility; a preview never consumes or reserves food.
pub fn available_for_entity(world: &World, res: &SimResources, order: u64, entity: Entity) -> bool {
    let mut choices = crate::runtime::food::choice::FoodChoiceIndex::default();
    choices.refresh(res);
    available_with_choices(world, res, order, entity, &choices)
}

/// Eligibility using the caller's already-refreshed public food index.
pub fn available_with_choices(
    world: &World,
    res: &SimResources,
    order: u64,
    entity: Entity,
    choices: &crate::runtime::food::choice::FoodChoiceIndex,
) -> bool {
    if !super::order_rest::active(res, order) || granted(world, entity, order) {
        return false;
    }
    if res.chieftain.orders.get(&order).is_some_and(|record| {
        matches!(record.kind, sim_core::colony::chieftain::OrderKind::WorkZone { resource, return_when: sim_core::colony::chieftain::ReturnCondition::StockReached(target), .. } if super::player_orders::stock(world, res, resource) >= u64::from(target))
    }) {
        return false;
    }
    let Ok(agent) = world.get::<&Agent>(entity) else {
        return false;
    };
    let Some(model) = model() else {
        return false;
    };
    res.chieftain
        .decisions
        .get(&(order, agent.id))
        .is_some_and(|held| {
            held.evaluation().band != Band::Accept
                && held
                    .inputs()
                    .with(Term::Reward, model.ration_reward())
                    .ok()
                    .and_then(|inputs| model.evaluate(inputs).ok())
                    .is_some_and(|evaluation| evaluation.score > held.evaluation().score)
        })
        && world.get::<&Hunger>(entity).is_ok()
        && source(world, res, entity, choices).is_some()
}

pub(crate) fn apply(
    world: &mut World,
    res: &mut SimResources,
    order: u64,
    agent: AgentId,
) -> CommandResult {
    let Some(entity) = resident(world, agent) else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    let mut choices = crate::runtime::food::choice::FoodChoiceIndex::default();
    choices.refresh(res);
    if !available_with_choices(world, res, order, entity, &choices) {
        return CommandResult::rejected(RejectReason::Nothing);
    }
    let Some(owner) = source(world, res, entity, &choices) else {
        return CommandResult::rejected(RejectReason::Nothing);
    };
    let day = crate::runtime::food::day(res);
    // Consumption validates required components before debiting the source.
    // The entity cannot disappear while this command holds exclusive world access.
    if crate::runtime::food::meals::consume(world, res, entity, owner, day).is_err() {
        return CommandResult::rejected(RejectReason::Nothing);
    }
    let mut ration = world
        .get::<&OrderRation>(entity)
        .map_or_else(|_| OrderRation::default(), |r| (*r).clone());
    ration
        .orders
        .retain(|id| res.chieftain.orders.contains_key(id));
    ration.orders.insert(order);
    let _ = world.insert_one(entity, ration);
    // Keep the prior refusal transition and delay deadline. The next feasible offer
    // refreshes actual inputs with the paid reward, never the counterfactual.
    CommandResult::ok(1)
}
