//! Stage 1 policy changes retain historical defaults and inert presentation machinery.
use sim_core::colony::steward::{parse_rules, rules, Action, Condition, StewardScope};
use sim_core::colony::Command;
use sim_systems::commands::submit;

#[test]
fn stage1_policy_changes_are_explicit_against_published_base() {
    let _engine = sim_test::colony_engine(0);
    let base =
        parse_rules(include_str!("fixtures/m6b_base_steward.ron")).expect("published BASE policy");
    let current = rules().expect("bundled policy");
    assert_eq!(
        base.rules.iter().map(|r| r.id).collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    assert_eq!(
        current.rules.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![
            1, 2, 3, 4, 5, 7, 9, 10, 8, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 27,
            28, 29, 25
        ]
    );
    let livestock = current
        .rules
        .iter()
        .find(|r| r.id == 11)
        .expect("new ordinary livestock rule");
    assert_eq!(livestock.id, 11);
    assert_eq!(livestock.scope, StewardScope::Food);
    assert!(matches!(livestock.condition, Condition::Livestock));
    assert!(matches!(livestock.action, Action::Livestock));
    for id in [1, 3, 5] {
        assert_eq!(
            current.rules.iter().find(|r| r.id == id),
            base.rules.iter().find(|r| r.id == id)
        );
    }
    let mut defence = base.rules.iter().find(|r| r.id == 7).unwrap().clone();
    let Action::Defence {
        protect_residents,
        release_ticks,
        ..
    } = &mut defence.action
    else {
        panic!("BASE rule 7 remains defence");
    };
    assert!(!*protect_residents);
    *protect_residents = true;
    // The loaded rules hold tick spans of the 1,200-tick colony day (authored minutes x 1200/1440, v5 M1b).
    *release_ticks = *release_ticks * 1_200 / 1_440;
    assert_eq!(current.rules.iter().find(|r| r.id == 7), Some(&defence));
    assert!(base
        .rules
        .iter()
        .all(|r| !r.extended && r.grace_ticks.is_none()));
    assert!(current
        .rules
        .iter()
        .all(|r| !r.extended && r.grace_ticks.is_none()));
    assert!(matches!(
        base.rules[1].action,
        Action::Wood {
            cap_log_margin: None,
            ..
        }
    ));
    assert!(matches!(base.rules[5].action, Action::Teach));
    assert!(current
        .rules
        .iter()
        .all(|r| !matches!(r.action, Action::Teach)));
    assert!(
        matches!(&current.rules[1].action, Action::Wood { items, cap_log_margin: Some(20), .. } if items == &[sim_core::colony::ItemKind::Log])
    );
    assert!(
        matches!(&current.rules[3].action, Action::Bills { recipes, days: 0, fuel: None, .. }
        if recipes == &[(sim_core::colony::RecipeKind::HaftAxe, 2), (sim_core::colony::RecipeKind::KnapFineBlade, 4), (sim_core::colony::RecipeKind::KnapBlade, 4)])
    );
    assert!(
        matches!(&current.rules[6].action, Action::Bills { recipes, fuel: Some(_), .. } if recipes.is_empty())
    );
    assert!(matches!(
        current.rules[7].action,
        Action::House {
            completion_role: Some(sim_core::rooms::RoomRole::Storehouse),
            ..
        }
    ));
    let Action::FoodPlan(mut food) = current.rules[8].action.clone() else {
        panic!("food planning remains rule 8");
    };
    assert!(food.cultivation.take().is_some());
    // CONTENT1 explicit policy changes: the food-security horizon (D-CONTENT1-5) and the lean-season
    // reserve (D-CONTENT1-6) are new fields; BASE had neither.
    assert_eq!(std::mem::take(&mut food.horizon_permille), 1000);
    assert!(food.lean.take().is_some());
    let Action::FoodPlan(mut expected_food) = base.rules[7].action.clone() else {
        panic!("BASE rule 8 remains food planning");
    };
    expected_food.recipes = [
        "porridge",
        "fruit_porridge",
        "stew",
        "roast_meat",
        "roasted_roots",
        "dry_meat",
        "dry_berries",
    ]
    .into_iter()
    .map(|name| sim_core::colony::RecipeKind::from_name(name).expect("bundled food recipe"))
    .collect();
    assert_eq!(food, expected_food);
}

#[test]
fn default_steward_does_not_accumulate_experimental_grace_state() {
    // Given an ordinary enabled colony with the Stage 1 policy.
    let mut engine = sim_test::colony_engine(0);
    assert!(
        submit(
            &mut engine,
            Command::SetSteward {
                on: true,
                scope: StewardScope::All
            },
        )
        .accepted
    );
    // When the first full day executes without player orders.
    for _ in 0..1440 {
        engine.tick();
    }
    // Then retained optional machinery remains inert, while normal rules act.
    assert!(engine.resources.steward.need_since.is_empty());
    assert!(!engine.resources.steward.extended);
    let rules_fired: Vec<_> = engine
        .resources
        .colony
        .command_log
        .iter()
        .filter_map(|record| match record.command {
            Command::Steward { rule, .. } => Some(rule),
            _ => None,
        })
        .collect();
    assert!(!rules_fired.is_empty());
    assert!(rules_fired
        .iter()
        .all(|rule| [1, 2, 3, 4, 5, 7, 8, 9, 10, 11].contains(rule)));
}
