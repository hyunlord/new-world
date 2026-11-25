//! Authored food demand and preservation policy for ordinary steward commands.
use crate::colony::{content::CropKind, RecipeKind};
use serde::{Deserialize, Serialize};

/// Replacement planting remains independent of transient wild-food fullness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CultivationPlan {
    /// Registered crop selected for automatic replacement planting.
    pub crop: CropKind,
    /// Minimum annual food demand share planned as cultivated output.
    pub replacement_permille: u32,
    /// Calibrated edible output after retained seed and losses.
    pub net_units_per_tile: u32,
    /// Hard accepted-area ceiling relative to the replacement target.
    pub area_cap_permille: u32,
    /// Maximum new field tiles ordered in one planning pass.
    pub batch: u32,
}
/// All planning targets are data, independent of content display names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoodPlan {
    /// Optional automatic field replacement policy.
    #[serde(default)]
    pub cultivation: Option<CultivationPlan>,
    /// Adult satiety units per day, in thousandths.
    pub adult_daily_milli: u32,
    /// Child satiety units per day, in thousandths.
    pub child_daily_milli: u32,
    /// Demand multiplier for a currently cold person, in thousandths.
    pub cold_multiplier: u32,
    /// Ordinary immediate supply horizon.
    pub reserve_days: u32,
    /// Zero-based year day when winter reserves begin accumulating.
    pub reserve_start_day: u32,
    /// Winter season index.
    pub winter_season: u32,
    /// Maximum harvest distance from the settlement hearth.
    pub forage_radius: u32,
    /// Maximum newly designated plants per firing.
    pub harvest_batch: u32,
    /// Maximum cooked demand horizon, in thousandths of a day.
    pub cooked_days_milli: u32,
    /// Ordered recipes used for demand-limited cooking and preservation.
    pub recipes: Vec<RecipeKind>,
    /// Prerequisite vessel recipes and physical maintained counts.
    pub vessel_recipes: Vec<(RecipeKind, u16)>,
    /// Stockpile storage lifetime required past winter's start for reserve harvest.
    pub winter_keep_days: u32,
    /// CONTENT1 food-security horizon: the share (‰) of the food the village needs until its next
    /// reliable food (the rest of the lean season, or `reserve_days` outside it) that its stores must
    /// cover; below it the steward puts food work before crafts and trade and turns migrants away.
    /// Sick adults count as lost labour (the need grows by adults / healthy adults). 0 = off.
    #[serde(default)]
    pub horizon_permille: u32,
    /// CONTENT1 lean-season reserve (D-CONTENT1-6 option A); None keeps the pre-CONTENT1 winter target.
    #[serde(default)]
    pub lean: Option<LeanPlan>,
}

/// CONTENT1 lean-season reserve: the reserve counts only food that still exists on each lean-season
/// day (spoilage by item lifetime and store), the steward prefers foods that keep, and the harvest
/// caps grow with the missing units (bounded, so a full village never over-harvests).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeanPlan {
    /// One extra harvest mark per firing for this many missing lean-season units.
    pub units_per_mark: u32,
    /// Ceiling on the extra marks per firing.
    pub max_extra_marks: u32,
    /// Harvest headroom while short, in ‰ of the missing lean-season units.
    pub headroom_permille: u32,
    /// Ceiling on that headroom, in days of the village's cold-rate need.
    pub max_headroom_days: u32,
    /// Harvest reach from the hearth while short (autumn forays for nuts and pulses beyond the daily
    /// `FoodPlan::forage_radius`); never below it.
    pub forage_radius: u32,
}

impl FoodPlan {
    /// CONTENT1: the harvest reach for `lean_missing` missing lean-season units.
    pub fn harvest_radius(&self, lean_missing: u64) -> u32 {
        match &self.lean {
            Some(lean) if lean_missing > 0 => lean.forage_radius.max(self.forage_radius),
            _ => self.forage_radius,
        }
    }
}
impl FoodPlan {
    pub(super) fn valid(&self) -> bool {
        self.cultivation.as_ref().is_none_or(|plan| {
            plan.replacement_permille > 0
                && plan.replacement_permille <= 1000
                && plan.net_units_per_tile > 0
                && plan.area_cap_permille >= 1000
                && plan.batch > 0
                && crate::colony::content::installed_or_bundled()
                    .crop(plan.crop)
                    .is_some()
        }) && self.adult_daily_milli > 0
            && self.child_daily_milli > 0
            && self.cold_multiplier >= 1000
            && self.reserve_days > 0
            && self.winter_season < 4
            && self.forage_radius > 0
            && self.harvest_batch > 0
            && self.cooked_days_milli > 0
            && self.lean.as_ref().is_none_or(|lean| {
                lean.units_per_mark > 0 && lean.headroom_permille > 0 && lean.max_headroom_days > 0
            })
            && !self.recipes.is_empty()
            && self.recipes.iter().all(|recipe| recipe.recipe().is_some())
            && self
                .vessel_recipes
                .iter()
                .all(|(recipe, count)| *count > 0 && recipe.recipe().is_some())
    }
}
