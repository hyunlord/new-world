//! CONTENT1: the steward answers the neighbours' visitors as a player would, through ordinary commands.
//!
//! A migrant wave waiting at the hearth is accepted while the stockpiled food feeds everyone, the
//! newcomers included, for the authored days (else, or at the population cap, it is declined); a
//! trading caravan is offered stockpiled surplus for the goods the colony lacks. Pure planning: reads
//! the neighbours, stockpiles and knowledge; writes nothing; no random draws.
use hecs::World;
use sim_core::colony::neighbours::VisitState;
use sim_core::colony::steward::BarterPlan;
use sim_core::colony::{Command, ItemKind};
use sim_core::components::Agent;
use sim_engine::SimResources;
use std::collections::BTreeMap;

/// Fresh edible food units on stockpile cells.
fn stored_food_units(res: &SimResources) -> u64 {
    res.colony
        .ground_items
        .iter()
        .filter(|(tile, _)| res.colony.zone_of_tile.contains_key(*tile))
        .filter_map(|(tile, stack)| {
            let food = stack.kind.definition().food.as_ref()?;
            crate::runtime::food::choice::fresh(
                res,
                sim_core::colony::food::FoodOwner::Ground(*tile),
                stack.kind,
            )
            .then(|| u64::from(stack.count) * u64::from(food.units))
        })
        .sum()
}

/// The steward's food plan (its food-security horizon), when a food rule is on.
fn food_plan(res: &SimResources) -> Option<&'static sim_core::colony::steward::FoodPlan> {
    let data = sim_core::colony::steward::rules().ok()?;
    data.rules
        .iter()
        .filter(|rule| {
            res.steward.scope.permits(rule.scope) && (!rule.extended || res.steward.extended)
        })
        .find_map(|rule| match &rule.action {
            sim_core::colony::steward::Action::FoodPlan(policy) => Some(policy),
            _ => None,
        })
}

/// Answer every wave waiting for one: accept while stored food feeds everyone `food_days` and the
/// food-security horizon (newcomers included) is not short, else decline.
pub(super) fn migrants(
    world: &World,
    res: &SimResources,
    food_days: u16,
    daily_milli: u32,
) -> Vec<Command> {
    let Some(rule) = crate::runtime::neighbours::rule(res) else {
        return Vec::new();
    };
    let mut population = world.query::<&Agent>().iter().count() as u64;
    let food = stored_food_units(res).saturating_mul(1000);
    let mut out = Vec::new();
    for wave in &res.colony.neighbours.waves {
        if !matches!(wave.state, VisitState::Waiting { .. }) || wave.answer.is_some() {
            continue;
        }
        let after = population + wave.people.len() as u64;
        // Everyone, newcomers included, must be fed from the store for `food_days` (seed 5 starved at 18 mouths).
        let need = after * u64::from(daily_milli) * u64::from(food_days);
        // CONTENT1 (D-CONTENT1-5): no newcomers while the stores will not last until the next reliable food.
        let lean = food_plan(res).is_some_and(|policy| {
            crate::runtime::steward::food::horizon_short(world, res, policy, after - population)
        });
        if food >= need && !lean && after <= u64::from(rule.population_cap) {
            population = after;
            out.push(Command::AcceptMigrants { wave: wave.id });
        } else {
            out.push(Command::DeclineMigrants { wave: wave.id });
        }
    }
    out
}

/// One balanced trade per trading caravan: the first wanted good the authored surplus can pay for.
pub(super) fn barter(world: &World, res: &SimResources, plan: &BarterPlan) -> Vec<Command> {
    let Some(rule) = crate::runtime::neighbours::rule(res) else {
        return Vec::new();
    };
    let caravans: Vec<_> = res
        .colony
        .neighbours
        .caravans
        .iter()
        .filter(|c| matches!(c.state, VisitState::Waiting { .. }) && c.trades < plan.max_trades)
        .collect();
    if caravans.is_empty() {
        return Vec::new();
    }
    let practice = crate::runtime::neighbours::trade::colony_practice(world);
    let stock = |kind: ItemKind| crate::runtime::jobs::bills::stockpiled(res, kind);
    let mut out = Vec::new();
    for caravan in caravans {
        // (priority, goods index, count) of what the colony wants from this caravan.
        let mut wanted: Vec<(usize, usize, u16)> = Vec::new();
        for (index, goods) in caravan.goods.iter().enumerate() {
            if goods.count == 0 {
                continue;
            }
            let nodes = crate::runtime::neighbours::trade::producing_nodes(goods.kind);
            let lacked = plan.lacked
                && !nodes.is_empty()
                && nodes
                    .iter()
                    .all(|id| practice & sim_core::colony::knowledge::bit(*id) == 0);
            if lacked {
                wanted.push((0, index, goods.count));
            } else if let Some(rank) = plan.take.iter().position(|(kind, _)| *kind == goods.kind) {
                let short = plan.take[rank].1.saturating_sub(stock(goods.kind));
                if short > 0 {
                    let count = goods.count.min(u16::try_from(short).unwrap_or(u16::MAX));
                    wanted.push((1 + rank, index, count));
                }
            }
        }
        wanted.sort_unstable();
        let owed: BTreeMap<(u32, u32), u16> =
            caravan.owed.iter().fold(BTreeMap::new(), |mut m, e| {
                *m.entry(e.0).or_insert(0) += e.2;
                m
            });
        'wants: for (_, index, most) in wanted {
            let goods = &caravan.goods[index];
            for count in (1..=most).rev() {
                let price = u64::from(sim_core::colony::values::value(goods.kind, goods.quality))
                    * u64::from(count)
                    * u64::from(rule.sell_permille);
                let mut paid = 0u64;
                let mut give = Vec::new();
                for &(kind, keep) in &plan.give {
                    // Food is never bartered away (seed 5 starved after giving its nuts: ablation).
                    if kind == goods.kind || kind.definition().food.is_some() {
                        continue;
                    }
                    let mut surplus = stock(kind).saturating_sub(keep);
                    for (&tile, stack) in &res.colony.ground_items {
                        if paid >= price || surplus == 0 {
                            break;
                        }
                        if stack.kind != kind || !res.colony.zone_of_tile.contains_key(&tile) {
                            continue;
                        }
                        let free = u32::from(
                            stack
                                .count
                                .saturating_sub(owed.get(&tile).copied().unwrap_or(0)),
                        );
                        let unit = u64::from(sim_core::colony::values::value(kind, stack.quality))
                            * u64::from(rule.buy_permille);
                        let needed = (price - paid).div_ceil(unit.max(1));
                        let n = free
                            .min(surplus)
                            .min(u32::try_from(needed).unwrap_or(u32::MAX));
                        if n == 0 {
                            continue;
                        }
                        let n = u16::try_from(n).unwrap_or(u16::MAX);
                        give.push((tile.0, tile.1, n));
                        paid += unit * u64::from(n);
                        surplus -= u32::from(n);
                    }
                }
                if paid >= price {
                    out.push(Command::Trade {
                        caravan: caravan.id,
                        give,
                        take: vec![(u16::try_from(index).unwrap_or(u16::MAX), count)],
                    });
                    break 'wants;
                }
            }
        }
    }
    out
}
