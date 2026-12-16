//! The v5 M1b life clock (`data/colony/life.ron`): biological years (one colony season each), life stages, natural
//! mortality per biological year and the fertility tunables. Integer only.
use serde::Deserialize;
use std::sync::OnceLock;

/// One mortality band: from `from_years` on, `per_year_ppm` parts per million die per biological year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MortalityBand {
    /// First biological year of the band.
    pub from_years: u32,
    /// Chance of dying within one biological year, parts per million.
    pub per_year_ppm: u32,
}

/// The life-clock tunables.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifeRule {
    /// Infant below this age.
    pub infant_until_years: u32,
    /// Child below this age (an adolescent apprentice from here to `adult_from_years`).
    pub child_until_years: u32,
    /// Adult from this age (full work and combat, appointments).
    pub adult_from_years: u32,
    /// Elder from this age.
    pub elder_from_years: u32,
    /// Adolescent work speed, permille of an adult's.
    pub adolescent_work_permille: u32,
    /// Adolescent learning speed, permille.
    pub adolescent_learning_permille: u32,
    /// Elder work speed, permille.
    pub elder_work_permille: u32,
    /// Elder teaching strength, permille.
    pub elder_teaching_permille: u32,
    /// Mortality bands in ascending `from_years`; the first starts at 0.
    pub mortality: Vec<MortalityBand>,
    /// Partnered women conceive from this age...
    pub fertile_from_years: u32,
    /// ...up to (not including) this age.
    pub fertile_to_years: u32,
    /// Days from conception to birth.
    pub gestation_days: u32,
    /// Days after a birth before the next conception.
    pub spacing_days: u32,
    /// Daily conception chance at full multipliers, permille.
    pub conception_per_day_permille: u32,
    /// Food reserve (days) at and above which the food multiplier is 1.
    pub food_full_reserve_days: u32,
    /// Food multiplier at 0 days of reserve, permille (linear between).
    pub food_floor_permille: u32,
    /// Beds used (permille of beds) below which the housing multiplier is 1.
    pub housing_free_permille: u32,
    /// Housing multiplier with every bed used, permille (linear between).
    pub housing_floor_permille: u32,
    /// Youngest founder age.
    pub founder_min_years: u32,
    /// Oldest founder age.
    pub founder_max_years: u32,
    /// Founders (the highest ids of the camp) who start as elders.
    pub elder_founders: u32,
    /// Youngest elder founder age.
    pub elder_founder_min_years: u32,
    /// Oldest elder founder age.
    pub elder_founder_max_years: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DataFile {
    schema_version: u32,
    rule: LifeRule,
}

const DATA_RON: &str = include_str!("../../data/colony/life.ron");

/// Parts per million.
const PPM: u128 = 1_000_000;

impl LifeRule {
    /// The embedded life rule; `None` when the file is malformed or inconsistent.
    pub fn get() -> Option<&'static Self> {
        static DATA: OnceLock<Option<LifeRule>> = OnceLock::new();
        DATA.get_or_init(|| parse(DATA_RON)).as_ref()
    }

    /// The daily chance of a natural death at `age_years`, parts per million: `1 - (1 - q)^(1/6)` of the band's
    /// yearly `q` (six days per biological year), rounded to the nearest ppm.
    pub fn daily_mortality_ppm(&self, age_years: u64) -> u32 {
        let band = self
            .mortality
            .iter()
            .rev()
            .find(|band| u64::from(band.from_years) <= age_years)
            .map_or(0, |band| band.per_year_ppm);
        daily_from_yearly_ppm(band, 6)
    }

    /// Food multiplier (permille) at `reserve_days` of food: 1,000 at `food_full_reserve_days` or more, linear
    /// down to `food_floor_permille` at 0.
    pub fn food_permille(&self, reserve_days: u32) -> u32 {
        let full = self.food_full_reserve_days.max(1);
        let days = reserve_days.min(full);
        self.food_floor_permille + (1_000 - self.food_floor_permille.min(1_000)) * days / full
    }

    /// Housing multiplier (permille) with `used` of `beds` beds taken: 1,000 below `housing_free_permille`, linear
    /// down to `housing_floor_permille` at every bed used (and beyond); no beds counts as full.
    pub fn housing_permille(&self, used: u32, beds: u32) -> u32 {
        let load = if beds == 0 {
            1_000
        } else {
            (u64::from(used) * 1_000 / u64::from(beds)).min(1_000) as u32
        };
        let free = self.housing_free_permille.min(1_000);
        if load < free {
            return 1_000;
        }
        let span = (1_000 - free).max(1);
        1_000 - (1_000 - self.housing_floor_permille.min(1_000)) * (load - free) / span
    }
}

/// `1 - (1 - q)^(1/n)` in ppm for a yearly `q` in ppm: the largest daily survival `s` (ppm) with
/// `s^n <= (1 - q) * PPM^(n-1)`, then rounded to the nearer of `s` and `s + 1`. Integer only.
pub fn daily_from_yearly_ppm(per_year_ppm: u32, n: u32) -> u32 {
    let q = u128::from(per_year_ppm.min(1_000_000));
    if q == 0 || n == 0 {
        return 0;
    }
    let target = (PPM - q) * PPM.pow(n - 1);
    let (mut lo, mut hi) = (0u128, PPM);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if mid.pow(n) <= target {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let s = if lo < PPM && (lo + 1).pow(n) - target < target - lo.pow(n) {
        lo + 1
    } else {
        lo
    };
    (PPM - s) as u32
}

/// Parse a `life.ron`-shaped file; `None` when malformed, of another schema, naming an unknown field or with
/// bands out of order or stages out of order.
pub fn parse(text: &str) -> Option<LifeRule> {
    let f = ron::from_str::<DataFile>(text).ok()?;
    let r = f.rule;
    let bands_ok = r.mortality.first().is_some_and(|band| band.from_years == 0)
        && r.mortality
            .windows(2)
            .all(|w| w[0].from_years < w[1].from_years);
    let stages_ok = r.infant_until_years <= r.child_until_years
        && r.child_until_years <= r.adult_from_years
        && r.adult_from_years <= r.elder_from_years
        && r.fertile_from_years < r.fertile_to_years
        && r.founder_min_years <= r.founder_max_years
        && r.elder_from_years <= r.elder_founder_min_years
        && r.elder_founder_min_years <= r.elder_founder_max_years;
    (f.schema_version == 1 && bands_ok && stages_ok).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_file_parses_to_the_brief() {
        let r = LifeRule::get().expect("life.ron parses");
        assert_eq!(
            (
                r.infant_until_years,
                r.child_until_years,
                r.adult_from_years,
                r.elder_from_years
            ),
            (3, 9, 16, 60)
        );
        assert_eq!(
            (
                r.fertile_from_years,
                r.fertile_to_years,
                r.gestation_days,
                r.spacing_days
            ),
            (16, 42, 12, 18)
        );
    }

    #[test]
    fn daily_mortality_is_the_sixth_root_not_a_division() {
        // 1 - (1 - 0.06)^(1/6) = 0.0102596 -> 10,260 ppm (not 0.06 / 6 = 10,000).
        assert_eq!(daily_from_yearly_ppm(60_000, 6), 10_260);
        // 0.1 %: 166.7 ppm; 0.5 %: 835.1; 60 %: 141,625.8.
        assert_eq!(daily_from_yearly_ppm(1_000, 6), 167);
        assert_eq!(daily_from_yearly_ppm(5_000, 6), 835);
        assert_eq!(daily_from_yearly_ppm(600_000, 6), 141_626);
        assert_eq!(daily_from_yearly_ppm(0, 6), 0);
        assert_eq!(daily_from_yearly_ppm(1_000_000, 6), 1_000_000);
        let r = LifeRule::get().expect("life.ron");
        assert_eq!(r.daily_mortality_ppm(2), 835);
        assert_eq!(r.daily_mortality_ppm(49), 167);
        assert_eq!(r.daily_mortality_ppm(65), 10_260);
        assert_eq!(r.daily_mortality_ppm(95), 141_626);
    }

    #[test]
    fn multipliers_follow_the_brief() {
        let r = LifeRule::get().expect("life.ron");
        assert_eq!(r.food_permille(12), 1_000);
        assert_eq!(r.food_permille(40), 1_000);
        assert_eq!(r.food_permille(0), 100);
        assert_eq!(r.food_permille(6), 550);
        assert_eq!(r.housing_permille(7, 10), 1_000);
        assert_eq!(r.housing_permille(10, 10), 200);
        assert_eq!(r.housing_permille(9, 10), 600);
        assert_eq!(r.housing_permille(0, 0), 200);
    }

    #[test]
    fn a_newborn_comes_of_age_on_day_96() {
        // Brief bar: a newborn reaches adulthood at 90-100 days. Adult = 16 biological years of 6 colony days.
        let rules = crate::rules::WorldRules::colony(0);
        let stage = rules
            .society
            .life_stage
            .as_ref()
            .expect("colony life stage");
        let day = crate::rules::COLONY_TICKS_PER_DAY;
        assert_eq!(rules.life_year_ticks(), 6 * day);
        assert_eq!(stage.child_ticks, 96 * day);
        assert_eq!(stage.infant_ticks, Some(18 * day));
        let aging = rules.society.aging.as_ref().expect("colony aging");
        assert_eq!(aging.elder_age_ticks, 360 * day);
    }

    #[test]
    fn malformed_or_unordered_files_are_refused() {
        assert!(parse("(schema_version: 1, rule: ())").is_none());
        let swapped = DATA_RON.replace("(from_years: 3,", "(from_years: 70,");
        assert!(parse(&swapped).is_none());
    }
}
