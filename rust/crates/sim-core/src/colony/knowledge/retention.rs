//! Deterministic exponential retention evaluated from a saved anchor.
use super::{Retention, Source};
use crate::rules::KnowledgeRule;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Tick and proficiency at the last use or gain of a knowledge entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecayAnchor {
    /// Simulation tick of the anchor.
    pub tick: u64,
    /// Proficiency at the anchor.
    pub proficiency: u16,
}

const ONE: u64 = 1 << 48;
const HALF: u64 = ONE / 2;

fn multiply(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 48) as u64
}

fn power(mut factor: u64, mut ticks: u64) -> u64 {
    let mut value = ONE;
    while ticks > 0 {
        if ticks & 1 == 1 {
            value = multiply(value, factor);
        }
        factor = multiply(factor, factor);
        ticks >>= 1;
    }
    value
}

struct Curve {
    half_life: u64,
    fractions: Vec<u64>,
}

impl Curve {
    fn new(half_life: u64) -> Self {
        let mut low = HALF;
        let mut high = ONE;
        while high - low > 1 {
            let mid = low + (high - low) / 2;
            if power(mid, half_life) < HALF {
                low = mid;
            } else {
                high = mid;
            }
        }
        let mut factor = ONE;
        let fractions = (0..half_life)
            .map(|_| {
                let current = factor;
                factor = multiply(factor, high);
                current
            })
            .collect();
        Self {
            half_life,
            fractions,
        }
    }

    fn multiplier(&self, elapsed: u64) -> u64 {
        let halves = elapsed / self.half_life;
        let remainder = (elapsed % self.half_life) as usize;
        self.fractions[remainder]
            .checked_shr(halves.min(64) as u32)
            .unwrap_or(0)
    }
}

fn curve(retention: Retention, source: Source) -> &'static Curve {
    static CURVES: OnceLock<[Curve; 4]> = OnceLock::new();
    let index = match retention {
        Retention::Physical => 0,
        Retention::Cognitive => 2,
    } + usize::from(source == Source::Observed);
    &CURVES.get_or_init(|| {
        let rule = KnowledgeRule::retention();
        let divisor = rule.observed_half_life_divisor;
        [
            Curve::new(rule.physical_half_life_ticks),
            Curve::new(rule.physical_half_life_ticks / divisor),
            Curve::new(rule.cognitive_half_life_ticks),
            Curve::new(rule.cognitive_half_life_ticks / divisor),
        ]
    })[index]
}

impl DecayAnchor {
    pub(super) fn at(self, tick: u64, floor: u16, curve_class: Retention, source: Source) -> u16 {
        let floor = floor.min(self.proficiency);
        let gap = u64::from(self.proficiency - floor);
        let factor = curve(curve_class, source).multiplier(tick.saturating_sub(self.tick));
        floor + ((gap * factor + HALF) >> 48) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_the_gap_at_each_authored_half_life() {
        let anchor = DecayAnchor {
            tick: 23,
            proficiency: 900,
        };
        for (class, source, half, floor) in [
            // v5 M1b: the authored half-lives on the 1,200-tick day (x5/6 of 233,280 and 139,680).
            (Retention::Physical, Source::Seeded, 194400, 100),
            (Retention::Cognitive, Source::Discovered, 116400, 100),
            (Retention::Physical, Source::Observed, 97200, 0),
            (Retention::Cognitive, Source::Observed, 58200, 0),
        ] {
            assert_eq!(
                anchor.at(23 + half, floor, class, source),
                floor + (900 - floor) / 2
            );
            assert_eq!(
                anchor.at(23 + 2 * half, floor, class, source),
                floor + (900 - floor) / 4
            );
        }
    }
}
