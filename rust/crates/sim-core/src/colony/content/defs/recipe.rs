//! Recipe identity, compatibility and existing quality mechanics.
use super::super::ids::{BlueprintKind, ItemKind, RecipeKind};
use super::IdentityDef;
use crate::colony::{SkillKind, WorkType};
use serde::Deserialize;

/// Existing integer material adjustment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum MaterialTerm {
    /// No material quality adjustment.
    None,
    /// Truncating integer (hardness-offset)/divisor.
    Hardness {
        /// Hardness zero point.
        offset: i32,
        /// Positive divisor.
        divisor: i32,
    },
}

/// Validated RecipeToolDef metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeToolDef {
    /// Capability.
    pub capability: String,
    /// Preferred item.
    pub preferred_item: ItemKind,
    /// Count.
    pub count: u16,
    /// Reusable.
    pub reusable: bool,
}

/// Nonfood processing that continues only during qualifying simulation time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassiveProcessDef {
    /// Qualifying days required after active work finishes.
    pub duration_days: u32,
    /// Pending batches, including outputs waiting for placement, per workshop.
    pub capacity: u16,
    /// Whether water is required to advance processing.
    pub requires_river: bool,
    /// CONTENT1 (D-CONTENT1-7): standing or slow water that wets a dug pit. With
    /// `water_reach` 0 only cardinal river contact counts (the format17 rule).
    #[serde(default)]
    pub water_terrain: Vec<crate::material::TerrainType>,
    /// A dug pit fills from `water_terrain` within this many tiles (Chebyshev).
    #[serde(default)]
    pub water_reach: u8,
}

/// Validated RecipeDef metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeDef {
    /// Identity.
    pub identity: IdentityDef,
    /// Id.
    pub id: RecipeKind,
    /// Workshop.
    pub workshop: BlueprintKind,
    /// Compatible workshops.
    pub compatible_workshops: Vec<BlueprintKind>,
    /// Workshop tags.
    pub workshop_tags: Vec<String>,
    /// Inputs.
    pub inputs: Vec<(ItemKind, u16)>,
    /// Output.
    pub output: (ItemKind, u16),
    /// Work ticks.
    pub work_ticks: u32,
    /// Skill.
    pub skill: SkillKind,
    /// Work.
    pub work: WorkType,
    /// Quality add.
    pub quality_add: i32,
    /// Material term.
    pub material_term: MaterialTerm,
    /// Tool.
    pub tool: Option<RecipeToolDef>,
    /// Optional nonfood passive process; absent is the historical active craft.
    pub process: Option<PassiveProcessDef>,
    /// Food preparation constraints, already resolved to practice bits.
    pub food_requirements: FoodRecipeRequirements,
    /// Auto bill role.
    pub auto_bill_role: Option<String>,
    /// CONTENT1 (D-CONTENT1-10): interrupted work and know-how failure.
    pub wip: WipDef,
}

/// CONTENT1 (D-CONTENT1-10): how a parked (interrupted) craft of this recipe behaves and how
/// often a finished craft fails for want of skill. Numbers are design assumptions (REVIEW-REQUEST-A).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WipDef {
    /// In-game hours a parked craft stays its crafter's before another may take it over.
    #[serde(default = "WipDef::default_reserve_hours")]
    pub reserve_hours: u16,
    /// Extra work per hour parked, in thousandths of `work_ticks` (a furnace charge or a firing
    /// cools and must be brought back); the work left never exceeds the whole work. 0 = none.
    #[serde(default)]
    pub decay_permille_per_hour: u16,
    /// Chance (thousandths) that a finished craft fails, indexed by the crafter's skill level (the
    /// last entry for higher levels): the inputs are spent and nothing is made. Empty = never.
    #[serde(default)]
    pub fail_permille: Vec<u16>,
    /// A failed craft gives back its non-fuel inputs (a failed melt or pour is remelted; only the
    /// fuel and the work are lost). False: the inputs are lost (ore to slag, a cracked pot).
    #[serde(default)]
    pub fail_returns_inputs: bool,
}

impl WipDef {
    fn default_reserve_hours() -> u16 {
        24
    }

    /// Failure chance (thousandths) at skill `level`.
    pub fn fail_at(&self, level: u8) -> u16 {
        self.fail_permille
            .get(usize::from(level))
            .or(self.fail_permille.last())
            .copied()
            .unwrap_or(0)
    }
}

impl Default for WipDef {
    fn default() -> Self {
        Self {
            reserve_hours: Self::default_reserve_hours(),
            decay_permille_per_hour: 0,
            fail_permille: Vec::new(),
            fail_returns_inputs: false,
        }
    }
}

/// Additional requirements for cooking and timed preservation recipes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoodRecipeRequirements {
    /// The selected workshop must be a currently lit hearth.
    pub requires_lit_hearth: bool,
    /// At least one of these practice bits, unless the pot alternative applies.
    pub knowledge_any: Vec<u8>,
    /// A real clay pot may replace the knowledge requirement.
    pub pot_alternative: bool,
    /// A real pot is mandatory independently of knowledge.
    pub requires_pot: bool,
    /// Elapsed calendar days required after work, for passive preservation.
    pub duration_days: u32,
}
