//! PLAY0a player policy: the village's standing will (brief PLAY0 §2.1, §2.2).
//!
//! Set only by player commands (logged, replayed, saved in the format-30 tail). The steward reads it
//! instead of its own authored value when a lever is set; `None` / `Auto` / level 3 keep today's
//! behaviour exactly. A policy never creates items or knowledge: people still have to do the work.
use crate::colony::job::WorkType;
use serde::{Deserialize, Serialize};

/// Highest (most urgent) domain level.
pub const HIGHEST_LEVEL: u8 = 1;
/// Lowest domain level.
pub const LOWEST_LEVEL: u8 = 5;
/// The level every domain starts at; all domains at this level reproduce the authored order.
pub const DEFAULT_LEVEL: u8 = 3;
/// Largest settable winter reserve, in days.
pub const MAX_RESERVE_DAYS: u8 = 30;

/// One of the five work domains the player can rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Domain {
    /// Edible hauling, harvest and hunting.
    Food,
    /// Construction.
    Building,
    /// Crafts and splitting.
    Craft,
    /// Automatic barter with caravans.
    Trade,
    /// Automatic defenders.
    Defence,
}
impl Domain {
    /// Every domain, in bridge-code order.
    pub const ALL: [Self; 5] = [
        Self::Food,
        Self::Building,
        Self::Craft,
        Self::Trade,
        Self::Defence,
    ];
    /// Stable bridge code.
    pub const fn code(self) -> u8 {
        self as u8
    }
    /// Parse a bridge code.
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
    /// Stable script name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Food => "food",
            Self::Building => "building",
            Self::Craft => "craft",
            Self::Trade => "trade",
            Self::Defence => "defence",
        }
    }
    /// Parse a script name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}

/// Migrant acceptance policy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MigrantPolicy {
    /// The steward's own judgement (rule 19).
    #[default]
    Auto,
    /// Accept every waiting wave (up to the population cap).
    Always,
    /// Decline every waiting wave.
    Never,
    /// Accept while stored food feeds everyone, newcomers included, for this many days.
    FoodDays(u8),
}

impl MigrantPolicy {
    /// Script/bridge form: (name, days); days is only meaningful for `food_days`.
    pub const fn parts(self) -> (&'static str, u8) {
        match self {
            Self::Auto => ("auto", 0),
            Self::Always => ("always", 0),
            Self::Never => ("never", 0),
            Self::FoodDays(days) => ("food_days", days),
        }
    }
    /// Parse the script/bridge form.
    pub fn from_parts(name: &str, days: u8) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            "food_days" => Some(Self::FoodDays(days)),
            _ => None,
        }
    }
}

/// All player policy. Default = no lever set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPolicy {
    /// Winter reserve target in days of cold-rate need past winter's start; None = the steward's
    /// own value (one season).
    pub reserve_days: Option<u8>,
    /// Tick the reserve lever was last set (why-chain "player order (day n)").
    pub reserve_set: Option<u64>,
    /// Migrant acceptance.
    pub migrants: MigrantPolicy,
    /// Tick the migrant lever was last set.
    pub migrants_set: Option<u64>,
    /// Domain levels 1 (first) ..= 5 (last), indexed by [`Domain::code`].
    pub domains: [u8; 5],
}
impl Default for PlayerPolicy {
    fn default() -> Self {
        Self {
            reserve_days: None,
            reserve_set: None,
            migrants: MigrantPolicy::Auto,
            migrants_set: None,
            domains: [DEFAULT_LEVEL; 5],
        }
    }
}
impl PlayerPolicy {
    /// Level of a domain.
    pub fn level(&self, domain: Domain) -> u8 {
        self.domains[usize::from(domain.code())]
    }
    /// Validate a decoded value (save boundary).
    pub fn validate(&self) -> Result<(), String> {
        if self.reserve_days.is_some_and(|d| d > MAX_RESERVE_DAYS) {
            return Err("policy reserve days out of range".into());
        }
        if self
            .domains
            .iter()
            .any(|l| !(HIGHEST_LEVEL..=LOWEST_LEVEL).contains(l))
        {
            return Err("policy domain level out of range".into());
        }
        Ok(())
    }
    /// Scale an authored count by a domain's level (`level_permille` in policy.ron), rounding
    /// down; level 3 returns `count` unchanged.
    pub fn scaled(&self, domain: Domain, count: u32) -> u32 {
        let permille = data().level_permille[usize::from(self.level(domain) - 1)];
        u32::try_from(u64::from(count) * u64::from(permille) / 1000).unwrap_or(u32::MAX)
    }
}

/// Authored domain data (data/colony/policy.ron).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyData {
    /// Schema version.
    pub schema_version: u32,
    /// Work types that belong to a domain (others are outside every domain and keep level 3).
    pub works: Vec<(WorkType, Domain)>,
    /// Tie-break weight per domain inside one level (lower first); equal weights keep the
    /// authored round order.
    pub weights: Vec<(Domain, i32)>,
    /// Count multiplier per level 1..=5, in thousandths (defence defenders, trade barters).
    pub level_permille: [u32; 5],
}
impl PolicyData {
    /// Domain of a work type, if any.
    pub fn domain_of(&self, work: WorkType) -> Option<Domain> {
        self.works.iter().find(|(w, _)| *w == work).map(|(_, d)| *d)
    }
    /// Tie-break weight of a domain.
    pub fn weight(&self, domain: Domain) -> i32 {
        self.weights
            .iter()
            .find(|(d, _)| *d == domain)
            .map_or(0, |(_, w)| *w)
    }
}

const POLICY_RON: &str = include_str!("../../data/colony/policy.ron");

/// The authored policy data (parsed once; a parse failure is a build-time data bug).
pub fn data() -> &'static PolicyData {
    static DATA: std::sync::OnceLock<PolicyData> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let data: PolicyData = ron::from_str(POLICY_RON).expect("data/colony/policy.ron");
        assert!(
            data.level_permille[usize::from(DEFAULT_LEVEL - 1)] == 1000,
            "policy.ron: level 3 must be 1000"
        );
        data
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_parses_and_default_level_is_identity() {
        let p = PlayerPolicy::default();
        for d in Domain::ALL {
            assert_eq!(p.scaled(d, 4), 4);
            assert_eq!(Domain::from_code(d.code()), Some(d));
        }
        assert_eq!(data().domain_of(WorkType::Build), Some(Domain::Building));
        assert!(p.validate().is_ok());
        let bad = PlayerPolicy {
            reserve_days: Some(31),
            ..PlayerPolicy::default()
        };
        assert!(bad.validate().is_err());
    }
}
