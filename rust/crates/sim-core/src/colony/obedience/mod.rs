//! M2-MIN pure, integer will evaluation. Runtime assignment and save wiring are separate.
//! Scores are milli-points; inputs and work speed are permille. No ECS mutation or clocks.
use serde::{Deserialize, Serialize};

mod adapter;
mod decision;
mod remedies;
pub use decision::HeldDecision;
pub use remedies::{Remedy, RemedyPrediction};

/// Input/term order, also the stable tie-break for equal-magnitude explanations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Term {
    /// Authority of the chieftain.
    Legitimacy,
    /// Conscientiousness, or the authored fallback.
    Duty,
    /// Relationship to the chieftain, or the authored fallback.
    Trust,
    /// Extra ration incentive.
    Reward,
    /// Task skill divided by its maximum level.
    Fit,
    /// Task danger, multiplied by the fear factor.
    Risk,
    /// Harm avoidance; affects the risk contribution only.
    Fear,
    /// Existing sleep fatigue normalized to permille.
    Fatigue,
    /// Existing mood deficit normalized to permille.
    Discontent,
    /// Conflict with personal values (currently zero).
    ValueConflict,
}
impl Term {
    /// Stable formula order.
    pub const ALL: [Self; 10] = [
        Self::Legitimacy,
        Self::Duty,
        Self::Trust,
        Self::Reward,
        Self::Fit,
        Self::Risk,
        Self::Fear,
        Self::Fatigue,
        Self::Discontent,
        Self::ValueConflict,
    ];
}

/// Bounded inputs. Deserialized values are revalidated before evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs([u16; 10]);
impl Inputs {
    /// Construct inputs in [`Term::ALL`] order, rejecting values above one.
    pub fn new(values: [u16; 10]) -> Result<Self, &'static str> {
        if values.iter().any(|v| *v > 1000) {
            return Err("will input exceeds 1000 permille");
        }
        Ok(Self(values))
    }
    /// Read one factor.
    pub fn get(self, term: Term) -> u16 {
        self.0[term as usize]
    }
    /// Return a changed, validated copy; never modifies the person's actual needs.
    pub fn with(mut self, term: Term, value: u16) -> Result<Self, &'static str> {
        self.0[term as usize] = value;
        Self::new(self.0)
    }
}

/// Behavioral response; impossible/on-hold are admission states, not will bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Band {
    /// Publicly declines the assignment.
    Refuse,
    /// Requires changed conditions before working.
    Petition,
    /// Works after a delay, at the authored reduced rate.
    Delay,
    /// Works immediately at the authored accepted rate.
    Accept,
}

/// One authoritative evaluation, including the exact signed score contributions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evaluation {
    /// Will in milli-points; intentionally not clamped to 0..100 points.
    pub score: i32,
    /// Selected response band.
    pub band: Band,
    /// Actual work progression multiplier, not a work-duration multiplier.
    pub speed_permille: u16,
    /// Initial delay duration. A held decision owns its absolute deadline.
    pub delay_ticks: u64,
    /// Contributions in [`Term::ALL`] order, excluding the authored base score.
    pub contributions: [i32; 10],
}
impl Evaluation {
    /// Up to three nonzero signed terms, largest absolute effect first.
    pub fn top_terms(&self) -> Vec<(Term, i32)> {
        let mut terms: Vec<_> = Term::ALL
            .into_iter()
            .zip(self.contributions)
            .filter(|(_, value)| *value != 0)
            .collect();
        terms.sort_by_key(|(term, value)| (std::cmp::Reverse(value.abs()), *term));
        terms.truncate(3);
        terms
    }
    /// Largest negative contribution, with formula-order tie breaking.
    pub fn biggest_negative(&self) -> Option<(Term, i32)> {
        Term::ALL
            .into_iter()
            .zip(self.contributions)
            .filter(|(_, v)| *v < 0)
            .min_by_key(|(term, value)| (*value, *term))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    base: i32,
    weights: [i32; 10],
    risk_offset: u16,
    edges: [i32; 3],
    full_speed_score: i32,
    accepted_speed: [u16; 2],
    delayed_speed: u16,
    delay_ticks: [u64; 2],
    hold_ticks: u64,
    review_ticks: u64,
    defaults: [u16; 10],
    escort_risk_reduction: u16,
    escort_radius: u16,
    ration_reward: u16,
    rested_fatigue: u16,
    mood_neutral: u16,
    refusal_radius: u16,
    refusal_discontent: u16,
    animal_state_risk: [u16; 6],
}

/// Validated authored model. Construction is fallible; no panic or silent fallback.
#[derive(Debug, Clone)]
pub struct Model(Data);
impl Model {
    /// Parse a caller-selected RON model (no filesystem access during evaluation).
    pub fn from_ron(source: &str) -> Result<Self, String> {
        let data: Data = ron::from_str(source).map_err(|e| e.to_string())?;
        // Bound arithmetic independently of authored balance choices.
        if data.base.abs_diff(0) > 1_000_000
            || data.weights.iter().any(|v| v.abs_diff(0) > 1000)
            || data.edges.iter().any(|v| v.abs_diff(0) > 1_000_000)
            || data.full_speed_score.abs_diff(0) > 1_000_000
            || data.edges[0] >= data.edges[1]
            || data.edges[1] >= data.edges[2]
            || data.full_speed_score <= data.edges[2]
            || data.accepted_speed[0] == 0
            || data.accepted_speed[0] > data.accepted_speed[1]
            || data.delayed_speed == 0
            || data.delayed_speed > data.accepted_speed[0]
            || data.delay_ticks[0] == 0
            || data.delay_ticks[0] > data.delay_ticks[1]
            || data.hold_ticks == 0
            || data.review_ticks == 0
            || data.escort_radius == 0
            || data.refusal_radius == 0
            || data.refusal_discontent > 1000
            || data.mood_neutral == 0
            || data.mood_neutral > 1000
            || data.animal_state_risk.iter().any(|v| *v > 1000)
            || data.risk_offset > 1000
            || data.weights[Term::Fear as usize] != 0
            || data.weights[..5].iter().any(|v| *v < 0)
            || data.weights[5..].iter().any(|v| *v > 0)
            || [
                data.escort_risk_reduction,
                data.ration_reward,
                data.rested_fatigue,
            ]
            .into_iter()
            .any(|v| v > 1000)
        {
            return Err("invalid obedience model bounds or band ordering".into());
        }
        Inputs::new(data.defaults).map_err(str::to_owned)?;
        Ok(Self(data))
    }
    /// Parse the versioned model shipped with this build.
    pub fn authored() -> Result<Self, String> {
        Self::from_ron(include_str!("../../../data/colony/obedience.ron"))
    }
    /// Missing-source fallbacks; real risk, needs and skill should replace them.
    pub fn defaults(&self) -> Inputs {
        Inputs(self.0.defaults)
    }
    /// Evaluate once at assignment or when relevant inputs change.
    pub fn evaluate(&self, inputs: Inputs) -> Result<Evaluation, &'static str> {
        Inputs::new(inputs.0)?;
        let d = &self.0;
        let mut contributions = [0; 10];
        for (i, value) in contributions.iter_mut().enumerate() {
            *value = d.weights[i] * i32::from(inputs.0[i]);
        }
        let risk = Term::Risk as usize;
        contributions[risk] = (i64::from(d.weights[risk])
            * i64::from(inputs.get(Term::Risk))
            * i64::from(d.risk_offset + inputs.get(Term::Fear))
            / 1000) as i32;
        let score = d.base + contributions.iter().sum::<i32>();
        let band = if score < d.edges[0] {
            Band::Refuse
        } else if score < d.edges[1] {
            Band::Petition
        } else if score < d.edges[2] {
            Band::Delay
        } else {
            Band::Accept
        };
        let (speed_permille, delay_ticks) = match band {
            Band::Refuse | Band::Petition => (0, 0),
            Band::Delay => {
                let width = (d.edges[2] - d.edges[1]) as u64;
                let position = (score - d.edges[1]) as u64;
                // u128 prevents overflow even for a valid, very long authored delay.
                let reduction = (u128::from(d.delay_ticks[1] - d.delay_ticks[0])
                    * u128::from(position)
                    / u128::from(width - 1).max(1)) as u64;
                (d.delayed_speed, d.delay_ticks[1] - reduction)
            }
            Band::Accept => {
                let position = (score - d.edges[2]).min(d.full_speed_score - d.edges[2]) as u64;
                let extra = u64::from(d.accepted_speed[1] - d.accepted_speed[0]) * position
                    / (d.full_speed_score - d.edges[2]) as u64;
                (d.accepted_speed[0] + extra as u16, 0)
            }
        };
        Ok(Evaluation {
            score,
            band,
            speed_permille,
            delay_ticks,
            contributions,
        })
    }
}

#[cfg(test)]
mod tests;
