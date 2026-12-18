//! Player-owned order families suppress new autonomous projects, never recorded replay commands.
use sim_core::colony::{
    chieftain::OrderFamily,
    steward::{Action, Condition, Rule},
    zones::ZoneUse,
    Command,
};
use sim_engine::SimResources;

/// Whether a rule may begin planning; mixed production rules are filtered per command too.
pub(super) fn permits_rule(res: &SimResources, rule: &Rule) -> bool {
    if rule.condition == Condition::FoodDeficit && res.chieftain.suppresses(OrderFamily::FoodStock)
    {
        return false;
    }
    match rule.action {
        Action::House { .. } => !res.chieftain.suppresses(OrderFamily::Build),
        Action::Wood { .. } | Action::Gather { .. } => {
            !res.chieftain.suppresses(OrderFamily::WorkZone)
        }
        Action::Hunt { .. } => permits_food_gathering(res),
        Action::FoodPlan(_) => !res.chieftain.suppresses(OrderFamily::FoodStock),
        _ => true,
    }
}

/// Autonomous fallback harvest is both food supply and a gathering designation.
pub(crate) fn permits_food_gathering(res: &SimResources) -> bool {
    !res.chieftain.suppresses(OrderFamily::FoodStock)
        && !res.chieftain.suppresses(OrderFamily::WorkZone)
}

pub(super) fn permits_command(res: &SimResources, command: &Command) -> bool {
    match command {
        Command::PlaceBlueprint { .. }
        | Command::PlaceLine { .. }
        | Command::PlaceRect { .. }
        | Command::BuildTemplate { .. }
        | Command::UpgradeBuilding { .. }
        | Command::DesignateDeconstruct { .. }
        | Command::AddHousingZone { .. } => !res.chieftain.suppresses(OrderFamily::Build),
        Command::DesignateChop { .. }
        | Command::DesignateChopTiles { .. }
        | Command::DesignateQuarry { .. }
        | Command::DesignateClay { .. }
        | Command::DesignateDig { .. }
        | Command::DesignateMine { .. }
        | Command::DesignateHarvest { .. } => !res.chieftain.suppresses(OrderFamily::WorkZone),
        Command::DesignateHunt { .. } | Command::AddHuntZone { .. } => permits_food_gathering(res),
        Command::ZoneField { .. } => !res.chieftain.suppresses(OrderFamily::FoodStock),
        Command::AddBill { recipe, .. } => permits_recipe(res, *recipe),
        Command::SetBillMode { workshop, bill, .. } => res
            .colony
            .workshops
            .get(workshop)
            .and_then(|shop| shop.bill(*bill))
            .is_none_or(|bill| permits_recipe(res, bill.recipe)),
        _ => true,
    }
}

fn permits_recipe(res: &SimResources, recipe: sim_core::colony::RecipeKind) -> bool {
    !res.chieftain.suppresses(OrderFamily::FoodStock)
        || recipe
            .recipe()
            .is_none_or(|recipe| recipe.output.0.definition().food.is_none())
}

pub(super) fn permits_zone(res: &SimResources, category: ZoneUse) -> bool {
    match category {
        ZoneUse::Field => !res.chieftain.suppresses(OrderFamily::FoodStock),
        ZoneUse::Housing | ZoneUse::Storage | ZoneUse::Workshop | ZoneUse::Pen => {
            !res.chieftain.suppresses(OrderFamily::Build)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resources(family: OrderFamily) -> SimResources {
        let mut res = SimResources::new(8, 8, sim_core::MaterialRegistry::new());
        res.chieftain.enabled = true;
        res.chieftain.ordered.insert(family);
        res
    }

    #[test]
    fn owned_families_do_not_disable_unrelated_support_or_manual_commands() {
        let mut res = resources(OrderFamily::Build);
        let building = Command::UpgradeBuilding { site: 1 };
        let gathering = Command::DesignateChopTiles {
            tiles: vec![(2, 2)],
        };
        assert!(!permits_command(&res, &building));
        assert!(permits_command(&res, &gathering));
        assert!(permits_command(
            &res,
            &Command::SetStewardDefence { on: true }
        ));
        res.chieftain.enabled = false;
        assert!(permits_command(&res, &building));
    }

    #[test]
    fn food_and_gathering_takeover_each_block_idle_harvest() {
        for family in [OrderFamily::FoodStock, OrderFamily::WorkZone] {
            let res = resources(family);
            assert!(!permits_food_gathering(&res));
            assert!(permits_command(&res, &Command::UpgradeBuilding { site: 1 }));
        }
        assert!(permits_food_gathering(&resources(OrderFamily::Build)));
    }

    #[test]
    fn gathering_takeover_filters_real_plans_but_preserves_recorded_replay() {
        sim_core::colony::content::bootstrap(sim_core::colony::content::BootSelection::Bundled)
            .expect("content");
        let mut engine = crate::worldgen::build_world_with(
            &crate::worldgen::WorldGenConfig::colony(100),
            sim_core::rules::WorldRules::colony(100),
        );
        let data = sim_core::colony::steward::rules().expect("rules");
        let mut rule = data
            .rules
            .iter()
            .find(|rule| matches!(rule.action, Action::Wood { .. }))
            .expect("wood rule")
            .clone();
        if let Action::Wood {
            days,
            cap_log_margin,
            ..
        } = &mut rule.action
        {
            *days = 100;
            *cap_log_margin = None;
        }
        let planned = super::super::planning::plan(&engine.world, &engine.resources, &rule);
        assert!(
            !planned.is_empty(),
            "real trees and material demand produce an order"
        );
        engine.resources.chieftain.enabled = true;
        engine
            .resources
            .chieftain
            .ordered
            .insert(OrderFamily::WorkZone);
        assert!(super::super::planning::plan(&engine.world, &engine.resources, &rule).is_empty());
        engine.resources.steward.enabled = true;
        engine.resources.steward.replay = true;
        engine.resources.steward.pending.push((
            0,
            Command::Steward {
                rule: rule.id,
                command: Box::new(planned[0].clone()),
            },
        ));
        super::super::StewardSystem.run_full_pass(&mut engine.world, &mut engine.resources);
        assert!(engine.resources.steward.pending.is_empty());
        assert!(engine
            .resources
            .colony
            .command_log
            .last()
            .is_some_and(|record| record.result.accepted));
        assert!(!engine.resources.colony.designations.is_empty());
    }
}
