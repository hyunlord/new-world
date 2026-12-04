//! Strict versioned automatic-order data. Ordered vectors define deterministic rule priority.
use super::StewardScope;
use crate::colony::wildlife::AnimalKind;
use crate::colony::{BlueprintKind, ItemKind, RecipeKind};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, sync::OnceLock};

/// A measurable need; these are mechanics, not content kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    /// No stockpile.
    NoStockpile,
    /// Wood inventory below configured demand.
    WoodDeficit,
    /// People lack enclosed beds.
    Unsheltered,
    /// Missing production capacity or standing bills.
    Production,
    /// Food reserve is short.
    FoodDeficit,
    /// A knowledge node has one practitioner.
    KnowledgeRisk,
    /// Predators are approaching the colony.
    ThreatApproaching,
    /// A practitioner can prepare a pen or designate a wild kid for capture.
    Livestock,
    /// CONTENT1: a migrant wave waits at the hearth for an answer.
    MigrantsWaiting,
    /// CONTENT1: a caravan is trading at the hearth.
    CaravanWaiting,
    /// CONTENT1: someone feels the cold (the `Cold` mark of the firewood rule).
    Cold,
    /// CONTENT1: winter is coming or here (the food plan's preparation window or winter itself):
    /// the season everyone knows, when wraps, bedding and cloth are made ready.
    WinterComing,
    /// FRAME1 F5: the village's current era order (eras.ron order) is at least this one:
    /// the era's signature workshops are planned once the era begins.
    EraReached(u8),
}
/// Ordinary-order planning mechanics; all content choices reside in this data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    /// A square stockpile covering base_cells plus adults/divisor.
    Stockpile {
        /// Base target cell area.
        base_cells: u32,
        /// Adults per extra target cell.
        divisor: u32,
    },
    /// Order trees for the material deficit.
    Wood {
        /// Count these stored kinds.
        items: Vec<ItemKind>,
        /// Reserve days.
        days: u32,
        /// Exclusion radius around camp.
        camp_radius: u32,
        /// Maximum fresh trees per firing.
        batch: u32,
        /// When set, total logs ≤ building need + this margin; overrides `days` fuel reserve.
        #[serde(default)]
        cap_log_margin: Option<u32>,
    },
    /// One enclosing wall/door and sleeping place template.
    House {
        /// Wall kind.
        wall: BlueprintKind,
        /// Door kind.
        door: BlueprintKind,
        /// Bed kind.
        bed: BlueprintKind,
        /// Beds per room cap.
        max_beds: u32,
        /// Free interior cells retained for work and circulation.
        service_cells: u32,
        /// Optional final use of an exclusively steward-built sleeping enclosure.
        #[serde(default)]
        completion_role: Option<crate::rooms::RoomRole>,
    },
    /// Workshops and standing production targets.
    Bills {
        /// Recipe and maintained output count.
        recipes: Vec<(RecipeKind, u16)>,
        /// Optional seasonal policy; absent preserves the legacy reserve calculation.
        #[serde(default)]
        fuel: Option<FuelPlan>,
        /// Winter fuel recipe.
        winter_recipe: RecipeKind,
        /// Reserve days.
        days: u16,
        /// C2-b: act only while every listed item has a stockpiled stack.
        #[serde(default)]
        stocked: Vec<ItemKind>,
        /// C2-b: per-worker replacement. Each recipe's count is per colonist holding a chopping
        /// tool with this item tag; only the first recipe whose knowledge is practised is ordered.
        #[serde(default)]
        replace_tag: Option<String>,
    },
    /// A hunt zone around the nearest matching prey home.
    Hunt {
        /// Edible item.
        item: ItemKind,
        /// Prey data choice.
        animal: AnimalKind,
        /// Knowledge registry id.
        knowledge: String,
        /// Food reserve days.
        days: u32,
        /// Zone half extent.
        radius: u32,
    },
    /// Teach endangered knowledge to its best eligible candidate.
    Teach,
    /// Fast predator response, independently switchable from basic orders.
    Defence {
        /// Maximum automatically drafted adults.
        max_defenders: u16,
        /// Minimum whole health points.
        min_hp: u16,
        /// Nearby threat radius in tiles.
        release_tiles: u32,
        /// Consecutive quiet ticks before release.
        release_ticks: u64,
        /// Also protect living outdoor residents near the selected predator pack.
        #[serde(default)]
        protect_residents: bool,
    },
    /// Demand-limited food gathering, cooking and winter preservation.
    FoodPlan(super::FoodPlan),
    /// Request a capacity-bearing template, then ordinary capture orders.
    Livestock,
    /// CONTENT1: answer a waiting migrant wave: accept it while the stockpiled food feeds everyone,
    /// newcomers included, for `food_days` at `daily_milli` thousandths of a unit per person;
    /// decline it otherwise (or at the population cap).
    Migrants {
        /// Days of stored food the colony keeps for everyone after the wave joins.
        food_days: u16,
        /// Food units per person and day, in thousandths.
        daily_milli: u32,
        /// CONTENT1 (D-CONTENT1-9): days of the village's own measured gathering (this season's
        /// completed days, newest first) that judge what each newcomer will bring in. 0 = the
        /// stores-only judgement in every season.
        #[serde(default)]
        gather_days: u16,
        /// CONTENT1 (D-CONTENT1-9): seasons (0 = spring) in which newcomers' labour counts and the
        /// wave is judged by the ordinary `reserve_days` horizon; in the others (the lean
        /// window) the stores-only judgement holds.
        #[serde(default)]
        labour_seasons: Vec<u32>,
    },
    /// CONTENT1: barter surplus stock for a trading caravan's goods.
    Barter(BarterPlan),
    /// CONTENT1 (D-CONTENT1-13 §2): keep metal for an alloy. While someone practises `alloy` and
    /// any of `while_stocked` is on hand (stockpiled or on a workshop shelf), the steward's own
    /// bills of `recipes` are suspended, so the metal they would take (and any already on their
    /// shelf) goes to the alloy; once that no longer holds they resume.
    HoldForAlloy {
        /// The alloy recipe whose know-how the village has.
        alloy: RecipeKind,
        /// Bills that would spend the alloy's metal (plain-metal tools).
        recipes: Vec<RecipeKind>,
        /// The other alloy metal; on hand means the alloy can be made now.
        while_stocked: Vec<ItemKind>,
    },
    /// CONTENT1: keep raw materials on the stockpiles for the rule's perceived need (quarry and
    /// harvest orders for each `(item, floor)` below its floor).
    Gather {
        /// Raw materials and the stockpiled count the need asks for.
        items: Vec<(ItemKind, u32)>,
    },
}

/// CONTENT1: what the steward gives and takes with a caravan (ordinary `Trade` commands).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BarterPlan {
    /// Kinds the colony may give, in order, each down to its kept stockpiled count.
    pub give: Vec<(ItemKind, u32)>,
    /// Kinds the colony takes, in order, while its stockpiled count is below the target.
    pub take: Vec<(ItemKind, u32)>,
    /// Take first the artifacts whose making no colonist practises (the eureka clue, ADR 0032).
    pub lacked: bool,
    /// Most trades with one caravan.
    pub max_trades: u32,
}

/// Seasonal fuel reserve; quantities remain authored independently of tool bills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelPlan {
    /// Rolling reserve before preparation begins.
    pub warm_days: u16,
    /// Zero-based season at which the full winter reserve starts.
    pub prepare_season: u32,
    /// Winter reserve multiplier in thousandths.
    pub buffer_permille: u32,
}
/// One fixed-order rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Stable id used in logs and cooldowns.
    pub id: u16,
    /// Localized action description.
    pub label: String,
    /// Allowed scope family (All means shared support).
    pub scope: StewardScope,
    /// Minimum ticks between successful firings.
    pub cooldown: u64,
    /// Trigger mechanic.
    pub condition: Condition,
    /// Ordinary action planner.
    pub action: Action,
    /// When true, the rule only fires with the extended ("집사가 더 많이") toggle.
    #[serde(default)]
    pub extended: bool,
    /// When set on an extended rule, the rule falls back to automatic firing
    /// after this many ticks if the player has not addressed the condition.
    /// This is the "expires to default steward" grace window.
    #[serde(default)]
    pub grace_ticks: Option<u64>,
}
/// Schema version and ordered rule definitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleFile {
    /// Supported version is one.
    pub schema_version: u32,
    /// Evaluated in this order, never sorted by display text.
    pub rules: Vec<Rule>,
}
/// Parse and validate rule data at the boundary.
pub fn parse_rules(text: &str) -> Result<RuleFile, String> {
    crate::colony::content::installed().map_err(|error| {
        format!("steward rules require an installed content catalogue: {error}")
    })?;
    let file: RuleFile = ron::from_str(text).map_err(|e| e.to_string())?;
    if file.schema_version != 1 {
        return Err("unsupported steward schema".into());
    }
    let mut ids = BTreeSet::new();
    for r in &file.rules {
        if r.id > u16::from(u8::MAX)
            || !ids.insert(r.id)
            || r.label.trim().is_empty()
            || r.cooldown == 0
        {
            return Err("invalid steward rule identity/cooldown".into());
        }
        let valid = match (&r.condition, &r.action) {
            (
                Condition::NoStockpile,
                Action::Stockpile {
                    base_cells,
                    divisor,
                },
            ) => *base_cells > 0 && *divisor > 0,
            (
                Condition::WoodDeficit,
                Action::Wood {
                    items, days, batch, ..
                },
            ) => !items.is_empty() && *days > 0 && *batch > 0,
            (
                Condition::Unsheltered,
                Action::House {
                    wall,
                    door,
                    bed,
                    max_beds,
                    service_cells,
                    ..
                },
            ) => {
                wall.is_wall()
                    && door.is_space()
                    && bed.is_space()
                    && *max_beds > 0
                    && *service_cells <= 64
            }
            (
                Condition::Production
                | Condition::Cold
                | Condition::WinterComing
                | Condition::EraReached(_),
                Action::Bills {
                    recipes,
                    winter_recipe,
                    days,
                    fuel,
                    replace_tag,
                    ..
                },
            ) => {
                replace_tag
                    .as_ref()
                    .is_none_or(|tag| !tag.is_empty() && *days == 0)
                    && (*days > 0 || (!recipes.is_empty() && fuel.is_none()))
                    && fuel.as_ref().is_none_or(|plan| {
                        plan.warm_days > 0
                            && plan.prepare_season < 4
                            && plan.buffer_permille >= 1000
                    })
                    && winter_recipe.recipe().is_some()
                    && recipes.iter().all(|(r, n)| *n > 0 && r.recipe().is_some())
            }
            (
                Condition::FoodDeficit,
                Action::Hunt {
                    knowledge, days, ..
                },
            ) => crate::colony::knowledge::id(knowledge).is_some() && *days > 0,
            (Condition::KnowledgeRisk, Action::Teach) => true,
            (Condition::Livestock, Action::Livestock) => true,
            (
                Condition::MigrantsWaiting,
                Action::Migrants {
                    food_days,
                    daily_milli,
                    ..
                },
            ) => *food_days > 0 && *daily_milli > 0,
            (Condition::Cold | Condition::WinterComing, Action::Gather { items }) => {
                !items.is_empty() && items.iter().all(|(_, floor)| *floor > 0)
            }
            (
                Condition::Production,
                Action::HoldForAlloy {
                    alloy,
                    recipes,
                    while_stocked,
                },
            ) => {
                alloy.recipe().is_some()
                    && !recipes.is_empty()
                    && recipes.iter().all(|r| r.recipe().is_some())
                    && !while_stocked.is_empty()
            }
            (Condition::CaravanWaiting, Action::Barter(plan)) => {
                !plan.give.is_empty() && plan.max_trades > 0
            }
            (Condition::FoodDeficit, Action::FoodPlan(plan)) => plan.valid(),
            (
                Condition::ThreatApproaching,
                Action::Defence {
                    max_defenders,
                    min_hp,
                    release_tiles,
                    release_ticks,
                    ..
                },
            ) => {
                *max_defenders > 0
                    && *min_hp > 0
                    && *min_hp <= 100
                    && *release_tiles > 0
                    && *release_ticks > 0
            }
            _ => false,
        };
        if !valid {
            return Err(format!("invalid steward action for rule {}", r.id));
        }
    }
    Ok(file)
}
/// Embedded validated rules; invalid data is exposed as an error, never silently ignored.
pub fn rules() -> Result<&'static RuleFile, &'static str> {
    // Do not cache a pre-bootstrap failure, or let typed ID parsing choose a catalogue.
    if crate::colony::content::installed().is_err() {
        return Err("steward rules require an installed content catalogue");
    }
    static RULES: OnceLock<Result<RuleFile, String>> = OnceLock::new();
    RULES
        .get_or_init(|| parse_rules(include_str!("../../../data/colony/steward.ron")))
        .as_ref()
        .map_err(String::as_str)
}

#[cfg(test)]
mod resident_protection_tests {
    use super::Action;

    #[test]
    fn legacy_defence_ron_keeps_resident_protection_off() {
        let legacy = "Defence(max_defenders:4,min_hp:50,release_tiles:24,release_ticks:60)";
        let omitted: Action = ron::from_str(legacy).unwrap();
        let explicit: Action =
            ron::from_str(&legacy.replace("60)", "60,protect_residents:false)")).unwrap();
        assert_eq!(omitted, explicit);
        assert!(matches!(
            omitted,
            Action::Defence {
                protect_residents: false,
                ..
            }
        ));
        let enabled: Action =
            ron::from_str(&legacy.replace("60)", "60,protect_residents:true)")).unwrap();
        assert!(matches!(
            enabled,
            Action::Defence {
                protect_residents: true,
                ..
            }
        ));
    }
}
